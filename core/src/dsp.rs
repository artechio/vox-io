//! Small streaming windowed-sinc resampler and level helpers.
const TAPS: usize = 32;
const PHASES: usize = 256;

pub struct Resampler {
    ch: usize,
    step: f64,
    pos: f64,
    hist: Vec<f32>,
    table: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32, ch: usize) -> Self {
        let step = from as f64 / to as f64;
        let mut table = Vec::new();
        if from != to {
            let cut = (1.0 / step).min(1.0) * 0.94;
            for p in 0..PHASES {
                let frac = p as f64 / PHASES as f64;
                let mut row = [0f64; TAPS];
                for (t, v) in row.iter_mut().enumerate() {
                    let x = t as f64 - (TAPS / 2 - 1) as f64 - frac;
                    let s = if x.abs() < 1e-9 { cut } else { (std::f64::consts::PI * x * cut).sin() / (std::f64::consts::PI * x) };
                    let w = 0.5 + 0.5 * (std::f64::consts::PI * x / (TAPS as f64 / 2.0)).cos();
                    *v = if x.abs() <= TAPS as f64 / 2.0 { s * w } else { 0.0 };
                }
                let sum: f64 = row.iter().sum();
                table.extend(row.iter().map(|v| (v / sum) as f32));
            }
        }
        Self { ch, step, pos: 0.0, hist: vec![0.0; (TAPS / 2 - 1) * ch], table }
    }

    /// Interleaved in, interleaved appended to `out`.
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.table.is_empty() {
            out.extend_from_slice(input);
            return;
        }
        self.hist.extend_from_slice(input);
        let frames = self.hist.len() / self.ch;
        while self.pos as usize + TAPS <= frames {
            let i = self.pos as usize;
            let p = ((self.pos - i as f64) * PHASES as f64) as usize;
            let k = &self.table[p * TAPS..(p + 1) * TAPS];
            for c in 0..self.ch {
                let mut acc = 0.0;
                for (t, kv) in k.iter().enumerate() {
                    acc += self.hist[(i + t) * self.ch + c] * kv;
                }
                out.push(acc);
            }
            self.pos += self.step;
        }
        let used = (self.pos as usize).min(frames);
        self.hist.drain(..used * self.ch);
        self.pos -= used as f64;
    }
}

pub fn rms_db(x: &[f32]) -> f32 {
    if x.is_empty() { return -100.0; }
    let e = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
    (10.0 * (e + 1e-10).log10()).max(-100.0)
}

/// Transparent below 0.8, then bends smoothly so mixes never clip hard.
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resample_keeps_tone_and_length() {
        let n = 44100;
        let x: Vec<f32> = (0..n).map(|i| (i as f32 * 1000.0 * std::f32::consts::TAU / 44100.0).sin() * 0.5).collect();
        let mut r = Resampler::new(44100, 48000, 1);
        let mut y = Vec::new();
        for c in x.chunks(441) { r.push(c, &mut y); }
        assert!((y.len() as i64 - 48000).abs() < 40, "{}", y.len());
        let mut err = 0f32;
        for (i, v) in y.iter().enumerate().skip(100) {
            err = err.max((v - (i as f32 * 1000.0 * std::f32::consts::TAU / 48000.0).sin() * 0.5).abs());
        }
        assert!(err < 0.01, "err {err}");
    }
}
