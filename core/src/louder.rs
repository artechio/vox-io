//! How loud the others are in the user's own ears. Microphones differ by 30 dB and more, and not every client evens that out before sending,
//! so each voice is brought to one loudness here. What is then louder than full scale is turned down for a moment instead of being cut.
use crate::audio::FRAME;

/// What a slider means: up to 1 as it says, above that up to 12 dB at 2, which the ear takes for about twice as loud.
pub fn lift(v: f32) -> f32 { let v = v.clamp(0.0, 2.0); if v <= 1.0 { v } else { 10f32.powf((v - 1.0) * 0.6) } }

/// Speech is brought to this loudness, in dB. A Vox I/O that evens out its own voice sends about -20.
const AIM: f32 = -18.0;
const UP: f32 = 20.0;
const DOWN: f32 = -6.0;
/// The noise between the words is never lifted above this.
const NOISE: f32 = -52.0;
fn db(e: f32) -> f32 { 10.0 * (e + 1e-12).log10() }

/// One person. Learns only while they speak, and keeps what it knows between two sentences.
#[derive(Default)]
pub struct Level { floor: f32, top: f32, level: f32, n: f32, /** What their voice needs, and what is done just now. */ gain: f32, now: f32, /** For how many pieces still it counts as music in stereo. */ wide: u32 }
impl Level {
    /// Their speech as it came, and what is done to it, in dB; nothing until enough was heard.
    pub fn told(&self) -> Option<(f32, f32)> { (self.n >= 20.0).then(|| (db(self.level), self.gain)) }
    /// A voice is the same on both sides, the music of a bot is not: in a channel of music quality nothing else tells them apart.
    pub fn sides(&mut self, x: &[f32]) {
        let (mut s, mut d) = (0f32, 0f32); for c in x.chunks_exact(2) { s += (c[0] + c[1]).powi(2); d += (c[0] - c[1]).powi(2); }
        if s + d > 1e-5 { self.wide = if d > s * 1e-3 { 3000 } else { self.wide.saturating_sub(1) }; }
    }
    /// 10 ms of 48 kHz stereo, in place. `voice` is false while something else is in it, a clip: that is loud enough as it is.
    pub fn run(&mut self, x: &mut [f32], voice: bool) {
        let learn = voice && self.wide == 0;
        let p = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32; let (was, had) = (self.now, self.gain);
        if learn && p > 1e-9 {
            self.floor = if self.floor == 0.0 { p } else if p < self.floor { self.floor + (p - self.floor) * 0.3 } else { self.floor * 1.0023 };
            self.top = (self.top * 0.998).max(p);
            if p > self.floor * 10.0 && p > self.top * 0.06 {
                self.n = (self.n + 1.0).min(300.0); self.level += (p - self.level) / self.n;
                if self.n >= 20.0 {
                    let want = (AIM - db(self.level)).clamp(DOWN, UP); let want = if want > 0.0 { want.min((NOISE - db(self.floor)).max(0.0)) } else { want };
                    // Quickly at first, then so slowly that nobody hears it move; small differences are left alone.
                    let step = if self.n < 300.0 { 0.15 } else { 0.03 }; if (want - had).abs() > if self.n < 300.0 { 0.2 } else { 1.5 } { self.gain += (want - had).clamp(-0.2, step); }
                }
            }
        }
        self.now += ((if learn { self.gain } else { 0.0 }) - was).clamp(-3.0, 3.0); if was == 0.0 && self.now == 0.0 { return; }
        let (a, b) = (10f32.powf(was / 20.0), 10f32.powf(self.now / 20.0)); let n = x.len().max(1) as f32;
        for (i, v) in x.iter_mut().enumerate() { *v *= a + (b - a) * i as f32 / n; }
    }
}

/// Too loud a moment is turned down instead of being cut, and quickly let go again, or a raised voice would hardly get louder. Each voice has
/// one of its own, so that nobody turns the others down, and one stands before the speaker. Nothing is touched below that.
pub struct Roof { g: f32 }
impl Default for Roof { fn default() -> Self { Self { g: 1.0 } } }
impl Roof {
    pub const TOP: f32 = 0.9;
    /// Stereo, in place; `most` is the loudest that may come out. In steps of 2.5 ms, each already on its way to what the next one needs.
    pub fn run(&mut self, x: &mut [f32], most: f32) {
        const STEP: usize = 240; let peak = |c: &[f32]| c.iter().fold(0f32, |m, v| m.max(v.abs())); let mut now = peak(&x[..x.len().min(STEP)]);
        for i in (0..x.len()).step_by(STEP) {
            let end = (i + STEP).min(x.len()); let next = peak(&x[end..(end + STEP).min(x.len())]); let was = self.g;
            // Back by about 50 dB a second.
            self.g = (was * 1.015).min(1.0).min(most / now.max(next).max(1e-9)); let c = &mut x[i..end];
            if was < 1.0 || self.g < 1.0 {
                // Down before the first sample that would be too loud, so nothing is cut.
                let at = if now * was > most { c.iter().position(|v| v.abs() * was > most).unwrap_or(0) as f32 } else { c.len() as f32 };
                for (k, v) in c.iter_mut().enumerate() { *v *= was + (self.g - was) * if at > 0.0 { (k as f32 / at).min(1.0) } else { 1.0 }; }
            }
            now = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Words of 300 ms with pauses of 200 ms, over a noise.
    fn say(secs: usize, loud: f32, noise: f32) -> Vec<f32> {
        let mut r = 7u32; let mut x = vec![]; for i in 0..secs * 48000 { r = r.wrapping_mul(1664525).wrapping_add(1013904223); let n = (r >> 8) as f32 / 8388608.0 - 1.0; let on = i % 24000 < 14400; let v = n * 1.732 * if on { 10f32.powf(loud / 20.0) } else { 10f32.powf(noise / 20.0) }; x.extend([v, v]); } x
    }
    fn part(x: &[f32], word: bool) -> f32 { let n = x.len() / 48000; let s = (n - 2) * 48000 + if word { 4800 } else { 33600 }; let p = &x[s..s + 9600]; db(p.iter().map(|v| v * v).sum::<f32>() / 9600.0) }
    fn run(mut x: Vec<f32>, l: &mut Level) -> Vec<f32> { for c in x.chunks_exact_mut(FRAME * 2) { l.run(c, true); } x }
    #[test]
    fn a_slider_gets_louder_to_the_end() { assert_eq!((lift(0.0), lift(0.5), lift(1.0)), (0.0, 0.5, 1.0)); assert!((20.0 * lift(2.0).log10() - 12.0).abs() < 0.01 && lift(9.0) == lift(2.0) && lift(1.05) > 1.05); }
    #[test]
    fn everybody_becomes_equally_loud() {
        for loud in [-36.0, -30.0, -22.0, -14.0] { let y = run(say(8, loud, -75.0), &mut Level::default()); assert!((part(&y, true) - AIM).abs() < 2.0, "{loud}: {}", part(&y, true)); }
        let y = run(say(8, -50.0, -80.0), &mut Level::default()); assert!((part(&y, true) + 30.0).abs() < 1.0, "{}", part(&y, true));
    }
    #[test]
    fn noise_is_not_lifted() {
        let y = run(say(8, -36.0, -56.0), &mut Level::default()); assert!(part(&y, false) < NOISE + 1.0, "{}", part(&y, false));
        let mut l = Level::default(); let x = say(6, -45.0, -45.0); assert_eq!(run(x.clone(), &mut l), x); assert!(l.told().is_none());
    }
    #[test]
    fn a_pause_forgets_nothing() { let mut l = Level::default(); run(say(8, -36.0, -75.0), &mut l); let g = l.gain; run(vec![0.0; 960 * 6000], &mut l); assert_eq!(l.gain, g); let mut x = [0.01f32; 960]; l.run(&mut x, true); assert!((x[0] - 0.01 * 10f32.powf(g / 20.0)).abs() < 1e-4); }
    #[test]
    fn a_clip_and_music_stay_as_they_are() {
        let mut l = Level::default(); run(say(8, -36.0, -75.0), &mut l); let g = l.gain; for _ in 0..10 { l.run(&mut [0.1; 960], false); } let mut x = [0.1f32; 960]; l.run(&mut x, false); assert_eq!(x, [0.1; 960]); for _ in 0..10 { l.run(&mut [0.01; 960], true); } assert!((l.now - g).abs() < 0.5);
        // Music in stereo, from a bot nobody can tell from a person.
        let mut l = Level::default(); let mut x = say(4, -36.0, -75.0); for (i, v) in x.iter_mut().enumerate() { if i % 2 == 1 { *v *= 0.5; } } let was = x.clone(); for c in x.chunks_exact_mut(960) { l.sides(c); l.run(c, true); } assert_eq!(x, was);
    }
    #[test]
    fn too_loud_is_turned_down_and_not_cut() {
        let mut r = Roof::default(); let sine = |a: f32| -> Vec<f32> { (0..FRAME * 2).map(|i| a * ((i / 2) as f32 * 0.1309).sin()).collect() };
        let mut x = sine(0.85); r.run(&mut x, Roof::TOP); assert_eq!(x, sine(0.85));
        for _ in 0..3 { let mut x = sine(4.0); x[0] = 4.0; r.run(&mut x, Roof::TOP); assert!(x.iter().all(|v| v.abs() <= 0.9001)); }
        let mut x = sine(0.1); r.run(&mut x, Roof::TOP); assert!(x[200].abs() < 0.05); for _ in 0..200 { r.run(&mut sine(0.1), Roof::TOP); } let mut x = sine(0.1); r.run(&mut x, Roof::TOP); assert_eq!(x, sine(0.1));
    }
}
