//! What the bot was doing, so that it goes on there the next time: after it was sent away, after a lost connection and after the app was closed.
//! Only on this computer, in `music.json` next to the settings.
use crate::music::Song;
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf, sync::{mpsc::{channel, Sender}, Mutex}};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept { pub queue: Vec<Song>, pub cur: Option<usize>, pub pos: f32, pub playing: bool, pub repeat: bool }

/// The newest state is in memory, so a bot that is called back at once does not wait for the disk. The disk is written by a thread
/// of its own: a slow one must not make the music stutter.
#[derive(Default)]
pub struct Keep { now: Mutex<(u64, Kept)>, out: Option<Sender<Kept>> }
impl Keep {
    pub fn new(path: PathBuf) -> Self {
        let k: Kept = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).map_err(|e| tracing::warn!("music.json: {e}")).ok()).unwrap_or_default();
        let (tx, rx) = channel::<Kept>();
        let _ = std::thread::Builder::new().name("keep".into()).spawn(move || while let Ok(mut k) = rx.recv() {
            while let Ok(n) = rx.try_recv() { k = n; }
            // Beside first, then swapped: a crash never leaves half a file. On the disk before the swap, or a power cut leaves an empty one.
            let t = path.with_extension("tmp"); let r = serde_json::to_vec(&k).map_err(std::io::Error::other).and_then(|b| std::fs::File::create(&t).and_then(|mut f| { f.write_all(&b)?; f.sync_all() })).and_then(|_| std::fs::rename(&t, &path));
            if let Err(e) = r { tracing::warn!("music.json not saved: {:?}", e.kind()); }
        });
        Self { now: Mutex::new((0, k)), out: Some(tx) }
    }
    /// How many are still to come, and how many there are.
    pub fn songs(&self) -> (usize, usize) { let k = &self.now.lock().unwrap().1; let n = k.queue.len(); (if k.repeat { n } else { k.cur.map_or(0, |c| n.saturating_sub(c)) }, n) }
    /// The way out when a file in the queue brings the app down each time.
    pub fn forget(&self) { let mut n = self.now.lock().unwrap(); n.1 = Kept::default(); if let Some(o) = &self.out { let _ = o.send(Kept::default()); } }
    /// A new bot takes over; from now on the one before it has no say any more.
    pub fn take(&self) -> (u64, Kept) { let mut n = self.now.lock().unwrap(); n.0 += 1; n.clone() }
    pub fn put(&self, who: u64, k: Kept) { let mut n = self.now.lock().unwrap(); if n.0 != who || n.1 == k { return; } n.1 = k.clone(); if let Some(o) = &self.out { let _ = o.send(k); } }
    /// How far the song is. The disk hears of it only now and then.
    pub fn at(&self, who: u64, pos: f32, write: bool) { let mut n = self.now.lock().unwrap(); if n.0 != who { return; } n.1.pos = pos; if write { if let Some(o) = &self.out { let _ = o.send(n.1.clone()); } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_there_again_the_next_time() {
        let d = std::env::temp_dir().join(format!("voxio-keep-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("music.json");
        let k = Keep::new(f.clone()); let (a, old) = k.take(); assert_eq!(old, Kept::default());
        let song = Song { loc: "http://x.example/a.mp3".into(), by: "u".into(), name: "Kian".into(), care: true, ask: false };
        let mut now = Kept { queue: vec![song], cur: Some(0), pos: 3.0, playing: true, repeat: true }; k.put(a, now.clone()); k.at(a, 61.5, true); now.pos = 61.5;
        let mut again = Kept::default(); for _ in 0..200 { std::thread::sleep(std::time::Duration::from_millis(10)); again = Keep::new(f.clone()).take().1; if again == now { break; } } assert_eq!(again, now);
        // The one before may still be saying goodbye.
        let (b, k2) = k.take(); assert_eq!(k2, now); k.put(a, Kept::default()); k.at(a, 0.0, true); assert_eq!((k.songs(), k.take().1.pos), ((1, 1), 61.5)); k.put(b, Kept::default()); assert_eq!(k.songs().1, 1); k.forget(); assert_eq!(k.songs(), (0, 0));
        drop(k); std::thread::sleep(std::time::Duration::from_millis(200)); // the thread has written its last
        std::fs::write(&f, "{ half").unwrap(); assert_eq!(Keep::new(f).songs(), (0, 0));
        std::fs::remove_dir_all(d).unwrap();
    }
}
