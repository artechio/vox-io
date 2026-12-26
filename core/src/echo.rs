//! Is there an echo at all? With a headset there is none, and the canceller then eats the user's own voice
//! whenever somebody else talks. So its output is used only while an echo can be heard in the microphone.
use crate::dsp::{rms_db, Resampler};
use std::collections::VecDeque;

const N: usize = 4096; // half a second at 8 kHz
const HOP: usize = 512;
/// One side may wait this long (200 ms) for the other.
const WAIT: usize = 1600;
/// Fainter than -42 dB is what leaks out of a headset. Nobody hears it, and cancelling it costs more than it gives.
const LEAK: f32 = 6.3e-5;
type C = (f32, f32);

fn fft(x: &mut [C], tw: &[C]) {
    let n = x.len(); let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { x.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        let (h, s) = (len / 2, n / len);
        for c in x.chunks_exact_mut(len) { for k in 0..h { let (w, a, b) = (tw[k * s], c[k], c[k + h]); let t = (b.0 * w.0 - b.1 * w.1, b.0 * w.1 + b.1 * w.0); c[k] = (a.0 + t.0, a.1 + t.1); c[k + h] = (a.0 - t.0, a.1 - t.1); } }
        len *= 2;
    }
}

pub struct EchoWatch { /** Least and most the far side was ahead lately, and for how many pieces. */ ahead: (isize, isize, u32), fr: Resampler, nr: Resampler, fq: Vec<f32>, nq: Vec<f32>, far: VecDeque<f32>, near: VecDeque<f32>, win: Vec<f32>, tw: Vec<C>, s: Vec<C>, /** For its strength: what both sides share, and the power of the far one. Moments of a loud microphone count less. */ both: Vec<C>, pow: Vec<f32>, seen: u32, hold: u32 }
impl EchoWatch {
    pub fn new() -> Self {
        let tau = std::f32::consts::TAU;
        Self { fr: Resampler::new(48000, 8000, 1), nr: Resampler::new(48000, 8000, 1), fq: vec![], nq: vec![], ahead: (isize::MAX, isize::MIN, 0), far: vec![0.0; N].into(), near: vec![0.0; N].into(),
            win: (0..N).map(|i| 0.5 - 0.5 * (tau * i as f32 / N as f32).cos()).collect(), tw: (0..N / 2).map(|k| { let a = tau * k as f32 / N as f32; (a.cos(), -a.sin()) }).collect(), s: vec![(0.0, 0.0); N], both: vec![(0.0, 0.0); N], pow: vec![0.0; N], seen: 0, hold: 0 }
    }
    pub fn far(&mut self, x: &[f32]) { self.fr.push(x, &mut self.fq); }
    /// True while an echo is there. Once found it counts for another minute of others talking.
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
        self.hold > 0
    }
    fn look(&mut self) {
        let f = self.far.make_contiguous(); // the oldest first
        if rms_db(f) < -50.0 { return; }
        // A microphone that is switched off says nothing about the way between them.
        let near = self.near.iter().map(|v| v * v).sum::<f32>() / N as f32;
        if near < 3e-8 { return; }
        // Both real signals in one transform, then only the phase of what they have in common.
        let mut z: Vec<C> = f.iter().zip(&self.near).zip(&self.win).map(|((f, m), w)| (f * w, m * w)).collect();
        fft(&mut z, &self.tw);
        let (a, b) = ((-(HOP as f32) / 8000.0 / 3.0).exp(), (-(HOP as f32) / 8000.0 / 10.0).exp());
        let w = (1.0 - b) / (near + 1e-6);
        for k in 0..N {
            let (p, q) = (z[k], z[(N - k) % N]);
            let (x, y) = (((p.0 + q.0) * 0.5, (p.1 - q.1) * 0.5), ((p.1 + q.1) * 0.5, (q.0 - p.0) * 0.5));
            let c = (x.0 * y.0 + x.1 * y.1, x.0 * y.1 - x.1 * y.0); // conj(far) * mic
            let n = (1.0 - a) / ((c.0 * c.0 + c.1 * c.1).sqrt() + 1e-9);
            self.s[k] = (self.s[k].0 * a + c.0 * n, self.s[k].1 * a + c.1 * n);
            self.both[k] = (self.both[k].0 * b + c.0 * w, self.both[k].1 * b + c.1 * w);
            self.pow[k] = self.pow[k] * b + (x.0 * x.0 + x.1 * x.1) * w;
        }
        // Inverse through the conjugate; only the shape matters, not the scale.
        let mut r: Vec<C> = self.s.iter().map(|v| (v.0, -v.1)).collect(); fft(&mut r, &self.tw);
        let rms = (r.iter().map(|v| v.0 * v.0).sum::<f32>() / N as f32).sqrt();
        let (lag, peak) = r[8..3200].iter().enumerate().fold((0, 0f32), |m, (i, v)| if v.0 > m.1 { (i + 8, v.0) } else { m });
        let found = peak > 9.0 * rms && self.gain(lag) > LEAK;
        if found { self.seen += 1; if self.seen >= 4 { self.hold = 940; } } else { self.seen = 0; self.hold = self.hold.saturating_sub(1); }
    }
    /// Energy of the way from speaker to microphone, around its strongest point.
    fn gain(&self, lag: usize) -> f32 {
        let floor = self.pow.iter().sum::<f32>() / N as f32 * 0.01 + 1e-20;
        let mut h: Vec<C> = self.both.iter().zip(&self.pow).map(|(c, p)| (c.0 / (p + floor), -c.1 / (p + floor))).collect();
        fft(&mut h, &self.tw);
        h[lag - 4..(lag + 40).min(N)].iter().map(|v| (v.0 / N as f32).powi(2)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Talk-like noise from the speaker, and a microphone that hears it 50 ms later. Tells after how many seconds from `from` the echo is noticed.
    fn when(secs: usize, from: usize, gain: f32, mic: impl Fn(usize) -> Option<bool>) -> (Option<f32>, bool) {
        let mut r = 7u32; let mut n = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r as f32 / u32::MAX as f32 - 0.5 };
        let mut lp = 0.0; let far: Vec<f32> = (0..secs * 48000).map(|i| { lp += (n() - lp) * 0.3; lp * (0.2 + 0.8 * (i as f32 / 9000.0).sin().abs()) }).collect();
        let (mut w, mut first, mut last) = (EchoWatch::new(), None, false);
        for i in 0..secs * 100 {
            w.far(&far[i * 480..][..480]);
            // None: the microphone delivers nothing. false: digital silence.
            let Some(on) = mic(i) else { continue };
            let x: Vec<f32> = (i * 480..(i + 1) * 480).map(|k| if on { n() * 1e-3 + if k > 2400 { far[k - 2400] * gain } else { 0.0 } } else { 0.0 }).collect();
            last = w.near(&x);
            if last && first.is_none() && i >= from * 100 { first = Some(i as f32 / 100.0 - from as f32); }
        }
        (first, last)
    }
    #[test]
    fn an_echo_is_found_and_leakage_is_not() {
        assert!(when(6, 0, 0.3, |_| Some(true)).0.is_some_and(|t| t < 2.0));
        assert_eq!(when(12, 0, 0.003, |_| Some(true)).0, None);
    }
    #[test]
    fn a_silent_microphone_does_not_hide_it() { let t = when(10, 5, 0.3, |i| Some(i >= 500)).0; assert!(t.is_some_and(|t| t < 2.0), "{t:?}"); }
    #[test]
    fn lost_pieces_do_not_hide_it() {
        // Six gaps of 80 ms, then long enough for the held answer to run out.
        let (first, last) = when(85, 0, 0.3, |i| if i % 200 < 8 && (200..1400).contains(&i) { None } else { Some(true) });
        assert!(first.is_some() && last);
        let (_, last) = when(85, 0, 0.3, |i| if (300..330).contains(&i) { None } else { Some(true) }); assert!(last);
    }
}
