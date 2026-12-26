//! Somebody without echo removal sends the user's own voice back. It comes a moment later, through their room and two codecs,
//! so it cannot be subtracted; but its rise and fall is still that of the user's voice. Once the delay is known,
//! whatever is no louder than the expected echo is left out. What the person says themselves is louder and passes.
use crate::echo::{fft, C};
use std::collections::VecDeque;

const N: usize = 512;
const BANDS: usize = 14;
/// Edges in steps of 94 Hz: 190 Hz to 6 kHz.
const EDGE: [usize; BANDS + 1] = [2, 3, 4, 5, 6, 8, 10, 13, 16, 20, 25, 32, 40, 50, 64];
/// The echo comes 40 ms to 2 s later, counted in pieces of 10 ms.
const FIRST: usize = 4;
const LAGS: usize = 196;
/// How much of a room rings after the voice.
const RING: usize = 12;
/// Likeness from which it is an echo. Of 224 pairs of real voices without one, a single pair came above it.
const SURE: f32 = 0.5;
/// So much more than at any other delay.
const CLEAR: f32 = 1.5;
/// Pieces with a voice in them before anything is said about it, and pieces for which one delay has to stand out: about 1.5 s together.
const TALK: f32 = 120.0;
const FIRM: u32 = 30;
/// Nobody asked for it: then it takes more, and counts only pieces in which something could come back.
const PROVEN: f32 = 0.5;
const PROOF: f32 = 100.0;
/// Early likeness means little: this many pieces come first.
const HEARD: f32 = 200.0;
/// Below this likeness it is over.
const OVER: f32 = 0.3;
/// Likeness of the last half second from which it is the echo that is heard.
const HERE: f32 = 0.4;
type Bands = [f32; BANDS];

struct Ear { win: Vec<f32>, tw: Vec<C>, z: Vec<C> }
impl Default for Ear {
    fn default() -> Self {
        let tau = std::f32::consts::TAU;
        Self { win: (0..480).map(|i| 0.5 - 0.5 * (tau * i as f32 / 480.0).cos()).collect(), tw: (0..N / 2).map(|k| { let a = tau * k as f32 / N as f32; (a.cos(), -a.sin()) }).collect(), z: vec![(0.0, 0.0); N] }
    }
}
impl Ear {
    fn hear(&mut self, x: impl Iterator<Item = f32>) -> Bands {
        self.z.fill((0.0, 0.0)); for ((z, x), w) in self.z.iter_mut().zip(x).zip(&self.win) { z.0 = x * w; }
        fft(&mut self.z, &self.tw);
        std::array::from_fn(|b| self.z[EDGE[b]..EDGE[b + 1]].iter().map(|c| c.0 * c.0 + c.1 * c.1).sum::<f32>() / N as f32)
    }
}
/// Loudness as the ear takes it, so that a vowel does not outweigh everything else.
fn soft(p: f32) -> f32 { (p + 1e-9).powf(0.2) }

/// Only the syllables count, not who has the word: two people who take turns would look like opposites.
fn quick(slow: &mut Bands, p: &Bands) -> Bands { std::array::from_fn(|b| { let v = soft(p[b]); slow[b] += (v - slow[b]) * 0.05; v - slow[b] }) }

/// What the user sent, piece by piece.
#[derive(Default)]
pub struct Own { q: VecDeque<f32>, ear: Ear, past: VecDeque<(Bands, Bands, bool)>, slow: Bands, /** Pieces since something was last said. */ still: usize, /** Loudest of late. */ peak: f32 }
impl Own {
    pub fn say(&mut self, x: &[f32]) { if self.q.len() > 48000 { self.q.clear(); } self.q.extend(x); }
    /// Another 10 ms passed at the speaker.
    pub fn tick(&mut self) {
        // The microphone delivers in bursts; more than 100 ms is a clock that runs faster.
        if self.q.len() > 4800 { let d = self.q.len() - 960; self.q.drain(..d); }
        let n = self.q.len().min(480); let p = self.ear.hear(self.q.drain(..n));
        // The hiss of an open microphone is nobody's voice, and nothing of it comes back that could be heard.
        let loud = p.iter().sum::<f32>(); self.peak = loud.max(self.peak * 0.9995); let voice = loud > (self.peak * 1e-3).max(1e-5);
        self.still = if voice { 0 } else { self.still + 1 };
        self.past.push_front((if voice { p } else { [0.0; BANDS] }, quick(&mut self.slow, &p), self.still < 20)); self.past.truncate(FIRST + LAGS + RING);
    }
}

/// One way back: how late the echo comes and how loud it is.
struct Way { /** Sums per delay, over the pieces with a voice in them: ours squared, theirs squared, both, and how many. */ s: Vec<[f32; 4]>, lag: Option<usize>, g: Bands, /** For how many pieces the same delay stood out. */ firm: (usize, u32), /** At which delay it was proven, and how far that got. */ proof: (usize, f32), proven: bool, /** The sums at that delay over the last half second. */ near: [f32; 3] }
impl Default for Way { fn default() -> Self { Self { s: vec![[0.0; 4]; LAGS], lag: None, g: [0.0; BANDS], firm: (0, 0), proof: (0, 0.0), proven: false, near: [0.0; 3] } } }
impl Way {
    /// `p` is what came from them, `y` its quick part.
    fn learn(&mut self, own: &Own, p: &Bands, y: &Bands) {
        // Only while something could come back.
        if own.still > LAGS || own.past.len() < FIRST + LAGS + RING { return; }
        let a = 1.0 - 1.0 / 800.0; let yy: f32 = y.iter().map(|v| v * v).sum(); let (mut best, mut at) = (0.0, 0); let mut all = [0f32; LAGS];
        for (l, s) in self.s.iter_mut().enumerate() {
            let (_, x, talk) = &own.past[l + FIRST];
            if *talk { let (mut xx, mut xy) = (0.0, 0.0); for b in 0..BANDS { xx += x[b] * x[b]; xy += x[b] * y[b]; } *s = [s[0] * a + xx, s[1] * a + yy, s[2] * a + xy, s[3] * a + 1.0]; }
            let r = if s[3] < TALK { 0.0 } else { s[2] / (s[0] * s[1]).sqrt().max(1e-9) }; all[l] = r; if r > best { (best, at) = (r, l); }
        }
        // An echo has one delay. Two voices with a similar rhythm are alike at many.
        let next = all.iter().enumerate().filter(|(l, _)| l.abs_diff(at) > 12).fold(0.0, |m, (_, r)| r.max(m));
        self.firm = if best > SURE && best > next * CLEAR { if self.firm.0.abs_diff(at) <= 2 { (at, self.firm.1 + 1) } else { (at, 0) } } else { (at, 0) };
        if own.past[at + FIRST].2 {
            if self.proof.0.abs_diff(at) > 2 { self.proof.1 -= 4.0; if self.proof.1 <= 0.0 { self.proof = (at, 0.0); } }
            else if best > PROVEN && best > next * CLEAR && self.s[at][3] > HEARD { self.proof.1 = (self.proof.1 + 1.0).min(PROOF); }
            else { self.proof.1 = (self.proof.1 - 1.0).max(0.0); }
        }
        // The delay hardly ever changes, so it is kept until another one is just as clear.
        if self.firm.1 >= FIRM { if self.lag.is_none_or(|l| l.abs_diff(at) > 3) { self.g = [0.0; BANDS]; } self.lag = Some(at); }
        else if self.lag.is_some_and(|l| all[l.saturating_sub(2)..(l + 3).min(LAGS)].iter().all(|r| *r < 0.15)) { self.lag = None; }
        self.proven = self.lag.is_some_and(|l| all[l.saturating_sub(2)..(l + 3).min(LAGS)].iter().any(|r| *r > OVER) && (self.proven || self.proof.1 >= PROOF && l.abs_diff(self.proof.0) <= 3));
        let Some(l) = self.lag else { return };
        // Learn how loud the echo is only while it is what we hear. The person's own speech would count as a loud echo and then be muted.
        let (_, x, talk) = &own.past[l + FIRST]; if !talk { return; }
        for b in 0..BANDS { for (n, v) in self.near.iter_mut().zip([x[b] * x[b], y[b] * y[b], x[b] * y[b]]) { *n += v; } }
        let like = self.near[2] / (self.near[0] * self.near[1]).sqrt().max(1e-9); for n in &mut self.near { *n *= 0.98; }
        if like < HERE { return; }
        // Every second piece is below it; `echo` adds room above.
        for b in 0..BANDS {
            let e = self.sent(own, b); if e < 1e-6 { continue; } let q = p[b] / e;
            if self.g[b] == 0.0 { self.g[b] = q.max(1e-6); } else if q > self.g[b] { self.g[b] *= 1.025; } else { self.g[b] *= 0.98; }
        }
    }
    /// What could be coming back right now; nothing while the delay is not known.
    fn sent(&self, own: &Own, b: usize) -> f32 { let Some(l) = self.lag else { return 0.0 }; let l = l + FIRST; (l.saturating_sub(3)..l + RING).map(|i| own.past[i].0[b] * if i > l + 3 { 0.7f32.powi((i - l - 3) as i32) } else { 1.0 }).fold(0.0, f32::max) }
}

/// One person who sends it back. Their loudspeaker plays everybody, so the voices of the others return as well, by a shorter way.
#[derive(Default)]
pub struct Back { /** Nobody asked for it: only what is proven to be an echo is taken out. */ careful: bool, ear: Ear, slow: Bands, me: Way, rest: Way, /** What everybody else said, as it was heard here. */ others: Own, /** What came from this person just now. */ now: Vec<f32>, hold: u32, wet: Option<f32> }
impl Back {
    pub fn new(careful: bool) -> Self { Self { careful, ..Default::default() } }
    /// 10 ms of their stereo, in place.
    pub fn run(&mut self, own: &Own, x: &mut [f32]) {
        self.now.clear(); self.now.extend(x.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5));
        let p = self.ear.hear(self.now.iter().copied()); self.learn(own, &p);
        let from = self.wet.unwrap_or(1.0); let to = if self.echo(own, &p) { 0.0 } else { 1.0 };
        let n = (x.len() / 2) as f32;
        for (i, c) in x.chunks_exact_mut(2).enumerate() { let v = from + (to - from) * i as f32 / n; c[0] *= v; c[1] *= v; }
        self.wet = Some(to);
        // What is left of it counts as said by this person, or the echo of one would hide the voice of another.
        for (n, c) in self.now.iter_mut().zip(x.chunks_exact(2)) { *n = (c[0] + c[1]) * 0.5; }
    }
    /// An echo is known to come from this person.
    pub fn found(&self) -> bool { self.me.proven || self.rest.proven }
    /// And that was heard just now, not only true when the user last said something.
    pub fn fresh(&self, own: &Own) -> bool { self.me.proven && own.still <= LAGS || self.rest.proven && self.others.still <= LAGS }
    /// Called after every piece with the sum of everybody as `run` left them. Somebody who sent nothing was silent, and that is worth knowing too.
    pub fn rest(&mut self, own: &Own, all: &[f32]) {
        if self.now.is_empty() { self.learn(own, &[0.0; BANDS]); self.wet = None; self.others.say(all); }
        else { for (n, a) in self.now.iter_mut().zip(all) { *n = a - *n; } self.others.say(&self.now); self.now.clear(); }
        self.others.tick();
    }
    fn learn(&mut self, own: &Own, p: &Bands) { let y = quick(&mut self.slow, p); self.me.learn(own, p, &y); self.rest.learn(&self.others, p, &y); }
    fn echo(&mut self, own: &Own, p: &Bands) -> bool {
        let (mut all, mut mine, mut any) = (0.0, 0.0, false);
        for b in 0..BANDS { let (m, r) = (if self.careful && !self.me.proven { 0.0 } else { self.me.sent(own, b) }, if self.careful && !self.rest.proven { 0.0 } else { self.rest.sent(&self.others, b) }); any |= m.max(r) > 1e-6; all += soft(p[b]); mine += soft(p[b].min((m * self.me.g[b] + r * self.rest.g[b]) * 4.0)); }
        let now = mine > all * 0.85 && all > 0.0 && any;
        self.hold = if now { 6 } else { self.hold.saturating_sub(1) };
        now || self.hold > 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Syllables of noise.
    fn talk(secs: usize, seed: u32) -> Vec<f32> {
        let mut r = seed; let mut n = move || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 }; let (mut v, beat) = (0.0, 6000 + seed as usize * 37); // everybody has their own rhythm
        (0..secs * 48000).map(|i| { if i % beat == 0 { v = (n() + 0.4).max(0.0); } n() * v * 0.4 }).collect()
    }
    /// How much of the echo and of the person is left after twelve seconds, taking turns of two seconds. The echo comes 400 ms late, in another tone.
    fn left(gain: f32, careful: bool) -> (f32, f32, bool) {
        let (me, them) = (talk(30, 5), talk(30, 77)); let (mut own, mut b) = (Own::default(), Back::new(careful)); let mut lp = 0.0;
        let mut e = [[0f32; 2]; 2]; let on = |i: usize| i / 96000 % 2 == 0;
        for k in 0..3000 {
            own.say(&(k * 480..(k + 1) * 480).map(|i| if on(i) { me[i] } else { 0.0 }).collect::<Vec<_>>()); own.tick();
            let mut x: Vec<f32> = (k * 480..(k + 1) * 480).flat_map(|i| { let q = i.checked_sub(19200).filter(|q| on(*q)).map_or(0.0, |q| me[q]); lp += (q - lp) * 0.4; let v = lp * gain + if on(i) || on(i.saturating_sub(24000)) { 0.0 } else { them[i] }; [v, v] }).collect();
            let was = x.iter().map(|v| v * v).sum::<f32>(); b.run(&own, &mut x); let x_all: Vec<f32> = x.iter().step_by(2).copied().collect(); b.rest(&own, &x_all);
            if k > 1200 { let r = &mut e[(!on(k * 480) && !on((k * 480).saturating_sub(24000))) as usize]; r[0] += was; r[1] += x.iter().map(|v| v * v).sum::<f32>(); }
        }
        (e[0][1] / e[0][0].max(1e-9), e[1][1] / e[1][0], b.found())
    }
    #[test]
    fn my_echo_goes_and_the_person_stays() {
        for careful in [false, true] {
            let (echo, them, found) = left(0.4, careful); assert!(echo < 0.02 && them > 0.9 && found, "{echo} {them}");
            let (_, them, found) = left(0.0, careful); assert!(them == 1.0 && !found);
        }
    }
    /// Their loudspeaker plays a friend, 250 ms after we heard that friend, and the user says nothing.
    #[test]
    fn the_voice_of_a_friend_goes_too() {
        let (friend, them) = (talk(20, 5), talk(20, 77)); let (mut own, mut b) = (Own::default(), Back::default()); let mut e = [[0f32; 2]; 2]; let on = |i: usize| i / 96000 % 2 == 0;
        for k in 0..2000 {
            own.say(&[0.0; 480]); own.tick(); let at = |i: usize| if on(i) { friend[i] } else { 0.0 };
            let mut x: Vec<f32> = (k * 480..(k + 1) * 480).flat_map(|i: usize| { let v = i.checked_sub(12000).map_or(0.0, at) * 0.4 + if on(i) || on(i.saturating_sub(24000)) { 0.0 } else { them[i] }; [v, v] }).collect();
            let was = x.iter().map(|v| v * v).sum::<f32>(); b.run(&own, &mut x); let all: Vec<f32> = x.iter().step_by(2).zip(k * 480..).map(|(v, i)| v + at(i)).collect(); b.rest(&own, &all);
            if k > 1200 { let r = &mut e[(!on(k * 480) && !on((k * 480).saturating_sub(24000))) as usize]; r[0] += was; r[1] += x.iter().map(|v| v * v).sum::<f32>(); }
        }
        assert!(e[0][1] < e[0][0] * 0.02 && e[1][1] > e[1][0] * 0.9, "{e:?}");
    }
    /// A friend talks for 12 s, then the person does, while the friend's microphone stays open and hisses.
    #[test]
    fn hiss_does_not_hide_the_person() {
        let (friend, them) = (talk(24, 5), talk(24, 77)); let mut r = 99u32; let hiss: Vec<f32> = (0..24 * 48000).map(|_| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r as f32 / u32::MAX as f32 - 0.5) * 0.01 }).collect();
        let at = |i: usize| hiss[i] + if i < 576000 { friend[i] } else { 0.0 }; let (mut own, mut b, mut e) = (Own::default(), Back::default(), [0f32; 2]);
        for k in 0..2400 {
            own.say(&[0.0; 480]); own.tick();
            let mut x: Vec<f32> = (k * 480..(k + 1) * 480).flat_map(|i: usize| { let v = i.checked_sub(12000).map_or(0.0, at) * 0.4 + if i < 624000 { 0.0 } else { them[i] }; [v, v] }).collect();
            let was = x.iter().map(|v| v * v).sum::<f32>(); b.run(&own, &mut x); let all: Vec<f32> = x.iter().step_by(2).zip(k * 480..).map(|(v, i)| v + at(i)).collect(); b.rest(&own, &all);
            if k > 1300 { e[0] += was; e[1] += x.iter().map(|v| v * v).sum::<f32>(); }
        }
        assert!(e[1] > e[0] * 0.85, "{e:?}");
    }
    /// Two people send back everybody, each other included, and both are cleaned. Then what they say themselves has to stay.
    #[test]
    fn two_at_once_do_not_silence_each_other() {
        let n = 30 * 48000; let v = [talk(30, 5), talk(30, 77), talk(30, 41)]; let who = |i: usize| i / 96000 % 3; // the friend, then one, then the other
        let mut out = [vec![0f32; n], vec![0f32; n]];
        for i in 0..n { for p in 0..2 { let j = i.checked_sub(12000 + p * 2880); let heard = j.map_or(0.0, |j| out[1 - p][j] + if who(j) == 0 { v[0][j] } else { 0.0 }); out[p][i] = heard * 0.3 + if who(i) == p + 1 { v[p + 1][i] } else { 0.0 }; } }
        let (mut own, mut b, mut e) = (Own::default(), [Back::default(), Back::default()], [[0f32; 2]; 2]);
        for k in 0..n / 480 {
            let at = k * 480..(k + 1) * 480; own.say(&[0.0; 480]); own.tick(); let mut all: Vec<f32> = at.clone().map(|i| if who(i) == 0 { v[0][i] } else { 0.0 }).collect();
            for p in 0..2 {
                let mut x: Vec<f32> = out[p][at.clone()].iter().flat_map(|v| [*v, *v]).collect(); let was = x.iter().map(|v| v * v).sum::<f32>(); b[p].run(&own, &mut x);
                for (a, c) in all.iter_mut().zip(x.chunks_exact(2)) { *a += c[0]; }
                if k > 1200 && who(k * 480) == p + 1 { e[p][0] += was; e[p][1] += x.iter().map(|v| v * v).sum::<f32>(); }
            }
            for b in &mut b { b.rest(&own, &all); }
        }
        for e in e { assert!(e[1] > e[0] * 0.8, "{e:?}"); }
    }
}
