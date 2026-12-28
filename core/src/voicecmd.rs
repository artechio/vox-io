//! "Only my voice" gate and spoken commands, both from recordings the user makes themselves.
use crate::voiceid::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub const FEAT: usize = 26;
pub type Template = Vec<Vec<f32>>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice { pub me: Option<Me>, pub cmds: BTreeMap<String, Vec<Template>>, /** The last take of each command, to listen to: 16 kHz, one byte a sample, base64. */ pub clips: BTreeMap<String, String> }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Me { pub embed: Vec<f32>, pub db: f32, pub thr: f32, /** The microphone it was learned with (empty: not known, or its level was changed since), and `mic_gain` at that time. */ pub dev: String, pub gain: f32 }
impl Me {
    /// How loud I am with this microphone, if that is known.
    pub fn level(&self, dev: &str, gain: f32) -> Option<f32> { (!self.dev.is_empty() && self.dev == dev).then(|| self.db + louder(self.gain, gain)) }
}
/// From one `mic_gain` to another, in dB.
pub fn louder(from: f32, to: f32) -> f32 { 20.0 * (to.max(0.01) / from.max(0.01)).log10() }

/* ---------- enrolment ---------- */
#[derive(Default)]
pub struct Enrol { embeds: Vec<Embed>, dbs: Vec<f32>, l: Option<Listener>, gap: u32 }
pub const ENROL_FRAMES: usize = 1500; // 15 s of actual speech
impl Enrol {
    /// `Some` once there is enough speech.
    pub fn push(&mut self, x: &[f32], db: f32, vad: f32) -> Option<Me> {
        let l = self.l.get_or_insert_with(Listener::new);
        if vad < 0.5 || db < -58.0 { self.gap += 1; if self.gap == 50 { l.reset(); } return None; }
        self.gap = 0;
        l.push(x); self.dbs.push(db);
        if l.frames >= 60 && l.frames % 20 == 0 { self.embeds.push(l.embed()); }
        if self.dbs.len() < ENROL_FRAMES || self.embeds.len() < 20 { return None; }
        let mut m = vec![0f32; DIM];
        for e in &self.embeds { for i in 0..DIM { m[i] += e[i]; } }
        norm(&mut m);
        let mut s: Vec<f32> = self.embeds.iter().map(|e| cos(e, &m)).collect();
        s.sort_by(f32::total_cmp); self.dbs.sort_by(f32::total_cmp);
        // Fresh speech always scores a little lower than the speech the profile was made from.
        Some(Me { thr: (s[s.len() / 10] - 0.07).clamp(0.64, 0.80), embed: m, db: self.dbs[self.dbs.len() / 2], ..Default::default() })
    }
    pub fn progress(&self) -> f32 { self.dbs.len() as f32 / ENROL_FRAMES as f32 }
}

/* ---------- gate ---------- */
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who { Unsure, Mine, Other }
pub struct Gate { l: Listener, pub who: Who, gap: u32, since_me: u32, lvl: f32, floor: f32, pub score: f32,
    /// How loud I am with this microphone. Another one may be 25 dB quieter: then loudness says nothing until I was recognised by voice.
    mine: Option<f32>, /** Found that way, and still following. */ found: bool }
impl Gate {
    pub fn new() -> Self { Self { l: Listener::new(), who: Who::Unsure, gap: 0, since_me: 9999, lvl: -90.0, floor: -90.0, score: 0.0, mine: None, found: false } }
    /// Another microphone, or another level.
    pub fn moved(&mut self, mine: Option<f32>) { self.restart(); (self.lvl, self.mine, self.found) = (-90.0, mine, false); }
    pub fn louder(&mut self, db: f32) { if let Some(m) = &mut self.mine { *m += db; } }
    fn near(&self, by: f32) -> bool { self.mine.is_none_or(|m| self.lvl > m - by) }
    fn restart(&mut self) { self.l.reset(); self.who = Who::Unsure; }
    pub fn push(&mut self, me: &Me, x: &[f32], db: f32, vad: f32) -> Who {
        self.since_me = self.since_me.saturating_add(1);
        if vad < 0.5 || db < -60.0 {
            self.gap += 1;
            if self.gap == 40 { self.restart(); self.lvl = -90.0; }
            return self.who;
        }
        self.gap = 0;
        self.lvl += (db - self.lvl) * if db > self.lvl { 0.35 } else { 0.06 };
        // Someone clearly louder just cut in over whoever we were hearing: judge afresh.
        if self.who == Who::Other { self.floor += (self.lvl - self.floor) * 0.02; if self.lvl > self.floor + 8.0 { self.restart(); } }
        self.l.push(x);
        let n = self.l.frames;
        if n >= 40 && n % 10 == 0 {
            self.score = cos(&self.l.embed(), &me.embed);
            // Short stretches score lower; ask less of them.
            let thr = me.thr - 0.07 * (1.0 - (n as f32 - 40.0) / 60.0).clamp(0.0, 1.0);
            let far = !self.near(18.0);
            let was = self.who;
            let taken_over = was == Who::Mine && self.l.fresh().is_some_and(|e| cos(&e, &me.embed) < me.thr - 0.05);
            self.who = if far || taken_over { Who::Other } else if self.score >= thr { Who::Mine } else if self.score < thr - 0.05 || n > 80 && was != Who::Mine { Who::Other } else { was };
            if self.who == Who::Other && was != Who::Other { self.floor = self.lvl; }
        }
        if self.who == Who::Mine {
            self.since_me = 0;
            // The first word may have been a shout, so it goes on towards the average.
            if self.mine.is_none() { (self.mine, self.found) = (Some(self.lvl), true); } else if self.found { self.mine = self.mine.map(|m| m + (db - m) * 0.005); }
        }
        self.who
    }
    /// I was talking a moment ago and this is about as loud: no need to hold it back while judging.
    /// Too short to judge ("yes"), but it fits: about my loudness, and I was here lately.
    pub fn short_ok(&self) -> bool { self.who == Who::Unsure && self.l.frames < 40 && self.since_me < 3000 && self.near(9.0) }
    pub fn trusted(&self) -> bool { self.since_me < 60 && self.near(9.0) }
}

/// Holds speech while its owner is being judged, then catches up without a pitch change.
#[derive(Default)]
pub struct Held { q: VecDeque<f32>, tick: u32 }
impl Held {
    pub fn push(&mut self, x: &[f32]) { self.q.extend(x); }
    pub fn keep(&mut self, max: usize) { while self.q.len() > max { self.q.pop_front(); } }
    pub fn len(&self) -> usize { self.q.len() }
    pub fn clear(&mut self) { self.q.clear(); }
    /// The next piece. `hurry` skips a little now and then to catch up, which roughens the speech.
    pub fn pull(&mut self, out: &mut [f32], hurry: bool) {
        self.tick += 1;
        const F: usize = 240;
        if hurry && self.tick % 3 == 0 && self.q.len() >= 720 + F + out.len() {
            let q = self.q.make_contiguous();
            // Skip one stretch, at the lag where the wave lines up best with itself.
            let best = (240..=720).step_by(4).map(|l| { let mut d = 0.0; for i in (0..F).step_by(4) { let e = q[i] - q[l + i]; d += e * e; } (d, l) }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            for i in 0..F { let t = i as f32 / F as f32; q[best + i] = q[i] * (1.0 - t) + q[best + i] * t; }
            self.q.drain(..best);
        }
        for o in out { *o = self.q.pop_front().unwrap_or(0.0); }
    }
}

/* ---------- commands ---------- */
pub struct Spotter { mel: Mel, rs: crate::dsp::Resampler, buf: Vec<f32>, utt: Vec<[f32; 40]>, gap: u32, voiced: u32, pre: VecDeque<[f32; 40]>, raw: Vec<f32>, praw: VecDeque<f32>, /** Sound of the utterance `push` returned last. */ pub clip: Vec<f32> }
impl Spotter {
    pub fn new() -> Self { Self { mel: Mel::new(), rs: crate::dsp::Resampler::new(48000, 16000, 1), buf: vec![], utt: vec![], gap: 0, voiced: 0, pre: Default::default(), raw: vec![], praw: Default::default(), clip: vec![] } }
    /// Returns the features of a finished, short utterance.
    pub fn push(&mut self, x: &[f32], db: f32, vad: f32) -> Option<Template> {
        self.rs.push(x, &mut self.buf);
        while self.buf.len() >= 400 {
            let m = self.mel.run(&self.buf[..400]); let hop = self.buf.drain(..160);
            if self.utt.is_empty() { self.pre.push_back(m); self.praw.extend(hop); if self.pre.len() > 8 { self.pre.pop_front(); self.praw.drain(..160); } } else if self.utt.len() < 400 { self.utt.push(m); self.raw.extend(hop); }
        }
        if vad > 0.5 && db > -60.0 {
            if self.utt.is_empty() { self.utt.extend(self.pre.drain(..)); self.raw.extend(self.praw.drain(..)); }
            self.voiced += 1; self.gap = 0;
        } else if !self.utt.is_empty() {
            self.gap += 1;
            if self.gap >= 35 {
                let (v, mut u) = (std::mem::take(&mut self.voiced), std::mem::take(&mut self.utt));
                self.clip = std::mem::take(&mut self.raw);
                self.gap = 0;
                u.truncate(u.len().saturating_sub(28)); self.clip.truncate(u.len() * 160);
                if (25..=250).contains(&u.len()) && v >= 18 { return Some(features(&u)); }
            }
        }
        None
    }
}

/// 16 kHz sound to text and back; one byte a sample is plenty for hearing what was said.
pub fn pack(x: &[f32]) -> String { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(x.iter().map(|v| ((1.0 + 255.0 * v.abs().min(1.0)).ln() / 256f32.ln() * 127.0 * v.signum()).round() as i8 as u8).collect::<Vec<u8>>()) }
pub fn unpack(s: &str) -> Vec<f32> { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(s).unwrap_or_default().into_iter().map(|b| { let v = b as i8 as f32 / 127.0; (256f32.powf(v.abs()) - 1.0) / 255.0 * v.signum() }).collect() }

/// Mel-cepstra plus their slope, normalised so loudness and microphone colour drop out.
pub fn features(m: &[[f32; 40]]) -> Template {
    const C: usize = FEAT / 2;
    let peak = m.iter().map(|f| f.iter().sum::<f32>()).fold(1e-9, f32::max);
    let cep: Vec<[f32; C]> = m.iter().map(|f| {
        let l: Vec<f32> = f.iter().map(|v| (v / peak + 1e-5).ln()).collect();
        std::array::from_fn(|k| l.iter().enumerate().map(|(i, v)| v * (std::f32::consts::PI * (k + 1) as f32 * (i as f32 + 0.5) / 40.0).cos()).sum::<f32>() / 20.0)
    }).collect();
    let mut o: Template = (0..cep.len()).map(|t| {
        let (a, b) = (&cep[t.saturating_sub(2)], &cep[(t + 2).min(cep.len() - 1)]);
        cep[t].iter().copied().chain((0..C).map(|k| (b[k] - a[k]) * 0.6)).collect()
    }).collect();
    for k in 0..FEAT {
        let n = o.len() as f32;
        let mean = o.iter().map(|f| f[k]).sum::<f32>() / n;
        let sd = (o.iter().map(|f| (f[k] - mean).powi(2)).sum::<f32>() / n).sqrt().max(0.05);
        let w = if k < C { 1.0 } else { 0.5 };
        for f in o.iter_mut() { f[k] = ((f[k] - mean) / sd * w * 100.0).round() / 100.0; }
    }
    o
}
/// Average cost along the best time-warped path, infinite when lengths are too different.
pub fn dtw(a: &Template, b: &Template) -> f32 {
    let (n, m) = (a.len(), b.len());
    let r = n as f32 / m as f32;
    if !(0.55..=1.8).contains(&r) { return f32::INFINITY; }
    let band = (n.max(m) / 5 + n.abs_diff(m)).max(8);
    let mut prev = vec![f32::INFINITY; m + 1]; prev[0] = 0.0;
    for i in 1..=n {
        let mut cur = vec![f32::INFINITY; m + 1];
        let c = i * m / n;
        for j in c.saturating_sub(band).max(1)..=(c + band).min(m) {
            let d = a[i - 1].iter().zip(&b[j - 1]).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt();
            cur[j] = (prev[j - 1] + 2.0 * d).min(prev[j] + d).min(cur[j - 1] + d);
        }
        prev = cur;
    }
    prev[m] / (n + m) as f32
}
/// How far apart one person's own takes of a phrase usually are.
pub fn spread(t: &[Template]) -> f32 {
    let mut v = vec![];
    for i in 0..t.len() { for j in 0..i { v.push(dtw(&t[i], &t[j])); } }
    v.retain(|d| d.is_finite());
    if v.is_empty() { return 0.0; }
    v.iter().sum::<f32>() / v.len() as f32
}
pub fn score(t: &[Template], u: &Template) -> f32 {
    let mut d: Vec<f32> = t.iter().map(|t| dtw(t, u)).collect(); d.sort_by(f32::total_cmp);
    if d.len() > 1 { (d[0] + d[1]) / 2.0 } else { d[0] }
}
/// Higher hears more, and mishears more. Measured in examples/cmd_eval.rs.
const STRICT: f32 = 1.25;
/// Three takes in a row sound more alike than the same words an hour later, so the limit never gets tighter than this.
const FLOOR: f32 = 2.8;
pub fn matches(cmds: &BTreeMap<String, Vec<Template>>, u: &Template) -> Option<String> {
    let mut s: Vec<(f32, &String, f32)> = cmds.iter().filter(|(_, t)| t.len() >= 3).map(|(k, t)| (score(t, u), k, spread(t))).collect();
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (d, k, sp) = s.first()?;
    if *d > (sp * STRICT).clamp(FLOOR, 3.4) { return None; }
    if s.get(1).is_some_and(|n| n.0 < d * 1.08) { return None; }
    Some((*k).clone())
}

#[derive(Clone, Default, PartialEq, Debug)]
pub enum Job { #[default] None, Enrol, Record(String, u32) }

/// Takes being collected for one command. Nothing is saved, and nothing old is lost, until there are three good ones.
#[derive(Default)]
pub struct Takes { good: Vec<Template>, odd: Option<Template> }
const ALIKE: f32 = 3.1;
impl Takes {
    pub fn add(&mut self, v: &mut Voice, action: &str, t: Template) -> Result<usize, &'static str> {
        if v.cmds.iter().any(|(k, o)| k != action && o.len() >= 3 && score(o, &t) < spread(o) * STRICT) { return Err("similar"); }
        let like = |o: &Template| dtw(o, &t) <= ALIKE;
        if self.good.is_empty() || self.good.iter().any(like) {
            self.odd = None;
        } else if self.odd.as_ref().is_some_and(like) {
            // Said the new thing twice in a row: the earlier take was the slip, not this one.
            self.good = vec![self.odd.take().unwrap()];
        } else {
            self.odd = Some(t);
            return Err("different");
        }
        self.good.push(t);
        let n = self.good.len();
        if n >= 3 { v.cmds.insert(action.into(), std::mem::take(&mut self.good)); }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_speech_catches_up_in_tune() {
        let hz = 200.0;
        let x: Vec<f32> = (0..48000 * 3).map(|i| (i as f32 * hz * std::f32::consts::TAU / 48000.0).sin() * 0.3).collect();
        let mut h = Held::default(); h.push(&x[..24000]);
        let mut out = vec![];
        for c in x[24000..].chunks_exact(480) { h.push(c); let mut o = [0f32; 480]; h.pull(&mut o, true); out.extend(o); }
        assert!(h.len() < 1500, "still {} behind", h.len());
        let zc = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 / (out.len() as f32 / 48000.0);
        assert!((zc - hz).abs() < 6.0, "{zc} Hz");
        let jump = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(jump < 0.03, "click {jump}");
    }
    #[test]
    fn a_take_can_be_heard_again() {
        let x: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.2).sin() * 0.3).collect();
        assert!(unpack(&pack(&x)).iter().zip(&x).all(|(a, b)| (a - b).abs() < 0.02) && unpack("?").is_empty());
        // The sound belongs to the utterance: as long as its features, and not silent.
        let mut s = Spotter::new(); let mut t = None;
        for i in 0..200 { let on = (40..120).contains(&i); let f: Vec<f32> = (0..480).map(|k| if on { ((i * 480 + k) as f32 * 0.03).sin() * 0.2 } else { 0.0 }).collect(); if let Some(u) = s.push(&f, if on { -20.0 } else { -100.0 }, on as u32 as f32) { t = Some(u); } }
        let t = t.unwrap(); assert_eq!(s.clip.len(), t.len() * 160); assert!(s.clip.iter().map(|v| v * v).sum::<f32>() / s.clip.len() as f32 > 0.01);
    }
    fn phrase(seed: u32, wobble: u32) -> Template {
        let n = |r: &mut u32| { *r ^= *r << 13; *r ^= *r >> 17; *r ^= *r << 5; *r as f32 / u32::MAX as f32 * 2.0 - 1.0 };
        let (mut r, mut w) = (seed, wobble);
        let key: Vec<Vec<f32>> = (0..12).map(|_| (0..FEAT).map(|_| n(&mut r) * 1.6).collect()).collect();
        (0..80).map(|i| { let p = i as f32 / 80.0 * 11.0; let k = p as usize; let f = p - k as f32; (0..FEAT).map(|d| key[k][d] * (1.0 - f) + key[k + 1][d] * f + n(&mut w) * 0.25).collect() }).collect()
    }
    #[test]
    fn a_wrong_first_take_can_be_undone_by_carrying_on() {
        let (mut v, mut t) = (Voice::default(), Takes::default());
        assert_eq!(t.add(&mut v, "mute", phrase(5, 1)), Ok(1)); // slip
        assert_eq!(t.add(&mut v, "mute", phrase(77123, 2)), Err("different"));
        assert_eq!(t.add(&mut v, "mute", phrase(77123, 3)), Ok(2));
        assert_eq!(t.add(&mut v, "mute", phrase(77123, 4)), Ok(3));
        assert_eq!(matches(&v.cmds, &phrase(77123, 9)).as_deref(), Some("mute"));
        assert_eq!(matches(&v.cmds, &phrase(5, 9)), None);
    }
    #[test]
    fn very_even_takes_do_not_make_it_deaf() {
        let (mut v, mut t) = (Voice::default(), Takes::default());
        for _ in 0..3 { t.add(&mut v, "mute", phrase(5, 1)).unwrap(); }
        assert_eq!(matches(&v.cmds, &phrase(5, 9)).as_deref(), Some("mute")); assert_eq!(matches(&v.cmds, &phrase(77123, 9)), None);
    }
    #[test]
    fn an_abandoned_recording_keeps_the_old_command() {
        let (mut v, mut t) = (Voice::default(), Takes::default());
        for i in 1..4 { t.add(&mut v, "mute", phrase(5, i)).unwrap(); }
        assert_eq!(Takes::default().add(&mut v, "mute", phrase(77123, 1)), Ok(1));
        assert_eq!(matches(&v.cmds, &phrase(5, 9)).as_deref(), Some("mute"));
        assert_eq!(Takes::default().add(&mut v, "unmute", phrase(5, 8)), Err("similar"));
    }
}
