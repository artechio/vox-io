//! "What did they say?": the last ten seconds in which others talked, to be heard once more. They stay in memory, and only here.
use crate::audio::FRAME;
use std::collections::VecDeque;

/// Pieces of 10 ms: how much is kept, how old it may be, and how much of a pause belongs to it.
const KEEP: usize = 1000;
const OLD: u32 = 3000;
const PAUSE: u32 = 30;

#[derive(Default)]
pub struct Past { q: VecDeque<(u32, [f32; FRAME])>, now: u32, still: u32 }
impl Past {
    /// Every 10 ms, mono; `talk`: somebody can be heard in it.
    pub fn push(&mut self, x: &[f32; FRAME], talk: bool) {
        self.now = self.now.wrapping_add(1); self.still = if talk { 0 } else { self.still.saturating_add(1) };
        if self.still <= PAUSE && (talk || !self.q.is_empty()) { self.q.push_back((self.now, *x)); if self.q.len() > KEEP { self.q.pop_front(); } }
        while self.q.front().is_some_and(|f| self.now.wrapping_sub(f.0) > OLD) { self.q.pop_front(); }
    }
    /// Without the long pauses; every piece that was cut out leaves a short slope instead of a click.
    pub fn take(&self) -> Vec<f32> {
        let mut y = Vec::with_capacity(self.q.len() * FRAME); let n = self.q.len(); const S: usize = 240;
        for (i, (at, x)) in self.q.iter().enumerate() {
            let mut f = *x; let gap = |j: Option<usize>| j.and_then(|j| self.q.get(j)).is_none_or(|o| o.0.abs_diff(*at) != 1);
            if gap(i.checked_sub(1)) { for k in 0..S { f[k] *= k as f32 / S as f32; } }
            if i + 1 == n || gap(Some(i + 1)) { for k in 0..S { f[FRAME - 1 - k] *= k as f32 / S as f32; } }
            y.extend(f);
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(p: &mut Past, n: usize, v: f32) { for _ in 0..n { p.push(&[v; FRAME], v != 0.0); } }
    #[test]
    fn the_last_words_without_the_silence() {
        let mut p = Past::default(); run(&mut p, 50, 0.0); assert!(p.take().is_empty());
        run(&mut p, 100, 0.1); run(&mut p, 500, 0.0); run(&mut p, 100, 0.2); let y = p.take(); assert_eq!(y.len(), (100 + 30 + 100) * FRAME); assert!(y[0] == 0.0 && y[y.len() - 1] == 0.0 && y[99 * FRAME] == 0.1 && y[y.len() - FRAME] == 0.2);
        // Never more than ten seconds, and nothing from long ago.
        run(&mut p, 2000, 0.3); assert_eq!(p.take().len(), KEEP * FRAME); run(&mut p, 3100, 0.0); assert!(p.take().is_empty());
    }
}
