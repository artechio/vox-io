//! The voice changer: what the others hear, 10 ms at a time, after the gate and before the soundboard.
use crate::audio::FRAME;
use std::f32::consts::TAU;

pub const KINDS: [&str; 6] = ["robot", "radio", "cave", "water", "deep", "high"];
const N: usize = 16384; // 340 ms of memory
/// After the last word, 10 ms pieces.
const TAIL: u32 = 60;

/// Second-order low or high pass.
#[derive(Clone, Copy, Default)]
struct Pass { b: [f32; 3], a: [f32; 2], z: [f32; 2] }
impl Pass {
    fn new(f: f32, high: bool) -> Self {
        let w = TAU * f / 48000.0; let (s, c) = w.sin_cos(); let al = s / 1.414; let a0 = 1.0 + al;
        let (m, e) = if high { (-(1.0 + c), (1.0 + c) * 0.5) } else { (1.0 - c, (1.0 - c) * 0.5) };
        Self { b: [e / a0, m / a0, e / a0], a: [-2.0 * c / a0, (1.0 - al) / a0], z: [0.0; 2] }
    }
    fn go(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y]; y
    }
}

pub struct Morph { kind: String, mem: Vec<f32>, at: usize, t: f64, p: f32, g: f32, pass: [Pass; 3], heat: [f32; 2], left: u32 }
impl Default for Morph { fn default() -> Self { Self::new("") } }
impl Morph {
    fn new(kind: &str) -> Self {
        let pass = match kind {
            "radio" => [Pass::new(420.0, true), Pass::new(2700.0, false), Pass::new(3200.0, false)],
            "water" => [Pass::new(620.0, false), Pass::new(900.0, false), Pass::new(90.0, true)],
            "cave" => [Pass::new(180.0, true), Pass::new(3800.0, false), Pass::default()],
            _ => [Pass::new(110.0, true), Pass::new(6000.0, false), Pass::default()],
        };
        Self { kind: kind.into(), mem: vec![0.0; N], at: 0, t: 0.0, p: 0.0, g: 1.0, pass, heat: [0.0; 2], left: 0 }
    }
    /// Nothing of what was said may still come out, for example after the microphone was closed.
    pub fn hush(&mut self) { if self.left > 0 { *self = Self::new(&std::mem::take(&mut self.kind)); } }
    fn back(&self, d: f32) -> f32 {
        let i = d as usize; let f = d - i as f32; let g = |n: usize| self.mem[(self.at + N - n) % N];
        g(i) * (1.0 - f) + g(i + 1) * f
    }
    /// Two readers run through the last 40 ms faster or slower than it was said, each silent while it jumps.
    fn shift(&mut self, ratio: f32) -> f32 {
        const W: f32 = 1920.0;
        self.p = (self.p + (1.0 - ratio) / W).rem_euclid(1.0);
        let mut y = 0.0;
        for k in [0.0, 0.5] { let q = (self.p + k).fract(); y += self.back(q * W + 1.0) * (q * TAU * 0.5).sin().powi(2); }
        y
    }
    /// `open`: this is speech. Returns whether there is something to send: the speech, or what still rings after it.
    pub fn run(&mut self, kind: &str, x: &mut [f32; FRAME], open: bool) -> bool {
        if kind != self.kind { *self = Self::new(if KINDS.contains(&kind) { kind } else { "" }); if self.kind.is_empty() { self.kind = kind.into(); } }
        if !KINDS.contains(&kind) { return open; }
        if open { self.left = TAIL; } else if self.left == 0 { return false; }
        let from = self.left; if !open { self.left -= 1; }
        let k = KINDS.iter().position(|k| *k == kind).unwrap_or(0);
        let mut e = [0f32; 2];
        for (i, s) in x.iter_mut().enumerate() {
            let v = *s; e[0] += v * v;
            self.at = (self.at + 1) % N; self.t = (self.t + 1.0 / 48000.0).rem_euclid(10.0); let t = self.t as f32; // every wave below fits into 10 s
            let y = match k {
                0 => { // a comb gives one note to everything, the ring its rattle
                    let c = v + self.back(436.0) * 0.72; self.mem[self.at] = c;
                    let r = (t * 55.0 * TAU).sin(); let y = c * 0.45 + v * r * 0.9;
                    let y = self.pass[0].go(y); self.pass[1].go(y)
                }
                1 => {
                    let y = self.pass[0].go(v); let y = self.pass[1].go(y); let y = (y * 7.0).tanh() * 0.3; self.pass[2].go(y)
                }
                2 => {
                    let echo = self.back(3697.0) * 0.36 + self.back(5923.0) * 0.27 + self.back(9811.0) * 0.21;
                    let w = self.pass[0].go(v * 0.7 + echo); self.mem[self.at] = self.pass[1].go(w); v * 0.75 + echo
                }
                3 => {
                    self.mem[self.at] = v; let d = 260.0 + 150.0 * (t * 5.3 * TAU).sin() + 60.0 * (t * 8.7 * TAU).sin();
                    let y = self.back(d); let y = self.pass[0].go(y); let y = self.pass[1].go(y); self.pass[2].go(y) * (1.0 + 0.35 * (t * 3.1 * TAU).sin())
                }
                4 | 5 => { self.mem[self.at] = v; self.shift(if k == 4 { 0.76 } else { 1.5 }) }
                _ => v,
            };
            let left = from as f32 - if open { 0.0 } else { i as f32 / FRAME as f32 };
            *s = y * (left / TAIL as f32); e[1] += y * y;
        }
        // As loud as the voice was, whatever the effect did to it.
        if open { for (h, e) in self.heat.iter_mut().zip(e) { *h += (e / FRAME as f32 - *h) * 0.03; } }
        let g = if self.heat[1] > 1e-7 { (self.heat[0] / self.heat[1]).sqrt().clamp(0.4, 3.0) } else { 1.0 };
        let was = std::mem::replace(&mut self.g, g);
        for (i, s) in x.iter_mut().enumerate() { *s *= was + (g - was) * (i + 1) as f32 / FRAME as f32; }
        // Or the cave would answer with old words the next time.
        if self.left == 0 { self.mem.fill(0.0); for p in &mut self.pass { p.z = [0.0; 2]; } }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn say(m: &mut Morph, kind: &str, n: usize, hz: f32) -> Vec<f32> {
        (0..n).flat_map(|k| { let mut f = [0f32; FRAME]; for (i, s) in f.iter_mut().enumerate() { let t = (k * FRAME + i) as f32 / 48000.0; *s = (1..6).map(|h| (t * hz * h as f32 * TAU).sin() / h as f32).sum::<f32>() * 0.12; } assert!(m.run(kind, &mut f, true)); f }).collect()
    }
    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }
    #[test]
    fn every_effect_is_about_as_loud_as_the_voice() {
        let plain = rms(&say(&mut Morph::default(), "", 200, 140.0));
        for k in KINDS { let y = say(&mut Morph::default(), k, 200, 140.0); let r = rms(&y[48000..]) / plain; assert!((0.6..1.6).contains(&r), "{k} {r}"); assert!(y.iter().all(|v| v.abs() < 1.5), "{k}"); }
    }
    #[test]
    fn off_changes_nothing() {
        let mut m = Morph::default(); let mut f = [0.3f32; FRAME]; assert!(m.run("", &mut f, true)); assert_eq!(f, [0.3; FRAME]);
        assert!(!m.run("", &mut f, false)); assert!(m.run("no such", &mut f, true)); assert_eq!(f, [0.3; FRAME]);
    }
    #[test]
    fn the_pitch_moves() {
        // Count how often a pure tone crosses zero.
        for (k, want) in [("deep", 0.76), ("high", 1.5)] {
            let mut m = Morph::default();
            let y: Vec<f32> = (0..200).flat_map(|n| { let mut f = [0f32; FRAME]; for (i, s) in f.iter_mut().enumerate() { *s = ((n * FRAME + i) as f32 / 48000.0 * 400.0 * TAU).sin() * 0.2; } m.run(k, &mut f, true); f }).collect();
            let z = y[48000..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32; assert!((z / 400.0 - want).abs() < 0.08, "{k} {z}");
        }
    }
    #[test]
    fn it_rings_out_and_can_be_hushed() {
        let mut m = Morph::default(); say(&mut m, "cave", 60, 140.0);
        let mut f = [0f32; FRAME]; assert!(m.run("cave", &mut f, false)); assert!(rms(&f) > 0.005);
        let mut n = 1; loop { let mut f = [0f32; FRAME]; if !m.run("cave", &mut f, false) { break; } n += 1; } assert_eq!(n, TAIL);
        m.hush(); let mut f = [0f32; FRAME]; m.run("cave", &mut f, true); assert_eq!(rms(&f), 0.0);
        say(&mut m, "cave", 60, 140.0); m.hush(); let mut f = [0f32; FRAME]; assert!(!m.run("cave", &mut f, false));
        // and nothing old is in it when the voice comes back
        let mut f = [0f32; FRAME]; m.run("cave", &mut f, true); assert_eq!(rms(&f), 0.0);
    }
}
