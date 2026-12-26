//! Makes a dull voice clear, for one person and only for the user's own ears. A cheap microphone, or a hand in front of it, takes the high
//! sounds away that words are told apart by. What is left of them is brought back up until the voice has the balance of ordinary speech,
//! learned over a few seconds. What is gone altogether stays gone: highs made up from the middle of the voice were tried and measured worse.
use crate::audio::FRAME;
use std::f32::consts::TAU;

const N: usize = 9;
const AT: [f32; N] = [100.0, 160.0, 250.0, 500.0, 1000.0, 2000.0, 3150.0, 5000.0, 8000.0];
/// Average speech of men and women in these places (Byrne et al. 1994), in dB, a little brighter from 2 kHz up.
const SPEECH: [f32; N] = [54.4, 56.8, 60.3, 62.1, 53.7, 50.2, 49.3, 46.5, 44.2];
/// How loud these places are to the ear.
const EAR: [f32; N] = [-19.1, -13.4, -8.6, -3.2, 0.0, 1.2, 1.2, 0.5, -1.1];
/// Voices differ; only what lies further off than this, too weak or too strong, is touched.
const FREE: f32 = 2.0;
const LOW: f32 = 4.0;
const UP: f32 = 24.0;
const DOWN: f32 = 12.0;
const WIDE: f32 = 1.3;
/// So many pieces of speech until something is changed, and over how many it is judged.
const FIRST: f32 = 40.0;
const LONG: f32 = 500.0;

#[derive(Clone, Copy, Default)]
pub(crate) struct Two { b: [f32; 3], a: [f32; 2], pub(crate) z: [f32; 2] }
impl Two {
    fn of(b: [f32; 3], a: [f32; 3]) -> Self { Self { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]], z: [0.0; 2] } }
    pub(crate) fn band(f: f32, q: f32) -> Self { let (s, c) = (TAU * f / 48000.0).sin_cos(); let al = s / (2.0 * q); Self::of([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al]) }
    fn bell(f: f32, q: f32, db: f32) -> Self {
        let (s, c) = (TAU * f / 48000.0).sin_cos(); let (al, g) = (s / (2.0 * q), 10f32.powf(db / 40.0));
        Self::of([1.0 + al * g, -2.0 * c, 1.0 - al * g], [1.0 + al / g, -2.0 * c, 1.0 - al / g])
    }
    pub(crate) fn go(&mut self, x: f32) -> f32 { let y = self.b[0] * x + self.z[0]; self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y]; y }
    /// In silence the memory would shrink into numbers the processor is very slow with.
    pub(crate) fn rest(&mut self) { for z in &mut self.z { if z.abs() < 1e-18 { *z = 0.0; } } }
    /// What it does at a frequency, in dB.
    fn at(&self, f: f32) -> f32 {
        let w = TAU * f / 48000.0; let part = |k: [f32; 3]| { let (re, im) = (k[0] + k[1] * w.cos() + k[2] * (2.0 * w).cos(), k[1] * w.sin() + k[2] * (2.0 * w).sin()); re * re + im * im };
        10.0 * (part(self.b) / part([1.0, self.a[0], self.a[1]])).log10()
    }
}
pub(crate) fn db(e: f32) -> f32 { 10.0 * (e + 1e-12).log10() }

pub struct Clear {
    /// Three filters in a row each, or a loud bottom would be taken for a top.
    ears: [[Two; 3]; N],
    /// Speech and the quiet between the words, in each place; how many pieces of speech were heard; how loud it gets.
    heard: [f32; N],
    quiet: [f32; N],
    count: f32,
    top: f32,
    /// How loud speech usually is, and the balance to reach with how much help at most.
    pub(crate) usual: f32,
    aim: [f32; N],
    most: f32,
    /// How fast the loudest speech is forgotten.
    fall: f32,
    /// What is changed in each place, and the filters for it.
    gain: [f32; N],
    bells: [Two; N],
    level: (f32, f32),
    n: u32,
}
impl Default for Clear {
    fn default() -> Self {
        Self { ears: AT.map(|f| [Two::band(f, 1.8); 3]), heard: [0.0; N], quiet: [1e-3; N], count: 0.0, top: 0.0, usual: 0.0, aim: SPEECH, most: UP, fall: 0.998, gain: [0.0; N], bells: AT.map(|f| Two::bell(f, WIDE, 0.0)), level: (1.0, 1.0), n: 0 }
    }
}
impl Clear {
    /// For the user's own voice: a little warmer and brighter than average speech, and less is done.
    pub(crate) fn studio() -> Self { let mut a = SPEECH; for (a, b) in a.iter_mut().zip([0.0, 2.0, 1.0, 0.0, 0.0, 0.5, 1.5, 2.0, 3.0]) { *a += b; } Self { aim: a, most: 12.0, fall: 0.99995, ..Self::default() } }
    /// 10 ms of 48 kHz stereo, in place; a voice is the same on both sides.
    pub fn run(&mut self, x: &mut [f32]) {
        if x.len() != FRAME * 2 { return; }
        let mut m = [0f32; FRAME]; for (m, c) in m.iter_mut().zip(x.chunks_exact(2)) { *m = (c[0] + c[1]) * 0.5; }
        self.mono(&mut m, true); for (m, c) in m.iter().zip(x.chunks_exact_mut(2)) { c[0] = *m; c[1] = *m; }
    }
    /// The same for one channel. Learns only from what may be speech.
    pub(crate) fn mono(&mut self, x: &mut [f32; FRAME], speech: bool) {
        // What a decoder makes of silence is not quite nothing.
        if x.iter().all(|v| v.abs() < 1e-9) { for b in self.ears.iter_mut().flatten().chain(&mut self.bells) { b.z = [0.0; 2]; } return; }
        let (mut e, mut all) = ([0f32; N], 0.0);
        for &v in x.iter() {
            all += v * v;
            for (f, e) in self.ears.iter_mut().zip(&mut e) { let y = f.iter_mut().fold(v, |v, f| f.go(v)); *e += y * y; }
        }
        let f = FRAME as f32; all /= f; e = e.map(|v| v / f); // A knock must not count as the loudest speech, and a laugh not for long.
        if speech { self.top = all.min(self.top * 1.26 + 1e-6).max(self.top * self.fall); }
        let talk = speech && all > 1e-5 && all > self.top * 0.01;
        if talk {
            self.count = (self.count + 1.0).min(LONG); let k = 1.0 / self.count;
            self.usual = if self.usual > 0.0 { self.usual * (all / self.usual).powf(k.max(0.004)) } else { all };
            // One loud word weighs no more than any other.
            let w = (self.usual * 4.0 / all).min(1.0); for (h, e) in self.heard.iter_mut().zip(&e) { *h += (e * w - *h) * k; }
        }
        // The least that was there lately, also between two syllables: a hum may be louder than the pauses of others.
        if all > 0.0 { for (q, e) in self.quiet.iter_mut().zip(&e) { *q = if e < q { *q + (e - *q) * 0.2 } else { e.min(*q * 1.002) }; } }
        self.n = (self.n + 1) % 10; if self.n == 0 && self.count >= FIRST { self.learn(); }
        let lv = self.level; self.level.0 = lv.1;
        for (i, x) in x.iter_mut().enumerate() {
            let t = i as f32 / f; let mut v = *x; for b in &mut self.bells { v = b.go(v); }
            v *= lv.0 + (lv.1 - lv.0) * t; *x = v;
        }
        for b in self.ears.iter_mut().flatten().chain(&mut self.bells) { b.rest(); }
    }
    fn learn(&mut self) {
        let h = self.heard.map(db);
        // The middle of the voice stays where it is.
        let mid = |v: &[f32; N]| (v[3] + v[4]) / 2.0; let off = mid(&h) - mid(&self.aim);
        let mut want = [0f32; N];
        for i in 0..N {
            let d = self.aim[i] + off - h[i]; let d = if d > 0.0 { (d - FREE).max(0.0) } else { (d + LOW).min(0.0) };
            // Where the voice hardly stands out of the noise, only noise would come up.
            want[i] = d.clamp(-DOWN, (h[i] - db(self.quiet[i]).max(-96.0) - 6.0).clamp(0.0, self.most));
        }
        // Neighbours help each other, so each one gives only what is still missing.
        let mut g = want; for _ in 0..6 { let all = self.shape(&g); for i in 0..N { g[i] = (g[i] + 0.6 * (want[i] - all[i])).clamp(-DOWN, UP); } }
        for (a, b) in self.gain.iter_mut().zip(&g) { *a += (b - *a).clamp(-1.0, 1.0) * 0.5; }
        for (i, b) in self.bells.iter_mut().enumerate() { let z = b.z; *b = Two { z, ..Two::bell(AT[i], WIDE, self.gain[i]) }; }
        let got = self.shape(&self.gain);
        // As loud to the ear as before.
        let loud = |f: &dyn Fn(usize) -> f32| (0..N).map(|i| 10f32.powf((h[i] + EAR[i] + f(i)) / 10.0)).sum::<f32>();
        let l = (loud(&|_| 0.0) / loud(&|i| got[i])).sqrt().clamp(0.4, 1.4); self.level.1 += (l - self.level.1) * 0.2;
    }
    fn shape(&self, g: &[f32; N]) -> [f32; N] { let b: [Two; N] = std::array::from_fn(|i| Two::bell(AT[i], WIDE, g[i])); AT.map(|f| b.iter().map(|b| b.at(f)).sum()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Noise in the balance of speech, in words of 0.4 s with a pause after each, through the filters of a microphone.
    fn talk(mic: &mut [Two], secs: usize) -> Vec<f32> {
        let mut r = 9u32; let mut e = AT.map(|f| [Two::band(f, 1.8); 3]);
        (0..secs * 48000).flat_map(|i| {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223); let n = (r >> 8) as f32 / 8388608.0 - 1.0; let on = if i / 4800 % 6 < 4 { 1.0 } else { 0.0 };
            let v: f32 = e.iter_mut().enumerate().map(|(k, b)| b.iter_mut().fold(n * on, |v, b| b.go(v)) * 10f32.powf((SPEECH[k] - 74.0) / 20.0) * (4000.0 / AT[k]).sqrt()).sum(); let v = mic.iter_mut().fold(v, |v, m| m.go(v)); [v, v]
        }).collect()
    }
    fn part(x: &[f32], at: f32) -> f32 { let mut b = [Two::band(at, 1.8); 3]; db(x.chunks_exact(2).map(|c| { let y = b.iter_mut().fold(c[0], |v, b| b.go(v)); y * y }).sum::<f32>() / x.len() as f32) }
    fn run(x: &[f32]) -> Vec<f32> { let mut y = x.to_vec(); let mut c = Clear::default(); for p in y.chunks_exact_mut(FRAME * 2) { c.run(p); } y }
    #[test]
    fn a_dull_voice_gets_its_highs_back_and_a_good_one_stays() {
        let late = |x: &[f32]| x[x.len() / 2..].to_vec(); let tilt = |x: &[f32]| part(x, 4000.0) - part(x, 500.0);
        let good = talk(&mut [], 12); let dull = talk(&mut [Two::pass(1500.0)], 12); let (g, d) = (late(&run(&good)), late(&run(&dull)));
        assert!((tilt(&g) - tilt(&late(&good))).abs() < 2.5, "good {} {}", tilt(&g), tilt(&late(&good)));
        assert!(tilt(&d) > tilt(&late(&dull)) + 8.0 && tilt(&d) < tilt(&late(&good)) + 2.0, "dull {} {}", tilt(&d), tilt(&late(&dull)));
        assert!(d.iter().all(|v| v.is_finite() && v.abs() < 2.0));
    }
    #[test]
    fn a_hum_does_not_open_the_way_for_hiss_and_a_laugh_is_soon_forgotten() {
        let dull = || talk(&mut [Two::pass(1500.0)], 24); let mut r = 5u32;
        let mut x = dull(); for (i, c) in x.chunks_exact_mut(2).enumerate() { r = r.wrapping_mul(1664525).wrapping_add(1013904223); let n = ((r >> 8) as f32 / 8388608.0 - 1.0) * 0.002 + (i as f32 * TAU * 120.0 / 48000.0).sin() * 0.06; c[0] += n; c[1] += n; }
        let pause = |x: &[f32]| { let p: Vec<f32> = x.chunks_exact(4800 * 12).skip(20).flat_map(|w| w[4800 * 9..4800 * 11].to_vec()).collect(); part(&p, 6000.0) };
        let (a, b) = (pause(&x), pause(&run(&x))); assert!(b < a + 5.0, "{a} {b}");
        let x = dull(); let mut y = x.clone(); for v in &mut y[960000..1056000] { *v = (*v * 8.0).clamp(-1.0, 1.0); }
        let end = |x: &[f32]| run(x)[1536000..].to_vec(); let (a, b) = (end(&x), end(&y)); for f in [500.0, 3150.0, 5000.0] { let d = part(&b, f) - part(&a, f); assert!(d.abs() < 3.0, "{f} {d}"); }
    }
    #[test]
    fn silence_stays_silent_and_hiss_is_not_pulled_up() {
        assert!(run(&vec![0.0; 96000]).iter().all(|v| v.abs() < 1e-6));
        // The same steady hiss with and without words: what is only noise up there is left alone.
        let mut r = 5u32; let mut x = talk(&mut [Two::pass(900.0), Two::pass(900.0)], 12); for c in x.chunks_exact_mut(2) { r = r.wrapping_mul(1664525).wrapping_add(1013904223); let n = ((r >> 8) as f32 / 8388608.0 - 1.0) * 0.004; c[0] += n; c[1] += n; }
        let (a, b) = (part(&x[576000..], 8000.0), part(&run(&x)[576000..], 8000.0)); assert!(b < a + 6.0, "{a} {b}");
    }
    impl Two { fn pass(f: f32) -> Self { let (s, c) = (TAU * f / 48000.0).sin_cos(); let al = s / 1.414; Self::of([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]) } }
}
