//! Who is speaking? A small LSTM speaker encoder (Resemblyzer / GE2E weights, Apache-2.0), run as a stream.
use crate::dsp::{rms_db, Resampler};
use std::sync::{Arc, OnceLock};

pub const DIM: usize = 256;
const H: usize = 256;
const MEL: usize = 40;
const WIN: usize = 400;
const HOP: usize = 160;
pub type Embed = [f32; DIM];

struct Layer { n: usize, wi: Vec<f32>, wh: Vec<f32>, b: Vec<f32> }
struct Net { l: Vec<Layer>, lw: Vec<f32>, lb: Vec<f32> }

fn f16(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 { -v } else { v }
}
fn net() -> Arc<Net> {
    static N: OnceLock<Arc<Net>> = OnceLock::new();
    N.get_or_init(|| {
        let raw = include_bytes!("../model/speaker.f16");
        let mut it = raw.chunks_exact(2).map(|b| f16(u16::from_le_bytes([b[0], b[1]])));
        let mut take = |n: usize| -> Vec<f32> { it.by_ref().take(n).collect() };
        let l = (0..3).map(|i| { let n = if i == 0 { MEL } else { H }; Layer { n, wi: take(4 * H * n), wh: take(4 * H * H), b: take(4 * H) } }).collect();
        Arc::new(Net { l, lw: take(DIM * H), lb: take(DIM) })
    }).clone()
}
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) { for i in 0..8 { s[i] += x[i] * y[i]; } }
    s.iter().sum()
}
fn sig(x: f32) -> f32 { 1.0 / (1.0 + (-x).exp()) }

/// Running LSTM; `embed` may be read at any moment.
#[derive(Clone)]
struct Run { h: [[f32; H]; 3], c: [[f32; H]; 3], n: usize }
impl Run {
    fn new() -> Self { Self { h: [[0.0; H]; 3], c: [[0.0; H]; 3], n: 0 } }
    fn step(&mut self, net: &Net, mel: &[f32; MEL]) {
        let mut x: Vec<f32> = mel.to_vec();
        for (i, l) in net.l.iter().enumerate() {
            let mut g = [0f32; 4 * H];
            for (r, v) in g.iter_mut().enumerate() { *v = l.b[r] + dot(&l.wi[r * l.n..(r + 1) * l.n], &x) + dot(&l.wh[r * H..(r + 1) * H], &self.h[i]); }
            for k in 0..H {
                self.c[i][k] = sig(g[H + k]) * self.c[i][k] + sig(g[k]) * g[2 * H + k].tanh();
                self.h[i][k] = sig(g[3 * H + k]) * self.c[i][k].tanh();
            }
            x = self.h[i].to_vec();
        }
        self.n += 1;
    }
    fn embed(&self, net: &Net) -> Embed {
        let mut e = [0f32; DIM];
        for (r, v) in e.iter_mut().enumerate() { *v = (net.lb[r] + dot(&net.lw[r * H..(r + 1) * H], &self.h[2])).max(0.0); }
        norm(&mut e); e
    }
}
pub fn norm(e: &mut [f32]) { let n = e.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9); for v in e { *v /= n; } }
pub fn cos(a: &[f32], b: &[f32]) -> f32 { dot(a, b) }

/// librosa-compatible mel power spectrum of 25 ms at 16 kHz.
pub struct Mel { win: Vec<f32>, cs: Vec<(f32, f32)>, bank: Vec<(usize, Vec<f32>)> }
impl Mel {
    pub fn new() -> Self {
        let tau = std::f32::consts::TAU;
        let win = (0..WIN).map(|i| 0.5 - 0.5 * (tau * i as f32 / WIN as f32).cos()).collect();
        let cs = (0..WIN).map(|i| { let a = tau * i as f32 / WIN as f32; (a.cos(), a.sin()) }).collect();
        let to_hz = |m: f32| if m < 15.0 { m * 200.0 / 3.0 } else { 1000.0 * ((m - 15.0) * (6.4f32.ln() / 27.0)).exp() };
        let top = 15.0 + 8f32.ln() / (6.4f32.ln() / 27.0);
        let f: Vec<f32> = (0..MEL + 2).map(|i| to_hz(top * i as f32 / (MEL + 1) as f32)).collect();
        let bank = (0..MEL).map(|m| {
            let w: Vec<f32> = (0..=WIN / 2).map(|k| { let hz = k as f32 * 40.0; ((hz - f[m]) / (f[m + 1] - f[m])).min((f[m + 2] - hz) / (f[m + 2] - f[m + 1])).max(0.0) * 2.0 / (f[m + 2] - f[m]) }).collect();
            let a = w.iter().position(|v| *v > 0.0).unwrap_or(0); let b = w.iter().rposition(|v| *v > 0.0).map_or(a, |b| b + 1);
            (a, w[a..b].to_vec())
        }).collect();
        Self { win, cs, bank }
    }
    pub fn run(&self, x: &[f32]) -> [f32; MEL] {
        // Real input: fold symmetric samples once, then one plain DFT per bin. 100 frames/s, so no FFT needed.
        let y: Vec<f32> = x.iter().zip(&self.win).map(|(a, b)| a * b).collect();
        let mut p = [0f32; WIN / 2 + 1];
        for (k, v) in p.iter_mut().enumerate() {
            let (mut re, mut im, mut i) = (y[0] + if k % 2 == 0 { y[WIN / 2] } else { -y[WIN / 2] }, 0f32, 0usize);
            for n in 1..WIN / 2 { i += k; if i >= WIN { i -= WIN; } let (c, s) = self.cs[i]; re += (y[n] + y[WIN - n]) * c; im += (y[n] - y[WIN - n]) * s; }
            *v = re * re + im * im;
        }
        let mut o = [0f32; MEL];
        for (o, (a, w)) in o.iter_mut().zip(&self.bank) { *o = w.iter().zip(&p[*a..]).map(|(x, y)| x * y).sum(); }
        o
    }
}

/// Feed cleaned 48 kHz audio; ask at any time who it sounds like.
pub struct Listener { rs: Resampler, buf: Vec<f32>, mel: Mel, net: Arc<Net>, a: Run, b: Run, pow: f32, pub frames: usize }
/// Trained on 1.6 s windows, so two overlapping runs take turns.
const SPAN: usize = 160;
impl Listener {
    pub fn new() -> Self { Self { rs: Resampler::new(48000, 16000, 1), buf: vec![], mel: Mel::new(), net: net(), a: Run::new(), b: Run::new(), pow: 0.0, frames: 0 } }
    pub fn reset(&mut self) { self.buf.clear(); self.a = Run::new(); self.b = Run::new(); self.pow = 0.0; self.frames = 0; }
    pub fn push(&mut self, x: &[f32]) {
        self.rs.push(x, &mut self.buf);
        while self.buf.len() >= WIN {
            let e = self.buf[..WIN].iter().map(|v| v * v).sum::<f32>() / WIN as f32;
            self.pow = if self.frames == 0 { e } else { self.pow + (e - self.pow) / (self.frames.min(150) as f32 + 1.0) };
            let g = (1e-3 / self.pow.max(1e-9)).max(1.0); // power gain up to -30 dBFS, never down
            let mut m = self.mel.run(&self.buf[..WIN]);
            for v in m.iter_mut() { *v *= g; }
            self.a.step(&self.net, &m);
            if self.a.n > SPAN / 2 || self.b.n > 0 { self.b.step(&self.net, &m); }
            if self.a.n >= SPAN { self.a = std::mem::replace(&mut self.b, Run::new()); }
            self.frames += 1;
            self.buf.drain(..HOP);
        }
    }
    pub fn embed(&self) -> Embed { self.a.embed(&self.net) }
    /// Only the last half second or so, to notice when somebody else takes over without a pause.
    pub fn fresh(&self) -> Option<Embed> { (self.b.n >= 45).then(|| self.b.embed(&self.net)) }
}

pub fn quiet(x: &[f32]) -> bool { rms_db(x) < -60.0 }
