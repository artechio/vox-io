//! Clips from anywhere, brought to the loudness of our own. Some are made to hurt: hopelessly loud, or quiet until they scream.
//! Neither gets through: the whole clip is set to one loudness, and what still jumps out of it is held down.

const HOP: usize = 480;
/// Loudness of the loud part, as the ear weighs it (K-weighting of ITU-R BS.1770). Our own clips lie around it.
pub const LOUD: f32 = 0.24;
/// Nothing within the clip may be louder than that by more.
const JUMP: f32 = 1.4;
/// A faint clip is not raised without end, or its hiss would be all there is.
const RAISE: f32 = 8.0;
/// Pieces of 10 ms on each side in which a loud spot already counts, so that it is met softly.
const AHEAD: usize = 8;

#[derive(Default)]
struct Bi { a: f32, b: f32 }
impl Bi { fn pass(&mut self, x: f32, c: &[f32; 5]) -> f32 { let y = c[0] * x + self.a; self.a = c[1] * x - c[3] * y + self.b; self.b = c[2] * x - c[4] * y; y } }
const SHELF: [f32; 5] = [1.535_124_9, -2.691_696_2, 1.198_392_8, -1.690_659_3, 0.732_480_8];
const HIGH: [f32; 5] = [1.0, -2.0, 1.0, -1.990_047_5, 0.990_072_25];

/// How loud each 10 ms is, over the 100 ms around it. Stereo, 48 kHz.
fn hear(x: &[f32]) -> Vec<f32> {
    let mut f: [Bi; 4] = Default::default(); let [a, b, c, d] = &mut f;
    let p: Vec<f32> = x.chunks(HOP * 2).map(|k| k.chunks_exact(2).map(|s| { let (l, r) = (b.pass(a.pass(s[0], &SHELF), &HIGH), d.pass(c.pass(s[1], &SHELF), &HIGH)); (l * l + r * r) * 0.5 }).sum::<f32>() / (k.len() / 2).max(1) as f32).collect();
    (0..p.len()).map(|i| { let w = &p[i.saturating_sub(4)..(i + 6).min(p.len())]; (w.iter().sum::<f32>() / w.len() as f32).sqrt() }).collect()
}
/// The mean of the loudest quarter.
fn loud(h: &[f32]) -> f32 { let mut h: Vec<f32> = h.iter().map(|v| v * v).collect(); h.sort_by(|a, b| b.total_cmp(a)); h.truncate((h.len() / 4).max(1)); (h.iter().sum::<f32>() / h.len() as f32).sqrt() }

/// Our own clips are clean already; one that is still louder to the ear than the others is only turned down.
pub fn calm(x: &mut [f32]) { let g = LOUD * 1.2 / loud(&hear(x)).max(1e-9); if g < 1.0 { for v in x { *v *= g; } } }
pub fn even(x: &mut [f32]) {
    for v in x.iter_mut() { if !v.is_finite() { *v = 0.0; } }
    let h = hear(x); if h.is_empty() || loud(&h) < 1e-5 { return; }
    // What screams is taken down first and only then the rest is measured, or one scream would make all else silent.
    // The faint tail after a sound is not the usual loudness, or its hiss would be raised to it.
    let faint = (loud(&h) * 0.02).max(1e-3); let mut mid: Vec<f32> = h.iter().copied().filter(|v| *v > faint).collect(); mid.sort_by(f32::total_cmp);
    let usual = mid.get(mid.len() * 3 / 5).copied().unwrap_or(1.0).max(1e-3);
    let tame: Vec<f32> = h.iter().map(|v| v.min(usual * 2.0)).collect();
    let g = (LOUD / loud(&tame)).min(RAISE);
    let want: Vec<f32> = h.iter().map(|v| g.min(LOUD * JUMP / v.max(1e-9))).collect();
    let n = want.len(); let near = |i: usize, k: usize| i.saturating_sub(k)..(i + k + 1).min(n);
    let low: Vec<f32> = (0..n).map(|i| want[near(i, AHEAD)].iter().copied().fold(f32::MAX, f32::min)).collect();
    let soft: Vec<f32> = (0..n).map(|i| { let w = &low[near(i, AHEAD)]; w.iter().sum::<f32>() / w.len() as f32 }).collect();
    for (i, k) in x.chunks_mut(HOP * 2).enumerate() {
        let (from, to) = (soft[i], soft[(i + 1).min(n - 1)]); let len = (k.len() / 2) as f32;
        for (j, s) in k.chunks_mut(2).enumerate() { let g = from + (to - from) * j as f32 / len; for v in s { let w = *v * g; *v = if w.abs() > 0.7 { w.signum() * (0.7 + 0.25 * ((w.abs() - 0.7) / 0.25).tanh()) } else { w }; } }
    }
}

/// The shape of a clip for its pad: fourteen digits, how loud it is from left to right.
pub fn shape(x: &[f32]) -> String {
    const N: usize = 14; if x.is_empty() { return String::new(); } let n = x.len().div_ceil(N);
    let v: Vec<f32> = (0..N).map(|i| { let c = &x[(i * n).min(x.len())..((i + 1) * n).min(x.len())]; (c.iter().map(|v| v * v).sum::<f32>() / c.len().max(1) as f32).sqrt() }).collect();
    let top = v.iter().copied().fold(1e-6, f32::max); v.iter().map(|v| char::from(b'0' + ((v / top).sqrt() * 9.0).round() as u8)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shape_of_a_clip() {
        let x: Vec<f32> = (0..28000).map(|i| if i < 14000 { 0.5 } else { 0.0 }).collect(); assert_eq!(shape(&x), "99999990000000");
        assert_eq!(shape(&[]), ""); assert_eq!(shape(&[0.0; 5]), "00000000000000"); assert_eq!(shape(&[0.3; 3]).len(), 14);
    }
    fn tone(f: f32, secs: f32, v: impl Fn(f32) -> f32) -> Vec<f32> { (0..(secs * 48000.0) as usize).flat_map(|i| { let t = i as f32 / 48000.0; let s = (std::f32::consts::TAU * f * t).sin() * v(t); [s, s] }).collect() }
    fn after(mut x: Vec<f32>) -> Vec<f32> { even(&mut x); assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.96)); hear(&x) }
    fn top(h: &[f32]) -> f32 { h.iter().copied().fold(0.0, f32::max) }
    #[test]
    fn quiet_and_deafening_end_up_the_same() {
        let square = |v: f32| -> Vec<f32> { tone(700.0, 3.0, |_| 9.0).iter().map(|s| s.clamp(-v, v)).collect() };
        for x in [square(1.0), square(0.05), tone(300.0, 3.0, |_| 0.04), tone(3000.0, 0.3, |_| 1.0)] { let l = loud(&after(x)); assert!((LOUD * 0.8..LOUD * 1.2).contains(&l), "{l}"); }
    }
    #[test]
    fn a_scream_after_silence_is_held_down() {
        // Quiet talk for four seconds, then half a second, or two, at full blast.
        for long in [0.5, 2.0] {
            let h = after(tone(600.0, 4.0 + long, |t| if t < 4.0 { 0.03 } else { 1.0 }));
            let (talk, scream) = (h[200], top(&h)); assert!(scream < LOUD * JUMP * 1.05 && talk > LOUD * 0.35, "{long}: {talk} {scream}");
        }
    }
    #[test]
    fn the_hiss_after_a_sound_stays_low() {
        let x = tone(500.0, 5.0, |t| if t < 0.6 { 0.4 } else { 0.003 }); let (a, b) = (hear(&x), after(x)); assert!(b[300] < a[300] * 2.0, "{} {}", a[300], b[300]);
    }
    #[test]
    fn our_own_clips_are_about_as_loud() {
        for n in crate::board::NAMES.iter().chain(&["horn", "ding", "rimshot", "sad", "laser", "drum"]) { let mut x = crate::sounds::builtin(n).unwrap(); calm(&mut x); let l = loud(&hear(&x)); assert!((LOUD * 0.55..LOUD * 1.25).contains(&l), "{n} {l:.2}"); }
    }
    #[test]
    fn silence_and_nothing_stay() { let mut x = vec![0.0; 9600]; even(&mut x); assert!(x.iter().all(|v| *v == 0.0)); even(&mut []); even(&mut [0.5]); even(&mut [f32::NAN, 0.1]); }
}
