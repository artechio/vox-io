//! Is there an echo at all? With a headset there is none, and the canceller then eats the user's own voice
//! whenever somebody else talks. So its output is used only while an echo can be heard in the microphone.
use crate::dsp::{rms_db, Resampler};
use std::collections::VecDeque;

const N: usize = 4096; // half a second at 8 kHz
const HOP: usize = 512;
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

pub struct EchoWatch { fr: Resampler, nr: Resampler, fq: Vec<f32>, nq: Vec<f32>, far: VecDeque<f32>, near: VecDeque<f32>, win: Vec<f32>, tw: Vec<C>, s: Vec<C>, /** For its strength: what both sides share, and the power of the far one. Moments of a loud microphone count less. */ both: Vec<C>, pow: Vec<f32>, seen: u32, hold: u32 }
impl EchoWatch {
    pub fn new() -> Self {
        let tau = std::f32::consts::TAU;
        Self { fr: Resampler::new(48000, 8000, 1), nr: Resampler::new(48000, 8000, 1), fq: vec![], nq: vec![], far: vec![0.0; N].into(), near: vec![0.0; N].into(),
            win: (0..N).map(|i| 0.5 - 0.5 * (tau * i as f32 / N as f32).cos()).collect(), tw: (0..N / 2).map(|k| { let a = tau * k as f32 / N as f32; (a.cos(), -a.sin()) }).collect(), s: vec![(0.0, 0.0); N], both: vec![(0.0, 0.0); N], pow: vec![0.0; N], seen: 0, hold: 0 }
    }
    pub fn far(&mut self, x: &[f32]) { self.fr.push(x, &mut self.fq); }
    /// True while an echo is there. Once found it counts for another minute of others talking.
    pub fn near(&mut self, x: &[f32]) -> bool {
        self.nr.push(x, &mut self.nq);
        // The two sides arrive in bursts of their own. Up to 200 ms they wait for each other; a speaker that is not there counts as silent.
        if self.fq.len() > HOP + 1600 { let d = self.fq.len() - HOP; self.fq.drain(..d); }
        if self.nq.len() > HOP + 1600 && self.fq.len() < HOP { self.fq.resize(HOP, 0.0); }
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
        // Both real signals in one transform, then only the phase of what they have in common.
        let mut z: Vec<C> = f.iter().zip(&self.near).zip(&self.win).map(|((f, m), w)| (f * w, m * w)).collect();
        fft(&mut z, &self.tw);
        let near = self.near.iter().map(|v| v * v).sum::<f32>() / N as f32;
        let (a, b) = ((-(HOP as f32) / 8000.0 / 3.0).exp(), (-(HOP as f32) / 8000.0 / 10.0).exp());
        let w = (1.0 - b) / (near + 1e-8);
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
