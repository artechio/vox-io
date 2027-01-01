//! A clip of a talk: the last half minute in which somebody in the channel talked, the user too, of which a piece can become a sound of the board.
//! Only what the whole channel could hear is in it, never a whisper or a music bot (in a channel of music quality a bot of another client cannot be told from a person). It stays in memory, and goes with the channel, until a piece is kept.
use crate::audio::FRAME;
use std::{collections::VecDeque, path::{Path, PathBuf}};

/// Pieces of 10 ms: how much is held, how old it may be, and how much of a pause belongs to a talk.
const KEEP: usize = 3000;
const OLD: u32 = 12000;
const PAUSE: u32 = 150;
/// The own voice comes in lumps, as the microphone gives it: so much has to wait before it is taken, and never more than that.
const WAIT: usize = FRAME * 12;
const MOST: usize = FRAME * 40;
const BARS: usize = 96;

#[derive(Default)]
pub struct Reel { q: VecDeque<(u32, [i16; FRAME])>, own: VecDeque<f32>, runs: bool, now: u32, still: u32, room: Option<u64>, /** The least that waited during this second, for how long it was watched, and how many pieces are too many. */ low: usize, seen: u32, over: usize }
impl Reel {
    /// What was said in another channel was said to others.
    pub fn room(&mut self, id: Option<u64>) { if self.room != id { *self = Self { room: id, ..Self::default() }; } }
    /// Every 10 ms of the microphone: what the channel gets of it, or nothing.
    pub fn say(&mut self, x: Option<&[f32; FRAME]>) {
        if self.room.is_none() { return; }
        self.own.extend(x.unwrap_or(&[0.0; FRAME])); if self.own.len() > MOST { let n = self.own.len() - WAIT; self.own.drain(..n); }
    }
    /// Every 10 ms of the speaker, mono, without what was whispered.
    pub fn push(&mut self, x: &[f32; FRAME], talk: bool) {
        if self.room.is_none() { return; }
        // A speaker that stood still leaves the own voice behind the others: what is too much goes while nothing is said.
        let quiet = self.own.len() > FRAME * 2 && self.own.iter().take(FRAME).all(|v| v.abs() < 0.004); if self.over > 0 && quiet { self.own.drain(..FRAME); self.over -= 1; }
        let mut y = *x; if self.own.len() < FRAME { self.runs = false; } else if self.own.len() >= WAIT { self.runs = true; }
        let mut mine = 0.0; if self.runs { for (a, b) in y.iter_mut().zip(self.own.drain(..FRAME)) { *a += b; mine += b * b; } }
        self.low = if self.seen == 0 { self.own.len() } else { self.low.min(self.own.len()) }; self.seen += 1; if self.seen >= 100 { self.seen = 0; self.over = self.low.saturating_sub(WAIT) / FRAME; }
        self.now = self.now.wrapping_add(1); self.still = if talk || mine / FRAME as f32 > 0.004 * 0.004 { 0 } else { self.still.saturating_add(1) };
        if self.still <= PAUSE && (self.still == 0 || !self.q.is_empty()) { self.q.push_back((self.now, y.map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16))); if self.q.len() > KEEP { self.q.pop_front(); } }
        while self.q.front().is_some_and(|f| self.now.wrapping_sub(f.0) > OLD) { self.q.pop_front(); }
    }
    /// All of it, without the silence after the last word.
    pub fn take(&self) -> Vec<i16> { let n = self.q.len().saturating_sub((self.still.min(PAUSE) as usize).saturating_sub(20)); self.q.iter().take(n).flat_map(|f| f.1).collect() }
}

pub fn secs(x: &[i16]) -> f32 { x.len() as f32 / 48000.0 }
/// How loud it is from left to right, 0 to 1, the loudest being 1.
pub fn bars(x: &[i16]) -> Vec<f32> {
    let n = x.len().div_ceil(BARS).max(1); let v: Vec<f32> = x.chunks(n).map(|c| (c.iter().map(|v| (*v as f32).powi(2)).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let top = v.iter().copied().fold(1.0, f32::max); v.iter().map(|v| (v / top * 100.0).round() / 100.0).collect()
}
/// From and to in seconds; 5 ms of slope at both ends instead of a click.
pub fn cut(x: &[i16], from: f32, to: f32) -> Vec<f32> {
    let at = |s: f32| ((s.max(0.0) * 48000.0) as usize).min(x.len()); let (a, b) = (at(from), at(to)); if b <= a { return vec![]; }
    let mut y: Vec<f32> = x[a..b].iter().map(|v| *v as f32 / 32768.0).collect(); let n = y.len(); let s = 240.min(n / 2);
    for i in 0..s { let g = i as f32 / s as f32; y[i] *= g; y[n - 1 - i] *= g; } y
}
fn wav(y: &[f32]) -> Vec<u8> {
    let n = (y.len() * 2) as u32; let mut b = Vec::with_capacity(44 + y.len() * 2);
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(1u16.to_le_bytes());
    b.extend(48000u32.to_le_bytes()); b.extend(96000u32.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(n.to_le_bytes());
    for v in y { b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); } b
}
/// The name says only when it was; two within a moment do not meet.
pub fn keep(y: &[f32], dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?; let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let p = dir.join(format!("talk-{at}.wav")); let t = p.with_extension("tmp"); let r = std::fs::write(&t, wav(y)).and_then(|_| std::fs::rename(&t, &p)); if r.is_err() { let _ = std::fs::remove_file(&t); } r.map(|_| p)
}
/// Only files that were put there by `keep`.
pub fn drop(path: &str, dir: &Path) { let p = Path::new(path); if p.parent() == Some(dir) && p.extension().is_some_and(|e| e == "wav") && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("talk-")) { let _ = std::fs::remove_file(p); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn there() -> Reel { let mut r = Reel::default(); r.room(Some(1)); r }
    fn run(r: &mut Reel, n: usize, v: f32) { for _ in 0..n { r.push(&[v; FRAME], v != 0.0); } }
    #[test]
    fn half_a_minute_of_one_channel() {
        let mut r = Reel::default(); run(&mut r, 50, 0.1); assert!(r.take().is_empty(), "in no channel");
        r.room(Some(1)); run(&mut r, 50, 0.0); assert!(r.take().is_empty()); run(&mut r, 100, 0.1); run(&mut r, 100, 0.0); run(&mut r, 100, 0.2); run(&mut r, 900, 0.0); assert_eq!(r.take().len(), (300 + 20) * FRAME);
        run(&mut r, 9000, 0.3); assert_eq!(r.take().len(), KEEP * FRAME); r.room(Some(1)); assert!(!r.take().is_empty()); r.room(Some(2)); assert!(r.take().is_empty());
        run(&mut r, 100, 0.1); run(&mut r, OLD as usize + 200, 0.0); assert!(r.take().is_empty());
    }
    /// The own voice comes ten pieces at once; nothing of it may be torn, and a clock that runs faster must not fill the memory.
    #[test]
    fn the_own_voice_in_lumps() {
        let mut r = there(); for _ in 0..50 { for _ in 0..10 { r.say(Some(&[0.25; FRAME])); } run(&mut r, 10, 0.0); }
        let x = r.take(); let first = x.iter().position(|v| *v != 0).unwrap(); assert!(x[first..].iter().all(|v| *v > 8000) && x.len() - first > 450 * FRAME);
        for _ in 0..500 { r.say(Some(&[0.25; FRAME])); } assert!(r.own.len() <= MOST);
        let mut r = there(); for _ in 0..38 { r.say(None); } for _ in 0..30 { for _ in 0..10 { r.say(Some(&[0.0; FRAME])); } run(&mut r, 10, 0.0); } assert!(r.own.len() <= WAIT + FRAME * 2, "{}", r.own.len() / FRAME);
        let mut r = there(); for _ in 0..50 { r.say(Some(&[0.25; FRAME])); r.push(&[0.25; FRAME], true); } assert!(r.take().last().unwrap() > &16000, "both at once");
        let mut r = there(); for _ in 0..50 { r.say(None); r.push(&[0.0; FRAME], false); } assert!(r.take().is_empty());
    }
    #[test]
    fn a_piece_becomes_a_file() {
        let x: Vec<i16> = (0..96000).map(|i| if i < 48000 { 0 } else { 16384 }).collect(); assert_eq!(secs(&x), 2.0); let b = bars(&x); assert_eq!((b.len(), b[0], b[BARS - 1]), (BARS, 0.0, 1.0)); assert!(bars(&[]).is_empty());
        assert_eq!(cut(&x, 1.0, 9.0).len(), 48000); assert!(cut(&x, 1.5, 1.0).is_empty() && cut(&x, 7.0, 9.0).is_empty() && cut(&x, f32::NAN, 0.0).is_empty()); let y = cut(&x, 1.0, 1.5); assert!(y[0] == 0.0 && y[23999] == 0.0 && y[300] == 0.5);
        let dir = std::env::temp_dir().join(format!("voxio-reel-{}", std::process::id())); let (p, o) = (keep(&y, &dir).unwrap(), keep(&y, &dir).unwrap()); assert_ne!(p, o);
        let back = crate::decode::load_clip(&p.to_string_lossy(), 60).unwrap(); assert_eq!(back.len(), 48000); assert!((back[1000] - 0.5).abs() < 1e-3);
        drop(&o.to_string_lossy(), Path::new("/elsewhere")); assert!(o.exists()); let other = dir.join("mine.wav"); std::fs::write(&other, b"x").unwrap(); drop(&other.to_string_lossy(), &dir); assert!(other.exists());
        drop(&p.to_string_lossy(), &dir); drop(&o.to_string_lossy(), &dir); assert!(!p.exists() && !o.exists()); let _ = std::fs::remove_dir_all(dir);
    }
}
