//! The user's own voice the way a studio would send it: the balance of a good microphone, quiet words closer to the loud ones, no sharp S.
//! Everything goes by how this voice usually sounds, so neither the microphone nor its level has to be set.
use crate::{audio::FRAME, clear::{db, Clear, Two}};

pub struct Studio { tone: Clear, /** How loud it is just now. */ now: f32, g: f32, /** The sharp part, and how loud that is. */ ess: Two, hiss: f32 }
impl Default for Studio { fn default() -> Self { Self { tone: Clear::studio(), now: 0.0, g: 1.0, ess: Two::band(7000.0, 0.9), hiss: 0.0 } } }

/// In dB, for a voice this much above or below its usual level: loud words down, quiet ones up, and whatever is far below stays there.
fn even(d: f32) -> f32 {
    if d > 0.0 { -0.6 * d } else if d > -10.0 { -0.45 * d } else { (4.5 + (d + 10.0) * 0.3).max(0.0) }
}
impl Studio {
    /// 10 ms, in place, without delay. Only what the user says counts, not the room or others in it while they listen.
    pub fn run(&mut self, x: &mut [f32; FRAME], speech: bool) {
        if x.iter().all(|v| v.abs() < 1e-9) { (self.ess.z, self.now, self.hiss) = ([0.0; 2], 0.0, 0.0); }
        self.tone.mono(x, speech); let usual = self.tone.usual; if usual <= 0.0 { return; }
        // The S is about as strong as this in a voice that is easy to listen to.
        let most = usual * 0.05;
        for (i, v) in x.iter_mut().enumerate() {
            let s = self.ess.go(*v); self.hiss += (s * s - self.hiss) * if s * s > self.hiss { 0.02 } else { 0.0006 };
            if self.hiss > most { *v -= s * (1.0 - (most / self.hiss).sqrt()); }
            let p = *v * *v; self.now += (p - self.now) * if p > self.now { 0.004 } else { 0.0004 };
            if i % 16 == 0 { let to = 10f32.powf(even(db(self.now) - db(usual)) / 20.0); self.g += (to - self.g) * if to < self.g { 0.08 } else { 0.01 }; }
            // What the balance and the evenness take away in loudness comes back.
            *v *= self.g * 1.5;
        }
        self.ess.rest(); if self.hiss < 1e-18 { self.hiss = 0.0; } if self.now < 1e-18 { self.now = 0.0; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn level(x: &[f32]) -> f32 { db(x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32) }
    #[test]
    fn loud_and_quiet_words_come_closer_and_silence_stays() {
        // Noise as a voice: four loud words, four quiet ones 12 dB below, pauses with a trace of hiss.
        let mut r = 9u32; let mut low = 0.0f32; let mut st = Studio::default(); let (mut a, mut b) = (vec![], vec![]);
        for k in 0..2400 {
            let w = k / 30; let g = if w % 2 == 1 { 0.0005 } else if w / 8 % 2 == 0 { 0.8 } else { 0.2 };
            let mut f = [0f32; FRAME]; for v in &mut f { r = r.wrapping_mul(1664525).wrapping_add(1013904223); low += ((r >> 8) as f32 / 8388608.0 - 1.0 - low) * 0.08; *v = low * g; }
            a.extend(f); st.run(&mut f, w % 2 == 0); b.extend(f);
        }
        let part = |x: &[f32], w: usize| level(&x[(w * 30 + 10) * FRAME..(w * 30 + 28) * FRAME]);
        let (loud, quiet, none) = (64, 74, 65); let was = part(&a, loud) - part(&a, quiet); let is = part(&b, loud) - part(&b, quiet);
        assert!((was - 12.0).abs() < 1.5 && is < was - 4.0, "{was} {is}");
        assert!(part(&b, none) < part(&a, none) + 9.0, "{} {}", part(&a, none), part(&b, none)); assert!(b.iter().all(|v| v.abs() < 1.5));
    }
    #[test]
    fn listening_for_a_while_changes_nothing() {
        let mut r = 9u32; let mut st = Studio::default(); let mut low = 0.0f32;
        let mut say = |st: &mut Studio, n: usize, g: f32, speech: bool| { let (mut a, mut b) = (vec![], vec![]); for _ in 0..n { let mut f = [0f32; FRAME]; for v in &mut f { r = r.wrapping_mul(1664525).wrapping_add(1013904223); low += ((r >> 8) as f32 / 8388608.0 - 1.0 - low) * 0.08; *v = low * g; } a.extend(f); st.run(&mut f, speech); b.extend(f); } level(&b) - level(&a) };
        say(&mut st, 1000, 0.5, true); let was = say(&mut st, 100, 0.5, true); say(&mut st, 3000, 0.03, false); let is = say(&mut st, 100, 0.5, true); assert!((was - is).abs() < 1.0, "{was} {is}");
    }
    #[test]
    fn nothing_in_nothing_out() { let mut s = Studio::default(); let mut f = [0f32; FRAME]; for _ in 0..500 { s.run(&mut f, true); } assert!(f.iter().all(|v| *v == 0.0)); }
}
