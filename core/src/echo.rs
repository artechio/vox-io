//! Is there an echo at all? With a headset there is none, and the canceller then eats the user's own voice
//! whenever somebody else talks. So it steps aside, but only after it is proven that no echo can be heard:
//! an echo that gets through bothers everybody, a rough voice for some seconds only a little.
use crate::dsp::{rms_db, Resampler};
use std::collections::VecDeque;

const N: usize = 4096; // half a second at 8 kHz
const HOP: usize = 512;
/// One side may wait this long (200 ms) for the other.
const WAIT: usize = 1600;
/// Echo against the user's own voice. Never against the loudspeaker: a quiet microphone is made louder later, and its echo with it.
/// Fainter than -43 dB is what leaks out of a headset.
const QUIET: f32 = 5e-5;
const HEARD: f32 = 1e-4;
/// Louder than this, it is no proof of silence, whatever the correlation says.
const UNSURE: f32 = 1.5e-3;
/// Pieces of 64 ms in which others talk, the user does not, and no echo comes: 6 s, and 30 s once there was one.
/// While the user talks too, an echo could hide behind the voice.
const PROOF: u32 = 94;
const DOUBT: u32 = 470;
pub(crate) type C = (f32, f32);

pub(crate) fn fft(x: &mut [C], tw: &[C]) {
    let n = x.len(); let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { x.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let (h, s) = (len / 2, n / len);
        for c in x.chunks_exact_mut(len) { for k in 0..h { let (w, a, b) = (tw[k * s], c[k], c[k + h]); let t = (b.0 * w.0 - b.1 * w.1, b.0 * w.1 + b.1 * w.0); c[k] = (a.0 + t.0, a.1 + t.1); c[k + h] = (a.0 - t.0, a.1 - t.1); } }
        len *= 2;
    }
}

pub struct EchoWatch { /** Least and most the far side was ahead lately, and for how many pieces. */ ahead: (isize, isize, u32), fr: Resampler, nr: Resampler, fq: Vec<f32>, nq: Vec<f32>, far: VecDeque<f32>, near: VecDeque<f32>, win: Vec<f32>, tw: Vec<C>, s: Vec<C>, /** For its strength: what both sides share, and the power of the far one. Moments of a loud microphone count less. */ both: Vec<C>, pow: Vec<f32>, /** The same, but quick to forget: somebody who takes the headset off must not wait for the long one. */ both2: Vec<C>, pow2: Vec<f32>, /** How much of the speaker gets into the microphone, from when an echo was heard for sure. A shout makes the echo faint against the voice, but this stays. */ path: f32, /** Loudest of late on either side. */ voice: f32, loud: f32, seen: u32, none: u32, need: u32, last: f32, clear: bool, told: u32 }
impl EchoWatch {
    pub fn new() -> Self {
        let tau = std::f32::consts::TAU;
        Self { fr: Resampler::new(48000, 8000, 1), nr: Resampler::new(48000, 8000, 1), fq: vec![], nq: vec![], ahead: (isize::MAX, isize::MIN, 0), far: vec![0.0; N].into(), near: vec![0.0; N].into(),
            win: (0..N).map(|i| 0.5 - 0.5 * (tau * i as f32 / N as f32).cos()).collect(), tw: (0..N / 2).map(|k| { let a = tau * k as f32 / N as f32; (a.cos(), -a.sin()) }).collect(), s: vec![(0.0, 0.0); N], both: vec![(0.0, 0.0); N], pow: vec![0.0; N], both2: vec![(0.0, 0.0); N], pow2: vec![0.0; N], path: 0.0, voice: 0.0, loud: 0.0, seen: 0, none: 0, need: PROOF, last: 1.0, clear: false, told: 0 }
    }
    /// How loud the echo is against the voice, in dB.
    pub fn level(&self) -> f32 { 10.0 * self.last.max(1e-10).log10() }
    pub fn far(&mut self, x: &[f32]) { self.fr.push(x, &mut self.fq); }
    /// Nobody can hear the speaker through this microphone, says Windows (headphones). An echo that is found still counts.
    pub fn headphones(&mut self) { self.clear = true; }
    /// Somebody hears an echo from here, so what was proven may be wrong. Each time it takes twice as long to prove it again, and after
    /// four times it is not believed: whoever says it on and on, or hears the voice through the air of the same room, must not keep the canceller on.
    pub fn told(&mut self) { if !self.clear { self.need = self.need.max(DOUBT); return; } if self.told >= 4 { return; } self.need = DOUBT << self.told; self.told += 1; self.clear = false; self.none = 0; }
    /// True unless it is proven that there is no echo.
    pub fn near(&mut self, x: &[f32]) -> bool {
        self.nr.push(x, &mut self.nq);
        // Both arrive in bursts, but what stays ahead for a whole second is a piece the other side lost, or a slower clock.
        // Without this the echo would seem to come before its cause, or too late to be found.
        let d = self.fq.len() as isize - self.nq.len() as isize;
        self.ahead = (self.ahead.0.min(d), self.ahead.1.max(d), self.ahead.2 + 1);
        if self.ahead.2 >= 100 {
            let (lo, hi, _) = self.ahead;
            if lo > 40 { self.fq.drain(..(lo as usize).min(self.fq.len())); }
            else if hi < -400 { self.nq.drain(..((-hi) as usize - 160).min(self.nq.len())); }
            self.ahead = (isize::MAX, isize::MIN, 0);
        }
        if self.fq.len() > 8000 { self.fq.clear(); }
        // A speaker that is not there counts as silent.
        if self.nq.len() > HOP + WAIT && self.fq.len() < HOP { self.fq.resize(HOP, 0.0); }
        while self.nq.len() >= HOP && self.fq.len() >= HOP {
            self.near.drain(..HOP); self.near.extend(self.nq.drain(..HOP));
            self.far.drain(..HOP); self.far.extend(self.fq.drain(..HOP));
            self.look();
        }
        !self.clear
    }
    fn look(&mut self) {
        let f = self.far.make_contiguous(); // the oldest first
        if rms_db(f) < -50.0 { return; }
        // A microphone that is switched off says nothing about the way between them.
        let near = self.near.iter().map(|v| v * v).sum::<f32>() / N as f32;
        if near < 1e-10 { return; }
        let fade = (-(HOP as f32) / 8000.0 / 180.0).exp();
        self.voice = near.max(self.voice * fade);
        self.loud = (f.iter().map(|v| v * v).sum::<f32>() / N as f32).max(self.loud * fade);
        // Both real signals in one transform, then only the phase of what they have in common.
        let mut z: Vec<C> = f.iter().zip(&self.near).zip(&self.win).map(|((f, m), w)| (f * w, m * w)).collect();
        fft(&mut z, &self.tw);
        let (a, b) = ((-(HOP as f32) / 8000.0 / 3.0).exp(), (-(HOP as f32) / 8000.0 / 10.0).exp());
        let (w, w2) = ((1.0 - b) / (near + self.voice * 1e-3 + 1e-12), (1.0 - a) / (near + self.voice * 0.03 + 1e-12));
        for k in 0..N {
            let (p, q) = (z[k], z[(N - k) % N]);
            let (x, y) = (((p.0 + q.0) * 0.5, (p.1 - q.1) * 0.5), ((p.1 + q.1) * 0.5, (q.0 - p.0) * 0.5));
            let c = (x.0 * y.0 + x.1 * y.1, x.0 * y.1 - x.1 * y.0); // conj(far) * mic
            let n = (1.0 - a) / ((c.0 * c.0 + c.1 * c.1).sqrt() + 1e-9);
            self.s[k] = (self.s[k].0 * a + c.0 * n, self.s[k].1 * a + c.1 * n);
            self.both[k] = (self.both[k].0 * b + c.0 * w, self.both[k].1 * b + c.1 * w);
            self.pow[k] = self.pow[k] * b + (x.0 * x.0 + x.1 * x.1) * w;
            self.both2[k] = (self.both2[k].0 * a + c.0 * w2, self.both2[k].1 * a + c.1 * w2);
            self.pow2[k] = self.pow2[k] * a + (x.0 * x.0 + x.1 * x.1) * w2;
        }
        // Inverse through the conjugate; only the shape matters, not the scale.
        let mut r: Vec<C> = self.s.iter().map(|v| (v.0, -v.1)).collect(); fft(&mut r, &self.tw);
        let rms = (r.iter().map(|v| v.0 * v.0).sum::<f32>() / N as f32).sqrt();
        let (lag, peak) = r[8..3200].iter().enumerate().fold((8, 0f32), |m, (i, v)| if v.0 > m.1 { (i + 8, v.0) } else { m });
        let way = self.gain(lag, &self.both, &self.pow); let mut echo = way * self.loud / self.voice;
        // Learned while the echo is beyond doubt, and kept as long as it still looks like that; what is no longer heard is forgotten in some minutes.
        let sure = peak > 6.0 * rms && self.seen >= 6; let there = self.path > 0.0 && way > self.path * 0.25;
        if sure { self.path = if self.path > 0.0 { self.path + (way - self.path) * 0.03 } else { way }; } else if !(there && peak > 5.5 * rms) { self.path *= fade; }
        if self.clear { echo = echo.max(self.gain(lag, &self.both2, &self.pow2) * self.loud / self.voice); }
        self.last = echo;
        // When both talk without a pause, chance alone looks like a faint echo. Then the correlation has to agree.
        if echo > HEARD && peak > 5.5 * rms {
            self.seen += 1; self.none = 0;
            if self.seen >= 4 {
                // The long memory still speaks of the time without an echo.
                if self.clear { self.clear = false; self.both.clone_from(&self.both2); self.pow.clone_from(&self.pow2); }
                if self.seen >= 16 && peak > 9.0 * rms { self.need = self.need.max(DOUBT); }
            }
        } else {
            self.seen = 0;
            if echo > UNSURE { self.none = 0; } else if echo < QUIET && !there && near < self.voice * 0.1 { self.none += 1; if self.none >= self.need { self.clear = true; } }
        }
    }
    /// Energy of the way from speaker to microphone: its strongest point and 100 ms of room after it, without what chance puts everywhere.
    fn gain(&self, lag: usize, both: &[C], pow: &[f32]) -> f32 {
        let floor = pow.iter().sum::<f32>() / N as f32 * 0.01 + 1e-20;
        let mut h: Vec<C> = both.iter().zip(pow).map(|(c, p)| (c.0 / (p + floor), -c.1 / (p + floor))).collect();
        fft(&mut h, &self.tw);
        let e = |r: std::ops::Range<usize>| h[r].iter().map(|v| (v.0 / N as f32).powi(2)).sum::<f32>();
        // The second half of the circle would be an echo before its cause: nothing but chance.
        let chance = e(N - 800..N - 80) / 720.0;
        (e(lag - 4..lag + 800) - chance * 804.0).max(e(lag - 4..lag + 40) - chance * 44.0).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Somebody talks out of the speaker, the user now and then, and the microphone hears the speaker 50 ms later with `gain`. `mic` is its own level.
    /// True for every 10 ms in which the canceller stays in use.
    fn run(secs: usize, gain: f32, mic: f32, me: impl Fn(usize) -> bool, there: impl Fn(usize) -> bool) -> Vec<bool> {
        let mut r = 7u32; let mut n = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 };
        let mut lp = 0.0; let far: Vec<f32> = (0..secs * 48000).map(|i| { lp += (n() - lp) * 0.3; lp * (0.2 + 0.8 * (i as f32 / 9000.0).sin().abs()) }).collect();
        let mut w = EchoWatch::new();
        (0..secs * 100).filter_map(|i| {
            w.far(&far[i * 480..][..480]); if !there(i) { return None; }
            let x: Vec<f32> = (i * 480..(i + 1) * 480).map(|k| mic * (n() * 2e-3 + if me(i) { n() * 0.2 * (k as f32 / 7000.0).sin().abs() } else { 0.0 } + if k > 2400 { far[k - 2400] * gain } else { 0.0 })).collect();
            Some(w.near(&x))
        }).collect()
    }
    const TALK: fn(usize) -> bool = |i| i % 700 < 350;
    #[test]
    fn a_headset_is_let_through_and_an_echo_never() {
        for mic in [1.0, 0.1] {
            assert!(!run(40, 0.0, mic, TALK, |_| true)[3900], "headset, {mic}");
            assert!(!run(40, 0.001, mic, TALK, |_| true)[3900], "leakage, {mic}");
            for gain in [0.05, 0.3] { assert!(run(30, gain, mic, TALK, |_| true).iter().all(|x| *x), "echo {gain}, {mic}"); }
            assert!(run(30, 0.05, mic, |_| false, |_| true).iter().all(|x| *x), "silent user, {mic}");
        }
    }
    #[test]
    fn lost_pieces_do_not_hide_it() {
        assert!(run(40, 0.1, 0.2, TALK, |i| !(i % 200 < 8 && (200..1400).contains(&i))).iter().all(|x| *x));
        assert!(run(40, 0.1, 0.2, TALK, |i| !(300..330).contains(&i)).iter().all(|x| *x));
    }
    #[test]
    fn a_headset_taken_off_is_noticed_soon() {
        let mut r = 9u32; let mut n = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 };
        let far: Vec<f32> = (0..60 * 48000).map(|i| n() * 0.3 * (0.2 + 0.8 * (i as f32 / 9000.0).sin().abs())).collect(); let mut w = EchoWatch::new();
        let on: Vec<bool> = (0..6000).map(|i| { w.far(&far[i * 480..][..480]);
            let x: Vec<f32> = (i * 480..(i + 1) * 480).map(|k| n() * 2e-3 + if TALK(i) { n() * 0.2 * (k as f32 / 7000.0).sin().abs() } else { 0.0 } + if i >= 3850 { far[k - 2400] * 0.1 } else { 0.0 }).collect(); w.near(&x) }).collect();
        assert!(!on[3840]); assert!(on[4050..].iter().all(|x| *x), "{:?}", on[3850..].iter().rposition(|x| !*x));
    }
    /// Seen in a log: an echo 31 dB below the voice, one shout, and the canceller went although nothing about the echo had changed.
    #[test]
    fn a_shout_does_not_hide_an_echo() {
        for (loud, long) in [(3.0, 200), (4.0, 100)] { for gain in [0.008, 0.012, 0.02] {
            let mut r = 11u32; let mut n = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 };
            let far: Vec<f32> = (0..120 * 48000).map(|i| n() * 0.3 * (0.2 + 0.8 * (i as f32 / 9000.0).sin().abs())).collect(); let mut w = EchoWatch::new(); let mut l = vec![];
            let on: Vec<bool> = (0..12000).map(|i| { w.far(&far[i * 480..][..480]); let me = if (3000..3000 + long).contains(&i) { loud } else if TALK(i) { 1.0 } else { 0.0 };
                let x: Vec<f32> = (i * 480..(i + 1) * 480).map(|k| n() * 2e-3 + me * n() * 0.2 * (k as f32 / 7000.0).sin().abs() + if k > 2400 { far[k - 2400] * gain } else { 0.0 }).collect(); let y = w.near(&x); if i % 1000 == 999 { l.push(w.level().round()); } y }).collect();
            assert!(on.iter().all(|x| *x), "shout {loud} for {long}0 ms, echo {gain}: gone at {:?} of 12000, {l:?}", on.iter().position(|x| !*x));
        } }
    }
    #[test]
    fn headphones_go_first_until_an_echo_is_heard() {
        let mut w = EchoWatch::new(); w.headphones(); assert!(!w.near(&[0.0; 480]));
    }
}
