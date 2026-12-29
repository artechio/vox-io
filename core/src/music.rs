//! The music bot: a second, separate client that sits in a channel and plays a queue.
use crate::{apps, audio::opus, decode::{is_url, Source}, dsp::soft_clip, face::{Faces, Mine}, net::{self, err_code, ConnectReq}, keep::{Keep, Kept}, Emit};
use audiopus::{Application, Channels};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{sync_channel, Receiver, TryRecvError, TrySendError}, Arc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tsclientlib::{events::Event, ChannelId, Identity, MessageTarget, OutCommandExt, StreamItem};
use tsproto_packets::packets::{AudioData, CodecType, OutAudio};

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum MusicCmd {
    Add { items: Vec<String> },
    /// The sound of a running program, at once. It stands in the queue only once.
    Listen { pid: u32, name: String },
    Toggle, Next, Prev,
    /// To this second of the song, or so many seconds further (back, if below zero).
    Seek { pos: f32 }, Wind { by: f32 },
    Jump { index: usize },
    Remove { index: usize },
    Clear,
    Volume { volume: f32 },
    Repeat { on: bool },
    /// What is still to come, in another order.
    Shuffle,
    /// What the others may do from the chat. `owner` is the unique id of the user of this app.
    Rules { songs: bool, links: bool, #[serde(default)] folder: String, #[serde(default)] owner: String, #[serde(default)] fa: bool },
    Come { channel: u64, #[serde(default)] password: String },
    #[serde(skip)] Quit,
}

/// Something to play. `by` and `name` are empty when the owner added it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song { pub loc: String, pub by: String, pub name: String, /** Named by somebody else, so it is opened with care. */ pub care: bool,
    /// A program from an earlier day, or one that was paused or left: it is heard again only when the owner says so, never because its turn came or somebody wrote `!play`.
    #[serde(skip)] pub ask: bool }
/// Who writes in the chat.
#[derive(Clone, Default)]
pub struct Who { pub uid: String, pub name: String, pub owner: bool }
#[derive(Debug, PartialEq)]
pub enum Say { Nothing, Text(String), /** Look for a file with these words. */ Find(String) }

const FILES: [&str; 6] = ["mp3", "wav", "ogg", "flac", "m4a", "aac"];
/// How many of one person may wait, and how many there are at all.
const EACH: usize = 5;
const ALL: usize = 200;

/// The same word however it is typed: small letters, one kind of ye and kaf, no signs.
fn plain(s: &str) -> String { s.to_lowercase().chars().map(|c| match c { 'ي' | 'ى' => 'ی', 'ك' => 'ک', 'أ' | 'إ' | 'آ' => 'ا', '\u{200c}' => ' ', c if c.is_alphanumeric() => c, _ => ' ' }).collect() }
/// The file whose name has all the words, the shortest one first. Only what lies in the folder the owner chose.
fn search(dir: &Path, words: &str) -> Option<PathBuf> {
    let want = plain(words); let want: Vec<&str> = want.split_whitespace().collect(); if want.is_empty() { return None; }
    let (mut dirs, mut best, mut n) = (VecDeque::from([(dir.to_path_buf(), 0)]), None::<(usize, PathBuf)>, 0);
    while let Some((d, deep)) = dirs.pop_front() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            n += 1; if n > 50_000 { return best.map(|b| b.1); } let Ok(t) = f.file_type() else { continue }; let p = f.path(); // links are not followed
            if t.is_dir() { if deep < 5 { dirs.push_back((p, deep + 1)); } continue; }
            if !t.is_file() || !p.extension().and_then(|e| e.to_str()).is_some_and(|e| FILES.contains(&e.to_lowercase().as_str())) { continue; }
            let name = plain(&p.file_stem().unwrap_or_default().to_string_lossy()); let len = name.len();
            if want.iter().all(|w| name.contains(w)) && best.as_ref().is_none_or(|b| (len, &p) < (b.0, &b.1)) { best = Some((len, p)); }
        }
    }
    best.map(|b| b.1)
}
/// Sites that do not give a sound to anybody but their own player.
fn locked(url: &str) -> bool {
    let h = url.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_lowercase();
    ["youtube.com", "youtu.be", "spotify.com", "soundcloud.com", "music.apple.com", "deezer.com", "tidal.com"].iter().any(|s| h == *s || h.ends_with(&format!(".{s}")))
}
/// Fit for a line in the chat: short, and nothing in it is read as a tag.
fn tidy(s: &str) -> String { let s: String = s.chars().map(|c| if c.is_control() || "[]".contains(c) { ' ' } else { c }).collect(); if s.chars().count() > 70 { s.chars().take(69).chain(['…']).collect() } else { s } }

enum Msg { /** How long it is, and where it begins. */ Meta(Option<f32>, f32), Pcm(Vec<f32>), End, Fail(String) }

/// A running program instead of a file. It is live: when nobody takes the sound, it is dropped and not kept for later.
/// `wait`: it was playing the last time, so it goes on as soon as somebody opens the program.
fn listen(pid: u32, name: String, wait: bool, stop: Arc<AtomicBool>) -> Receiver<Msg> {
    let (tx, rx) = sync_channel(8);
    std::thread::spawn(move || {
        let mut waited = 0;
        let pid = loop {
            if let Some(p) = apps::find(pid, &name) { break p; }
            waited += 1; if !wait || waited > 100 { let _ = tx.send(Msg::Fail("the program is closed".into())); return; }
            for _ in 0..15 { if stop.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(200)); }
        };
        let _ = tx.send(Msg::Meta(None, 0.0)); // from here on it is heard, and the owner is told
        let mut heard = false;
        tracing::warn!("program sound: listening");
        let r = apps::capture(pid, |f| !stop.load(Relaxed) && match f { Some(f) => { if !heard && loud(&f) { heard = true; tracing::warn!("program sound: first sound"); } !matches!(tx.try_send(Msg::Pcm(f)), Err(TrySendError::Disconnected(_))) } None => true });
        if let Err(e) = r { tracing::warn!("program sound: {e}"); let _ = tx.send(Msg::Fail(e.to_string())); }
    });
    rx
}

fn loud(f: &[f32]) -> bool { f.iter().any(|v| v.abs() > 1e-3) }

/// `from`: where it was the last time, or where somebody wants it (`hard`). A link has to be read up to there first.
/// The length of a song can be a guess and some files know no places: then it is listened through up to there, and it may turn out to be over.
/// A link that breaks off (a server lets go of whoever is paused for long) is asked for again and goes on there.
fn decode(loc: String, care: bool, from: Option<f32>, hard: bool, stop: Arc<AtomicBool>) -> Receiver<Msg> {
    if let Some((pid, n)) = apps::parse(&loc) { return listen(pid, n.into(), from.is_some(), stop); }
    let (tx, rx) = sync_channel(75); // 1.5 s ahead
    std::thread::spawn(move || {
        let open = || Source::song(&loc, care, stop.clone()); let (mut at, mut past) = (0.0, 0);
        let s = open().and_then(|mut s| match from.filter(|f| *f > 0.0) { Some(f) => match s.seek(f) { Some(a) => { at = a; Ok(s) } None => { if hard { at = f; past = (f * 48000.0) as usize * 2; } open() } }, None => Ok(s) });
        let mut s = match s { Ok(s) => s, Err(e) => { let _ = tx.send(Msg::Fail(e.to_string())); return; } };
        let _ = tx.send(Msg::Meta(s.duration, at));
        let mut b = Vec::new(); let (mut sent, mut fresh, mut tries) = (0usize, 0usize, 0); let mut way = (std::time::Instant::now(), 0usize);
        loop {
            let (had, long) = (b.len(), s.duration); let more = s.next(&mut b);
            if past > 0 { let n = past.min(b.len() - had); b.drain(had..had + n); past -= n; }
            fresh += b.len() - had; if fresh > 96000 * 10 { tries = 0; }
            // A radio that does not say so sends no faster than it plays: the way back would take as long as it was on.
            if past > 0 && s.loose && way.1 > 0 && way.0.elapsed().as_secs() > 20 && ((way.1 - past) as u64) < way.0.elapsed().as_secs() * 96000 * 3 { let _ = tx.send(Msg::End); return; }
            if long.is_some() && s.duration.is_none() { let _ = tx.send(Msg::Meta(None, at + sent as f32 / 96000.0)); } // another piece began, so the length is not known
            // At the same place again, without a length or a size: some servers end every song like that.
            let over = s.loose && s.duration.is_none() && tries > 0 && past < 48000 && fresh < 48000;
            if !more && s.broke() && !over {
                // As far as it was heard, with what is still in `b`.
                let to = at + (sent + b.len()) as f32 / 96000.0; if !s.live && s.duration.is_some_and(|d| to >= d - 0.5) { let _ = tx.send(Msg::End); return; }
                let on = loop {
                    let Some(w) = [0, 1, 3, 6].get(tries) else { break None }; tries += 1; fresh = 0; tracing::warn!("a link broke off, again");
                    for _ in 0..w * 5 { if stop.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(200)); }
                    let Ok(mut n) = open() else { continue }; if s.live { break Some((n, 0.0)); }
                    if s.loose { break Some((n, to)); }
                    match n.seek(to) { Some(a) => break Some((n, to - a)), None => if let Ok(n) = open() { break Some((n, to)); } }
                };
                let Some((mut n, skip)) = on else { let _ = tx.send(Msg::Fail("the link broke off".into())); return; };
                n.live = s.live; if s.duration.is_none() { n.duration = None; } s = n; past = (skip.max(0.0) * 48000.0) as usize * 2; way = (std::time::Instant::now(), past); continue;
            }
            if !more && !b.is_empty() { let n = b.len().div_ceil(1920) * 1920; b.resize(n, 0.0); }
            let n = b.len() / 1920 * 1920;
            for c in b[..n].chunks(1920) { if stop.load(Relaxed) || tx.send(Msg::Pcm(c.to_vec())).is_err() { return; } sent += 1920; }
            b.drain(..n);
            if !more { let _ = tx.send(Msg::End); return; }
        }
    });
    rx
}

pub fn title(loc: &str) -> String {
    if let Some((_, n)) = apps::parse(loc) { return n.into(); }
    // The bot says this to anybody who asks, so only the host and the name of the file: a password may stand in front of it, a key in between or behind.
    if is_url(loc) {
        let l = loc.split_once("://").map_or(loc, |x| x.1); let (host, path) = l.split_at(l.find(['/', '\\', '?', '#']).unwrap_or(l.len()));
        let (host, path) = (host.rsplit('@').next().unwrap_or(""), path.split(['?', '#']).next().unwrap_or("").trim_end_matches('/')); return match path.rsplit(['/', '\\']).next() { Some(f) if !f.is_empty() => format!("{host}/{f}"), _ => host.into() };
    }
    Path::new(loc).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| loc.into())
}

#[derive(Default)]
struct Rules { songs: bool, links: bool, folder: Option<PathBuf>, owner: String, fa: bool }

pub struct Player {
    pub queue: Vec<Song>,
    pub cur: Option<usize>,
    pub playing: bool,
    pub repeat: bool,
    pub volume: f32,
    pos: f32,
    dur: Option<f32>,
    rx: Option<Receiver<Msg>>,
    stop: Arc<AtomicBool>,
    fails: usize,
    /// A program that is not open yet.
    waiting: bool,
    /// A file or link of which nothing is known yet, and what came of it while it was paused.
    opening: bool,
    early: Option<Msg>,
    /// 20 ms pieces without a sound, while a program is played.
    still: u32,
    pub dirty: bool,
    /// Who wants the next song.
    votes: HashSet<String>,
    rules: Rules,
    seed: u64,
    pub error: Option<String>,
    /// The song that could not be played was asked for in the chat.
    theirs: bool,
    /// What was played the last time, until the bot is there: which one, from where, and whether it was running.
    later: Option<(usize, f32, bool)>,
    /// It would play, but the bot is not yet in the channel it was called to.
    held: bool,
}

impl Player {
    pub fn new(volume: f32) -> Self {
        Self { queue: vec![], cur: None, playing: false, repeat: false, volume, pos: 0.0, dur: None, rx: None, stop: Default::default(), fails: 0, waiting: false, opening: false, early: None, still: 0, dirty: true, error: None, theirs: false, later: None, held: false, votes: HashSet::new(), rules: Rules::default(), seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1 }
    }
    /// The queue of the last time. It does not play before `wake`.
    pub fn recall(&mut self, k: Kept) {
        self.later = k.cur.filter(|c| *c < k.queue.len()).map(|c| (c, if k.pos.is_finite() { k.pos.max(0.0) } else { 0.0 }, k.playing)); self.queue = k.queue; self.repeat = k.repeat;
        for (i, s) in self.queue.iter_mut().enumerate() { s.ask = apps::parse(&s.loc).is_some() && !self.later.is_some_and(|l| l.0 == i && l.2); }
        if self.later.is_some_and(|l| self.queue[l.0].ask) { self.later = None; }
    }
    pub fn wake(&mut self) { if let (Some((i, pos, on)), None) = (self.later.take(), self.cur) { let link = is_url(&self.queue[i].loc); self.begin(i, (!link).then_some(if pos > 1.0 { pos } else { 0.0 }), false); if !link { self.pos = pos; } /* a link begins anew */ self.playing = on; } }
    /// In another channel than the wanted one nobody asked for the music: it waits until the bot gets there, or somebody presses play.
    pub fn hold(&mut self) { self.held = std::mem::take(&mut self.playing); self.dirty = true; }
    pub fn arrived(&mut self) { if std::mem::take(&mut self.held) && self.cur.is_some() { self.playing = true; self.dirty = true; } }
    pub fn kept(&self) -> Kept { Kept { queue: self.queue.clone(), cur: self.cur, pos: self.pos, playing: self.playing || self.held, repeat: self.repeat } }
    /// From here, past what only the owner may start.
    pub fn start(&mut self, mut i: usize) { while self.queue.get(i).is_some_and(|s| s.ask) { i += 1; } self.begin(i, None, false) }
    /// Every program but the one that is heard right now needs the owner to be heard again.
    fn shut(&mut self) { let on = self.cur.filter(|_| self.playing); for (i, s) in self.queue.iter_mut().enumerate() { if Some(i) != on && apps::parse(&s.loc).is_some() { s.ask = true; } } }
    /// The same from the owner, in the window or in the chat: the song it leads to may be such a program.
    pub fn order(&mut self, c: MusicCmd) {
        let i = match &c { MusicCmd::Toggle => Some(self.cur.unwrap_or(0)), MusicCmd::Next => { let n = self.cur.map_or(0, |c| c + 1); Some(if n >= self.queue.len() && self.repeat { 0 } else { n }) } MusicCmd::Prev => { let c = self.cur.unwrap_or(0); Some(if self.pos > 3.0 { c } else { c.saturating_sub(1) }) } MusicCmd::Jump { index } => Some(*index), _ => None };
        if let Some(s) = i.and_then(|i| self.queue.get_mut(i)) { s.ask = false; } self.apply(c);
    }
    fn begin(&mut self, i: usize, from: Option<f32>, hard: bool) {
        self.stop.store(true, Relaxed);
        self.rx = None; self.early = None; self.held = false; self.opening = false; self.waiting = false; self.still = 0; self.pos = 0.0; self.dur = None; self.dirty = true; self.votes.clear();
        if i >= self.queue.len() { self.cur = None; self.playing = false; self.shut(); return; }
        self.stop = Default::default();
        self.rx = Some(decode(self.queue[i].loc.clone(), self.queue[i].care, from, hard, self.stop.clone()));
        self.waiting = apps::parse(&self.queue[i].loc).is_some(); self.opening = !self.waiting; self.cur = Some(i); self.playing = true; self.shut();
    }
    /// Only where the length is known: not in a program or a radio. Paused stays paused, and who voted for the next song still did.
    fn seek(&mut self, to: f32) {
        let (Some(i), Some(d), true) = (self.cur, self.dur, to.is_finite()) else { return }; let to = to.clamp(0.0, (d - 0.5).max(0.0));
        let (on, held, votes) = (self.playing, self.held, std::mem::take(&mut self.votes)); self.begin(i, Some(to), true); (self.playing, self.held, self.votes, self.pos, self.dur) = (on, held, votes, to, Some(d));
    }
    pub fn skip(&mut self) {
        let n = self.cur.map_or(0, |c| c + 1);
        if n >= self.queue.len() && self.repeat && self.fails < self.queue.len() { self.start(0) } else { self.start(n) }
    }
    pub fn apply(&mut self, c: MusicCmd) {
        self.dirty = true;
        match c {
            MusicCmd::Add { items } => for loc in items { self.add(Song { loc, ..Default::default() }); }
            MusicCmd::Listen { pid, name } => {
                let loc = format!("app:{pid}:{name}"); let i = self.queue.iter().position(|s| apps::parse(&s.loc).is_some_and(|a| a.1 == name));
                let i = match i { Some(i) => { self.queue[i].loc = loc; self.queue[i].ask = false; i } None => { self.queue.push(Song { loc, ..Default::default() }); self.queue.len() - 1 } };
                self.fails = 0; self.start(i);
            }
            MusicCmd::Toggle => if self.cur.is_none() { self.fails = 0; self.start(0) } else { self.playing = !self.playing; self.held = false; },
            MusicCmd::Next => { self.fails = 0; self.skip() }
            MusicCmd::Prev => { self.fails = 0; let c = self.cur.unwrap_or(0); self.start(if self.pos > 3.0 { c } else { c.saturating_sub(1) }) }
            MusicCmd::Seek { pos } => self.seek(pos),
            MusicCmd::Wind { by } => self.seek(self.pos + by),
            MusicCmd::Jump { index } => { self.fails = 0; self.start(index) }
            MusicCmd::Remove { index } => if index < self.queue.len() {
                self.queue.remove(index);
                match self.cur { // Paused stays paused, and with repeat the first one follows the last.
                    Some(c) if c == index => { let (on, held) = (self.playing, self.held); self.start(if index >= self.queue.len() && self.repeat { 0 } else { index }); let any = self.cur.is_some(); (self.playing, self.held) = (on && any, held && any); }
                    Some(c) if c > index => self.cur = Some(c - 1), _ => {} }
            },
            MusicCmd::Clear => { self.queue.clear(); self.start(0) }
            MusicCmd::Volume { volume } => self.volume = volume.clamp(0.0, 1.0),
            MusicCmd::Repeat { on } => self.repeat = on,
            MusicCmd::Shuffle => { let a = self.cur.map_or(0, |c| c + 1); for i in (a + 1..self.queue.len()).rev() { let j = a + (self.dice() % (i - a + 1) as u64) as usize; self.queue.swap(i, j); } }
            MusicCmd::Rules { songs, links, folder, owner, fa } => self.rules = Rules { songs, links, folder: (!folder.is_empty()).then(|| folder.into()), owner, fa },
            MusicCmd::Come { .. } | MusicCmd::Quit => {}
        }
    }
    fn dice(&mut self) -> u64 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17; self.seed >> 11 }
    fn add(&mut self, s: Song) { let n = self.queue.len(); self.queue.push(s); if self.cur.is_none() { self.fails = 0; self.start(n); } self.dirty = true; }
    /// The next 20 ms, if there is something to play.
    pub fn frame(&mut self) -> Option<Vec<f32>> {
        if !self.playing {
            if self.opening { match self.rx.as_ref()?.try_recv() { Ok(Msg::Meta(d, at)) => { self.dur = d; self.pos = at; self.opening = false; self.dirty = true; } Ok(m) => { self.early = Some(m); self.opening = false; } Err(_) => {} } } // so it can be wound while it is paused
            return None;
        }
        self.still += 1;
        loop {
            match self.early.take().map_or_else(|| self.rx.as_ref().map_or(Err(TryRecvError::Empty), |r| r.try_recv()), Ok) {
                Ok(Msg::Meta(d, at)) => { self.opening = false; self.dur = d; self.pos = at; self.waiting = false; self.dirty = true; }
                Ok(Msg::Pcm(mut p)) => {
                    self.pos += 0.02; if self.pos > 1.0 { self.fails = 0; }
                    if loud(&p) { self.still = 0; }
                    let g = self.volume * self.volume;
                    for v in p.iter_mut() { *v = soft_clip(*v * g); }
                    return Some(p);
                }
                Ok(Msg::Fail(e)) => { self.flop(&e); return None; }
                // A song without a sound is a broken one; a link that is over at once would be asked for again and again with repeat.
                Ok(Msg::End) => { if self.pos == 0.0 { self.flop("not-audio"); } else { if self.pos < 1.0 && self.cur.is_some_and(|c| is_url(&self.queue[c].loc)) { self.fails += 1; } else { self.fails = 0; } self.skip(); } return None; }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => { if self.pos == 0.0 { self.fails += 1; } self.skip(); return None; }
            }
        }
    }
    fn flop(&mut self, e: &str) { let Some(s) = self.cur.and_then(|c| self.queue.get(c)) else { return }; self.theirs = !s.by.is_empty() || s.care; if self.fails < 3 { self.error = Some(format!("{}\n{e}", title(&s.loc))); } self.fails += 1; /* a whole folder that is gone is said three times, not two hundred */ self.skip(); }
    pub fn view(&self, state: &str, channel: Option<u64>) -> serde_json::Value {
        json!({ "state": state, "queue": self.queue.iter().map(|q| title(&q.loc)).collect::<Vec<_>>(), "by": self.queue.iter().map(|q| &q.name).collect::<Vec<_>>(), "cur": self.cur, "playing": self.playing, "live": self.cur.is_some_and(|c| apps::parse(&self.queue[c].loc).is_some()), "waiting": self.waiting, "quiet": self.still > 150, "repeat": self.repeat,
            "volume": self.volume, "pos": self.pos, "dur": self.dur, "channel": channel.map(|c| c.to_string()) })
    }
    fn t(&self, en: &str, fa: &str) -> String { if self.rules.fa { fa } else { en }.into() }
    fn upcoming(&self) -> std::ops::Range<usize> { self.cur.map_or(self.queue.len(), |c| c + 1)..self.queue.len() }
    /// May they add one more? Otherwise why not.
    fn room(&self, who: &Who) -> Result<(), String> {
        if !who.owner && !self.rules.songs { return Err(self.t("Only the one who brought me can add songs.", "فقط کسی که من رو آورده می‌تونه آهنگ اضافه کنه.")); }
        if !who.owner && self.queue[self.upcoming()].iter().filter(|s| s.by == who.uid).count() >= EACH { return Err(self.t("You have 5 songs waiting; let some of them play first.", "۵ تا آهنگت توی صفه؛ بذار چندتاش پخش شه.")); }
        if self.queue.len() - self.played() >= ALL { return Err(self.t("The queue is full.", "صف پره.")); } Ok(())
    }
    /// How many are over and will not come again: they make room for new ones.
    fn played(&self) -> usize { if self.repeat { 0 } else { self.cur.unwrap_or(self.queue.len()) } }
    fn put(&mut self, loc: String, care: bool, who: &Who) -> String {
        let old = (self.queue.len() + 1).saturating_sub(ALL).min(self.played()); self.queue.drain(..old); self.cur = self.cur.map(|c| c - old);
        let name = title(&loc); let n = self.queue[self.upcoming()].len(); let idle = self.cur.is_none();
        self.add(Song { loc, by: if who.owner { String::new() } else { who.uid.clone() }, name: if who.owner { String::new() } else { tidy(&who.name) }, care, ask: false });
        if idle { format!("▶ {}", tidy(&name)) } else { format!("+ {} ({})", tidy(&name), n + 1) }
    }
    /// What the search in the folder found; it may take a moment, so it comes back on its own.
    pub fn found(&mut self, words: &str, file: Option<PathBuf>, who: &Who) -> String {
        let Some(p) = file else { return format!("{} {}", self.t("Not found:", "پیدا نشد:"), tidy(words)) };
        match self.room(who) { Ok(()) => self.put(p.to_string_lossy().into_owned(), false, who), Err(e) => e }
    }
    /// A button pressed from the chat. A program that stands still stays silent for everybody but the owner, who may be watching something private there by now.
    fn told(&mut self, who: &Who, c: MusicCmd) -> Say {
        if who.owner { self.order(c); return Say::Nothing; }
        if matches!(c, MusicCmd::Toggle) && self.cur.is_some_and(|c| self.queue[c].ask) { return Say::Text(self.t("Only the one who brought me can switch the sound of a program on.", "صدای برنامه رو فقط کسی که من رو آورده می‌تونه روشن کنه.")); }
        self.apply(c); Say::Nothing
    }
    /// What people in the channel may do. `ears`: those who listen. Files are only ever named, never given as a path; links are
    /// opened with care (`Source::stranger`), and those of others only when the owner allows it, since the address of this computer shows.
    pub fn chat(&mut self, text: &str, who: &Who, ears: &[String]) -> Say {
        let text = text.trim(); let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, "")); let rest = crate::music::bare(rest.trim());
        let number = |s: &str| s.chars().map(|c| match c { '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8), c => c }).collect::<String>().trim_end_matches(['%', '٪']).parse::<usize>().ok();
        if !who.owner { self.shut(); }
        let next = self.upcoming(); let own = who.owner || self.cur.is_some_and(|c| self.queue[c].by == who.uid);
        match word.to_lowercase().as_str() {
            "!play" | "!p" | "!add" | "!پخش" => {
                if rest.is_empty() { return if self.playing { Say::Nothing } else { self.told(who, MusicCmd::Toggle) }; }
                if let Err(e) = self.room(who) { return Say::Text(e); }
                if is_url(&rest) {
                    if locked(&rest) { return Say::Text(self.t("That site keeps its music to itself. Send a direct link to an mp3, or the name of a song.", "این سایت آهنگش رو به بات نمی‌ده. لینک مستقیم mp3 بفرست، یا اسم آهنگ رو.")); }
                    if !who.owner && !self.rules.links { return Say::Text(self.t("Links are switched off. Try the name of a song.", "لینک خاموشه. اسم آهنگ رو بنویس.")); }
                    return Say::Text(self.put(rest, true, who));
                }
                if self.rules.folder.is_some() { return Say::Find(rest); }
                // Without a folder there is only what was in the queue.
                let want = plain(&rest); let hit = self.queue.iter().find(|s| { let n = plain(&title(&s.loc)); apps::parse(&s.loc).is_none() && want.split_whitespace().all(|w| n.contains(w)) }).filter(|_| !want.trim().is_empty()).map(|s| (s.loc.clone(), s.care));
                Say::Text(match hit { Some((l, care)) => self.put(l, care, who), None => self.t("I have no folder to look in. Send a direct link, or ask the one who brought me to choose a folder.", "پوشه‌ای ندارم که بگردم. لینک مستقیم بفرست، یا به کسی که من رو آورده بگو یه پوشه انتخاب کنه.") })
            }
            "!skip" | "!next" | "!s" | "!بعدی" => {
                if self.cur.is_none() { return Say::Nothing; } self.votes.retain(|v| ears.contains(v)); self.votes.insert(who.uid.clone()); let need = if ears.len() <= 2 { 1 } else { ears.len().div_ceil(2) };
                if own || self.votes.len() >= need { return self.told(who, MusicCmd::Next); }
                Say::Text(if self.rules.fa { format!("⏭ {} از {}؛ بقیه هم ‎!skip بنویسن", self.votes.len(), need) } else { format!("⏭ {} of {}: others write !skip, too", self.votes.len(), need) })
            }
            "!prev" | "!back" | "!قبلی" => self.told(who, MusicCmd::Prev),
            "!seek" | "!ff" | "!برو" => {
                let (sign, t) = match rest.chars().next() { Some('+') => (1.0, &rest[1..]), Some('-') => (-1.0, &rest[1..]), _ => (0.0, &rest[..]) };
                let secs = t.trim().split(':').try_fold(0usize, |a, p| a.checked_mul(60)?.checked_add(number(p)?)).filter(|_| t.matches(':').count() < 3);
                match secs { _ if self.cur.is_none() || self.opening => Say::Nothing, _ if self.dur.is_none() => Say::Text(self.t("This one cannot be wound.", "این یکی عقب و جلو نمی‌شه.")), Some(s) => {
                        // To the end is as good as !skip, and that needs the others.
                        let to = if sign == 0.0 { s as f32 } else { self.pos + sign * s as f32 }; if to > self.pos && !own && ears.len() > 2 { return Say::Text(self.t("Only who added the song can move it forward. Try !skip.", "فقط کسی که آهنگ رو گذاشته می‌تونه ببردش جلو. ‎!skip رو امتحان کن.")); }
                        self.apply(MusicCmd::Seek { pos: to }); Say::Nothing
                    } None => Say::Text(self.t("Where to? For example !seek 1:30 or !seek +10", "کجا؟ مثلاً ‎!seek 1:30 یا ‎!seek +10")) }
            }
            "!pause" | "!stop" | "!بسه" => { self.playing = false; self.held = false; self.dirty = true; Say::Nothing }
            "!resume" | "!ادامه" => if self.playing { Say::Nothing } else { self.told(who, MusicCmd::Toggle) },
            "!vol" | "!volume" | "!صدا" => match number(&rest) { Some(v) => { self.apply(MusicCmd::Volume { volume: v.min(100) as f32 / 100.0 }); Say::Nothing } None => Say::Text(format!("{:.0}%", self.volume * 100.0)) },
            "!loop" | "!repeat" | "!تکرار" => { self.repeat = !self.repeat; self.dirty = true; Say::Text(if self.repeat { self.t("🔁 The queue repeats.", "🔁 صف تکرار می‌شه.") } else { self.t("The queue plays once.", "صف یه بار پخش می‌شه.") }) }
            "!shuffle" | "!قاطی" => { self.apply(MusicCmd::Shuffle); Say::Text("🔀".into()) }
            "!np" | "!now" | "!چیه" => Say::Text(match self.cur { None => self.t("Nothing is playing.", "چیزی پخش نمی‌شه."), Some(c) => { let s = &self.queue[c]; let by = if s.name.is_empty() { String::new() } else { format!(" · {}", s.name) }; let clock = |t: f32| format!("{}:{:02}", t as u32 / 60, t as u32 % 60); format!("♪ {}{by} · {}{}", tidy(&title(&s.loc)), clock(self.pos), self.dur.map_or(String::new(), |d| format!(" / {}", clock(d)))) } }),
            "!queue" | "!q" | "!list" | "!صف" => {
                let l: Vec<String> = self.queue[next.clone()].iter().take(8).enumerate().map(|(i, s)| format!("{}) {}", i + 1, tidy(&title(&s.loc)))).collect();
                if l.is_empty() { return Say::Text(self.t("Nothing is waiting.", "چیزی توی صف نیست.")); } let more = next.len() - l.len(); Say::Text(l.join("\n") + &if more > 0 { format!("\n… +{more}") } else { String::new() })
            }
            "!remove" | "!rm" | "!حذف" => {
                let Some(i) = number(&rest).and_then(|n| n.checked_sub(1)).filter(|i| *i < next.len()).map(|i| i + next.start) else { return Say::Text(self.t("Which one? For example !remove 2", "کدوم؟ مثلاً ‎!remove 2")) };
                if !who.owner && self.queue[i].by != who.uid { return Say::Text(self.t("That one is not yours.", "این رو یکی دیگه گذاشته.")); }
                let n = tidy(&title(&self.queue[i].loc)); self.apply(MusicCmd::Remove { index: i }); Say::Text(format!("− {n}"))
            }
            // Everybody clears away their own.
            "!clear" | "!خالی" => { let c = self.cur; let mut i = 0; self.queue.retain(|s| { let stays = Some(i) == c || c.is_some_and(|c| i < c) || !(who.owner || s.by == who.uid); i += 1; stays }); self.dirty = true; Say::Nothing }
            "!help" | "!کمک" => Say::Text(self.t("♪ !play name or link · !skip · !queue · !np · !pause · !resume · !prev · !seek 1:30 · !vol 40 · !remove 2 · !clear · !shuffle · !loop", "‎!play اسم یا لینک · ‎!skip بعدی · ‎!queue صف · ‎!np چی پخش می‌شه · ‎!pause · ‎!resume · ‎!prev قبلی · ‎!seek 1:30 · ‎!vol 40 · ‎!remove 2 · ‎!clear · ‎!shuffle قاطی · ‎!loop تکرار")),
            _ => Say::Nothing,
        }
    }
}
/// Clients put links into tags: `[URL]x[/URL]` or `[URL=x]name[/URL]`.
fn bare(s: &str) -> String {
    let low = s.to_ascii_lowercase(); if !low.starts_with("[url") { return s.into(); }
    let Some((head, tail)) = s.split_once(']') else { return s.into() }; if let Some((_, u)) = head.split_once('=') { return u.trim().into(); }
    tail[..tail.to_ascii_lowercase().find("[/url]").unwrap_or(tail.len())].trim().into()
}
/// How often the bot may speak: servers throw out who writes too much, and nobody should be able to make it do so.
struct Breath { left: f32, at: Instant }
impl Breath { fn take(&mut self) -> bool { self.left = (self.left + self.at.elapsed().as_secs_f32() / 2.0).min(4.0); self.at = Instant::now(); if self.left < 1.0 { return false; } self.left -= 1.0; true } }

impl Drop for Player { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

pub async fn run(req: ConnectReq, id: Identity, channel: Option<u64>, volume: f32, keep: Arc<Keep>, emit: Emit, mut rx: mpsc::UnboundedReceiver<MusicCmd>, password: Option<String>) {
    let mut p = Player::new(volume); let (me, last) = keep.take(); p.recall(last); let mut woken = false;
    emit("music", p.view("connecting", None));
    // Not output-muted: the server drops everything a muted client sends, in either direction.
    let mut o = net::options(&req, id).metadata("vox-io-bot"); // not a person: its music can be hushed apart from soundboards
    if let Some(c) = channel { o = o.channel_id(ChannelId(c)); } if let Some(w) = password.filter(|w| !w.is_empty()) { o = o.channel_password(w); }
    let mut want = channel;
    let fail = |e: &tsclientlib::Error| { let (code, detail) = err_code(e); json!({ "state": "off", "code": code, "detail": detail }) };
    let mut con = match o.connect() { Ok(c) => c, Err(e) => { emit("music", fail(&e)); return; } };
    let mut enc = opus(Channels::Stereo, Application::Audio, 128_000);
    let _ = enc.set_complexity(8);
    let mut up = false;
    let mut sent = false;
    let mut beat = tokio::time::interval(Duration::from_millis(20));
    let mut n = 0u32;
    let mut buf = [0u8; 480];
    let mut end = json!({ "state": "off" });
    // Its picture. Vox I/O draws the same one by itself; this is for everybody else, and a server that refuses it is left in peace.
    let (ftx, mut frx) = mpsc::unbounded_channel();
    let (mut faces, face, quiet) = (Faces::blind(ftx), Mine { face: include_bytes!("../model/bot.png").to_vec(), gone: vec![] }, Arc::new(|_: &str, _: serde_json::Value| ()) as Emit);
    let mut pics = tokio::time::interval(Duration::from_secs(1));
    let (wtx, mut wrx) = mpsc::unbounded_channel::<(String, Option<PathBuf>, Who)>();
    let (mut breath, mut looking) = (Breath { left: 4.0, at: Instant::now() }, 0);
    let mut tell = move |con: &mut tsclientlib::Connection, t: &str| if breath.take() { if let Ok(s) = con.get_state() { let m = s.send_message(MessageTarget::Channel, t); let _ = m.send(con); } };
    loop {
        tokio::select! {
            ev = net::next(&mut con) => match ev {
                None => break,
                Some(Err(e)) => { end = fail(&e); break; }
                Some(Ok(StreamItem::BookEvents(evs))) => {
                    if !up { up = true; }
                    if let Some(at) = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client).map(|c| c.channel.0)) {
                        let there = want.is_none_or(|w| w == at); if !woken { woken = true; p.wake(); if !there { p.hold(); } } else if there { p.arrived(); }
                    }
                    p.dirty = true;
                    for e in evs {
                        if let Event::Message { target: MessageTarget::Channel, invoker, message } = e {
                            let Ok(s) = con.get_state() else { continue };
                            if invoker.id == s.own_client { continue; }
                            // Another bot must not talk to this one for ever.
                            let Some(uid) = invoker.uid.as_ref().map(|u| u.to_string()) else { continue }; if s.clients.get(&invoker.id).is_some_and(|c| c.metadata == "vox-io-bot") { continue; }
                            let here = s.clients.get(&s.own_client).map(|c| c.channel); let ears = s.clients.values().filter(|c| Some(c.channel) == here && c.id != s.own_client && !c.output_muted && c.metadata != "vox-io-bot" && matches!(c.client_type, tsclientlib::ClientType::Normal)).filter_map(|c| c.uid.as_ref().map(|u| u.to_string())).collect::<Vec<_>>();
                            let who = Who { owner: !p.rules.owner.is_empty() && uid == p.rules.owner, uid, name: invoker.name.clone() };
                            match p.chat(&message, &who, &ears) {
                                Say::Nothing => {}
                                Say::Text(t) => tell(&mut con, &t),
                                // Reading a large folder takes a while, and the music goes on meanwhile.
                                Say::Find(words) => if let (Some(dir), true) = (p.rules.folder.clone(), looking < 3) { looking += 1; let tx = wtx.clone(); std::thread::spawn(move || { let f = search(&dir, &words); let _ = tx.send((words, f, who)); }); },
                            }
                        }
                    }
                }
                Some(Ok(StreamItem::DisconnectedTemporarily(_))) => { up = false; p.dirty = true; faces.lost(); }
                Some(Ok(StreamItem::FileUpload(h, f))) => faces.upload(h, f),
                Some(Ok(StreamItem::FiletransferFailed(h, e))) => faces.failed(h, &e, &quiet),
                Some(Ok(StreamItem::MessageResult(h, Err(e)))) => if !faces.answer(h, &format!("{:?}", e.error), &quiet) { emit("error", json!({ "code": format!("{:?}", e.error), "detail": e.to_string() })) },
                Some(Ok(_)) => {}
            },
            c = rx.recv() => match c {
                None | Some(MusicCmd::Quit) => { if woken { keep.put(me, p.kept()); } net::say_goodbye(&mut con).await; break; }
                Some(MusicCmd::Come { channel, password }) => { want = Some(channel); let _ = net::move_to(&mut con, ChannelId(channel), &password); }
                Some(c) => p.order(c),
            },
            Some((words, file, who)) = wrx.recv() => { looking -= 1; let t = p.found(&words, file, &who); tell(&mut con, &t); }
            Some(d) = frx.recv() => faces.done(d, &mut con, &quiet),
            _ = pics.tick() => if up { faces.tick(&mut con, &face, &quiet) },
            _ = beat.tick() => {
                n = n.wrapping_add(1);
                if up {
                    match p.frame() {
                        Some(f) => if let Ok(l) = enc.encode_float(&f, &mut buf[..]) {
                            sent = true;
                            let _ = con.send_audio(OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusMusic, data: &buf[..l] }));
                        },
                        None => if sent { sent = false; let _ = con.send_audio(OutAudio::new(&AudioData::C2S { id: 0, codec: CodecType::OpusMusic, data: &[] })); }
                    }
                }
                if let Some(e) = p.error.take() { if std::mem::take(&mut p.theirs) { let t = format!("✕ {}", tidy(e.split('\n').next().unwrap_or(""))); tell(&mut con, &t); } emit("error", json!({ "code": "Track", "detail": e })); }
                if p.dirty || (n % 25 == 0 && p.playing) {
                    if woken { if p.dirty { keep.put(me, p.kept()); } else { keep.at(me, p.pos, n % 500 == 0); } }
                    p.dirty = false;
                    let ch = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client).map(|c| c.channel.0));
                    emit("music", p.view(if up { "on" } else { "connecting" }, ch));
                }
            }
        }
    }
    if woken { keep.put(me, p.kept()); }
    emit("music", end);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wav(name: &str, secs: f32) -> String {
        let p = std::env::temp_dir().join(name);
        let x: Vec<f32> = (0..(secs * 48000.0) as usize).flat_map(|i| { let v = (i as f32 * 0.03).sin() * 0.5; [v, v] }).collect();
        crate::decode::write_wav(&p, &x, 2).unwrap();
        p.to_str().unwrap().into()
    }
    fn pull(p: &mut Player, want: usize) -> usize {
        let mut got = 0;
        for _ in 0..3000 { if p.frame().is_some() { got += 1; if got == want { break; } } else { std::thread::sleep(Duration::from_millis(1)); if p.cur.is_none() { break; } } }
        got
    }
    #[test]
    fn a_link_keeps_its_password_to_itself() {
        for (l, t) in [("http://a.example/b/live.mp3", "a.example/live.mp3"), ("http://user:secret@a.example:8000/live", "a.example:8000/live"), ("https://a.example/secret/x.mp3?key=secret#secret", "a.example/x.mp3"), ("http://a.example/", "a.example"), ("http://user:se@cret@a.example?key=secret", "a.example"), ("http://a.example/me@home.mp3", "a.example/me@home.mp3"), ("http://a.example/?u=http://x/secret", "a.example")] { assert_eq!(title(l), t); }
    }
    #[test]
    fn queue_plays_through_and_skips_broken() {
        let mut p = Player::new(1.0);
        p.apply(MusicCmd::Add { items: vec![wav("hs_a.wav", 0.5), "/nope/x.mp3".into(), wav("hs_b.wav", 0.3)] });
        assert_eq!(pull(&mut p, 9999), 25 + 15);
        assert!(p.error.as_deref().unwrap().starts_with("x\n"));
        assert!(p.cur.is_none() && !p.playing);
    }
    #[test]
    fn repeat_of_only_broken_tracks_stops() {
        let mut p = Player::new(1.0);
        p.repeat = true;
        p.apply(MusicCmd::Add { items: vec!["/nope/a.mp3".into(), "/nope/b.mp3".into()] });
        assert_eq!(pull(&mut p, 5), 0);
        assert!(p.cur.is_none());
    }
    #[test]
    fn it_goes_on_where_it_was() {
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![wav("hs_k.wav", 1.0), wav("hs_l.wav", 4.0)] }); p.apply(MusicCmd::Repeat { on: true }); p.apply(MusicCmd::Jump { index: 1 });
        assert_eq!(pull(&mut p, 100), 100); let k = p.kept(); assert!((k.pos - 2.0).abs() < 0.01 && k.playing && k.cur == Some(1));
        let back = |k: &Kept| { let mut p = Player::new(1.0); p.recall(k.clone()); assert!(p.cur.is_none() && p.queue.len() == 2); p.wake(); p };
        let mut q = back(&k); assert!(q.repeat && q.cur == Some(1)); q.repeat = false; let n = pull(&mut q, 9999); assert!((98..=102).contains(&n), "{n}");
        // Paused stays paused, and what was over stays over.
        let mut q = back(&Kept { playing: false, ..k.clone() }); assert!(q.cur == Some(1) && !q.playing && q.frame().is_none()); q.apply(MusicCmd::Toggle); assert_eq!(pull(&mut q, 5), 5);
        assert!(back(&Kept { cur: None, ..k.clone() }).cur.is_none() && back(&Kept { cur: Some(7), ..k.clone() }).cur.is_none());
        // Past the end, or with a place that is none, it begins anew.
        for pos in [99.0, f32::NAN, -3.0] { let mut q = back(&Kept { pos, repeat: false, ..k.clone() }); assert_eq!(pull(&mut q, 9999), 200, "{pos}"); }
        // A song that was added before the bot was there comes first.
        let mut q = Player::new(1.0); q.recall(k); q.apply(MusicCmd::Add { items: vec![wav("hs_m.wav", 1.0)] }); q.wake(); assert_eq!((q.cur, q.queue.len()), (Some(2), 3));
    }
    #[test]
    fn a_song_is_wound() {
        let mut p = Player::new(1.0); p.apply(MusicCmd::Seek { pos: 3.0 }); assert!(p.cur.is_none());
        p.apply(MusicCmd::Add { items: vec![wav("hs_seek.wav", 10.0), wav("hs_seek2.wav", 1.0)] }); p.apply(MusicCmd::Seek { pos: 3.0 }); assert!(p.pos == 0.0, "not open yet"); pull(&mut p, 5); p.votes.insert("a".into());
        let near = |p: &Player, t: f32| (p.pos - t).abs() < 0.06;
        p.apply(MusicCmd::Seek { pos: 6.0 }); assert!(near(&p, 6.0) && p.dur == Some(10.0) && p.votes.len() == 1); pull(&mut p, 50); assert!(near(&p, 7.0), "{}", p.pos);
        p.apply(MusicCmd::Wind { by: -5.0 }); p.apply(MusicCmd::Wind { by: 1.0 }); pull(&mut p, 1); assert!(near(&p, 3.02), "{}", p.pos); // twice at once
        p.apply(MusicCmd::Toggle); p.apply(MusicCmd::Seek { pos: 8.0 }); assert!(!p.playing && near(&p, 8.0) && p.frame().is_none()); p.apply(MusicCmd::Toggle); pull(&mut p, 1); assert!(near(&p, 8.02), "{}", p.pos);
        p.apply(MusicCmd::Wind { by: -99.0 }); pull(&mut p, 1); assert!(near(&p, 0.02)); p.apply(MusicCmd::Seek { pos: f32::NAN }); assert!(near(&p, 0.02));
        for (t, at) in [("!seek 0:07", 7.0), ("!seek -۲", 5.0), ("!seek +1", 6.0), ("!seek 4", 4.0)] { assert_eq!(p.chat(t, &who("me"), &ears(3)), Say::Nothing); assert!(near(&p, at), "{t} {}", p.pos); pull(&mut p, 1); p.pos = at; }
        for t in ["!seek", "!seek x", "!seek 1:", "!seek 99999999999999999999", "!seek 1:1:1:1", "!seek +"] { assert!(said(p.chat(t, &who("a"), &ears(3))).starts_with("Where")); }
        pull(&mut p, 1); assert!(said(p.chat("!seek 9", &who("a"), &ears(3))).starts_with("Only who") && p.pos < 5.0); assert_eq!(p.chat("!seek 1", &who("a"), &ears(3)), Say::Nothing); assert!(near(&p, 1.0)); pull(&mut p, 1); assert_eq!(p.chat("!seek 5", &who("a"), &ears(2)), Say::Nothing); pull(&mut p, 1);
        p.apply(MusicCmd::Seek { pos: 99.0 }); assert_eq!((pull(&mut p, 35), p.cur), (35, Some(1))); // the last half second, then the next one
    }
    /// A file that says it is longer than it is (half downloaded): past its end it is over, it does not begin again.
    #[test]
    fn a_length_that_is_not_true() {
        let f = wav("hs_cut.wav", 10.0); let b = std::fs::read(&f).unwrap(); std::fs::write(&f, &b[..b.len() / 2]).unwrap();
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![f, wav("hs_cut2.wav", 1.0)] }); pull(&mut p, 1); assert_eq!(p.dur, Some(10.0)); p.apply(MusicCmd::Seek { pos: 3.0 }); pull(&mut p, 1); assert!(p.pos > 2.9 && p.cur == Some(0)); p.apply(MusicCmd::Seek { pos: 8.0 }); pull(&mut p, 1); assert_eq!(p.cur, Some(1));
    }
    /// It comes back paused: the place and the length are known, it can be wound, and going away again does not lose the place.
    #[test]
    fn paused_from_the_last_time_it_can_be_wound() {
        let mut p = Player::new(1.0); p.recall(Kept { queue: vec![Song { loc: wav("hs_pz.wav", 10.0), ..Default::default() }], cur: Some(0), pos: 4.0, playing: false, repeat: false }); p.wake(); assert_eq!(p.kept().pos, 4.0);
        for _ in 0..500 { p.frame(); if p.dur.is_some() { break; } std::thread::sleep(Duration::from_millis(2)); } assert!(p.dur == Some(10.0) && (p.pos - 4.0).abs() < 0.06 && !p.playing);
        p.apply(MusicCmd::Wind { by: 3.0 }); p.apply(MusicCmd::Toggle); pull(&mut p, 1); assert!((p.pos - 7.02).abs() < 0.06, "{}", p.pos);
        let mut p = Player::new(1.0); p.recall(Kept { queue: vec![Song { loc: "/nope/x.mp3".into(), ..Default::default() }], cur: Some(0), pos: 4.0, playing: false, repeat: false }); p.wake(); std::thread::sleep(Duration::from_millis(100)); assert!(p.frame().is_none() && p.cur == Some(0) && p.error.is_none()); p.apply(MusicCmd::Toggle); p.frame(); assert!(p.error.is_some() && p.cur.is_none());
    }
    /// A link cannot be asked for from the middle, so it is read up to there.
    #[test]
    fn a_link_is_wound() {
        let f = std::fs::read(wav("hs_link.wav", 150.0)).unwrap(); let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = l.local_addr().unwrap();
        std::thread::spawn(move || for s in l.incoming() { use std::io::{Read, Write}; let mut s = s.unwrap(); let _ = s.read(&mut [0; 1024]); let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\n\r\n", f.len()).as_bytes()); let _ = s.write_all(&f); });
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![format!("http://{a}/a.wav")] }); pull(&mut p, 3); for t in [140.0, 2.0] { /* 140 s are 27 MB */ p.apply(MusicCmd::Seek { pos: t }); assert_eq!(pull(&mut p, 1), 1); assert!((p.pos - t).abs() < 0.06, "{} {t}", p.pos); }
    }
    /// A server that lets go in the middle is asked again, and nothing is heard twice or left out.
    #[test]
    fn a_link_that_breaks_off_goes_on() {
        let x: Vec<f32> = (0..48000 * 6).flat_map(|i| [i as f32 / 600000.0; 2]).collect(); let p = std::env::temp_dir().join("hs_broke.wav"); crate::decode::write_wav(&p, &x, 2).unwrap(); let f = std::fs::read(&p).unwrap(); // louder and louder, so every place is known
        let serve = |head: String, cut: [usize; 3], f: Vec<u8>| { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = l.local_addr().unwrap(); std::thread::spawn(move || for (n, s) in l.incoming().enumerate() { use std::io::{Read, Write}; let mut s = s.unwrap(); let _ = s.read(&mut [0; 1024]); let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\n{head}\r\n").as_bytes()); let _ = s.write_all(&f[..cut[n.min(2)]]); }); format!("http://{a}/a.wav") };
        let all = f.len(); let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![serve(format!("Content-Length: {all}\r\n"), [all / 3, all / 2, all], f.clone())] });
        let mut got = vec![]; for _ in 0..9000 { if let Some(f) = p.frame() { got.push(f[0]); } else { std::thread::sleep(Duration::from_millis(1)); if p.cur.is_none() { break; } } }
        assert!(p.error.is_none(), "{:?}", p.error); assert!((299..=301).contains(&got.len()), "{}", got.len()); for w in got.windows(2) { assert!((w[1] - w[0] - 0.0016).abs() < 0.0006, "{w:?}"); }
        // A radio has no length and no end: it is asked for again and goes on with what it sends then.
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![serve("icy-name: x\r\n".into(), [44 + 192000, 44 + 192000, 44 + 192000], f)] }); assert_eq!(pull(&mut p, 95), 95); assert_eq!((p.cur, pull(&mut p, 5)), (Some(0), 5));
    }
    /// Neither a size nor a length, as many sites send a song: it is no radio, so it goes on where it was, or ends there.
    #[test]
    fn a_song_without_a_size_never_starts_over() {
        let mut f = vec![0u8; 417]; f[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]); let song = f.repeat(500); // 13 s of silence
        let serve = |cut: [usize; 2]| { let (l, song) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), song.clone()); let a = l.local_addr().unwrap(); std::thread::spawn(move || for (n, s) in l.incoming().enumerate() { use std::io::{Read, Write}; let mut s = s.unwrap(); let _ = s.read(&mut [0; 1024]); let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nTransfer-Encoding: chunked\r\n\r\n"); let to = cut[n.min(1)]; for c in song[..to].chunks(4096) { let _ = s.write_all(format!("{:x}\r\n", c.len()).as_bytes()); let _ = s.write_all(c); let _ = s.write_all(b"\r\n"); } if to == song.len() { let _ = s.write_all(b"0\r\n\r\n"); } }); format!("http://{a}/a.mp3") };
        let all = song.len(); for (cut, secs) in [([all, all], 13.06), ([all / 5 * 4, all], 13.06), ([all / 5 * 4; 2], 10.45)] { // the last one is always cut there, after more than 10 s
            let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![serve(cut)] }); let mut n = 0; for _ in 0..9000 { if p.frame().is_some() { n += 1; } else { std::thread::sleep(Duration::from_millis(1)); if p.cur.is_none() { break; } } }
            assert!(p.cur.is_none() && p.error.is_none(), "{cut:?} {n} {:?}", p.error); assert!((n as f32 * 0.02 - secs).abs() < 0.2, "{cut:?} {n}");
        }
    }
    #[test]
    fn it_waits_until_it_is_where_it_was_called() {
        let k = Kept { queue: vec![Song { loc: wav("hs_hold.wav", 3.0), ..Default::default() }], cur: Some(0), pos: 0.0, playing: true, repeat: false };
        let at = |k: &Kept| { let mut p = Player::new(1.0); p.recall(k.clone()); p.wake(); p.hold(); assert!(!p.playing && p.frame().is_none()); p };
        let mut p = at(&k); assert!(p.kept().playing); p.arrived(); assert_eq!(pull(&mut p, 5), 5); p.apply(MusicCmd::Toggle); p.arrived(); assert!(!p.playing);
        let mut p = at(&k); p.apply(MusicCmd::Toggle); assert!(p.playing); p.apply(MusicCmd::Toggle); p.arrived(); assert!(!p.playing); // the owner decided meanwhile
        let mut p = at(&Kept { playing: false, ..k }); p.arrived(); assert!(!p.playing); let mut p = Player::new(1.0); p.hold(); p.arrived(); assert!(!p.playing);
    }
    #[test]
    fn taking_the_song_away_that_is_on() {
        let l = || vec![wav("hs_r1.wav", 1.0), wav("hs_r2.wav", 1.0), wav("hs_r3.wav", 1.0)]; let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: l() }); p.apply(MusicCmd::Toggle);
        p.apply(MusicCmd::Remove { index: 0 }); assert!(p.cur == Some(0) && !p.playing && p.frame().is_none()); p.apply(MusicCmd::Toggle); assert_eq!(pull(&mut p, 5), 5);
        p.apply(MusicCmd::Remove { index: 0 }); assert!(p.cur == Some(0) && p.playing); p.apply(MusicCmd::Remove { index: 0 }); assert!(p.cur.is_none() && !p.playing);
        let mut p = Player::new(1.0); p.repeat = true; p.apply(MusicCmd::Add { items: l() }); p.apply(MusicCmd::Jump { index: 2 }); p.apply(MusicCmd::Remove { index: 2 }); assert!(p.cur == Some(0) && p.playing);
    }
    #[test]
    fn a_program_is_waited_for_only_if_it_was_playing() {
        let app = |n: &str| Song { loc: format!("app:4294967295:{n}"), ..Default::default() }; let mut p = Player::new(1.0);
        p.recall(Kept { queue: vec![app("Spotify"), app("Chrome")], cur: Some(0), playing: true, ..Default::default() }); p.wake();
        for _ in 0..30 { assert!(p.frame().is_none()); std::thread::sleep(Duration::from_millis(2)); } assert!(p.cur == Some(0) && p.playing && p.error.is_none());
        // Its turn alone, or a word in the chat, does not bring back a program of an earlier day.
        assert!(p.waiting && p.view("on", None)["waiting"] == true); p.apply(MusicCmd::Next); assert!(p.cur.is_none()); p.chat("!play", &who("a"), &[]); assert_ne!(p.cur, Some(1)); p.order(MusicCmd::Jump { index: 0 }); assert!(p.cur == Some(0) && p.queue[1].ask);
        let mut q = Player::new(1.0); q.recall(Kept { queue: vec![app("Chrome")], cur: Some(0), playing: false, ..Default::default() }); q.wake(); assert!(q.cur.is_none()); q.chat("!resume", &who("a"), &[]); assert!(q.cur.is_none()); q.order(MusicCmd::Toggle); assert_eq!(q.cur, Some(0));
        p.order(MusicCmd::Next); assert_eq!(pull(&mut p, 1), 0); assert!(p.cur.is_none() && p.error.take().unwrap().starts_with("Chrome"));
        p.apply(MusicCmd::Listen { pid: 5, name: "Spotify".into() }); assert!(p.queue.len() == 2 && p.cur == Some(0) && p.queue[0].loc == "app:5:Spotify"); p.apply(MusicCmd::Listen { pid: 6, name: "VLC".into() }); assert_eq!((p.queue.len(), p.cur), (3, Some(2)));
    }
    /// The owner paused a program, went on, or the queue is over: nobody else gets it to sound again, but the owner does, in the window and in the chat.
    #[test]
    fn a_program_that_was_left_stays_silent() {
        let song = || MusicCmd::Add { items: vec![wav("hs_app.wav", 0.2)] }; let new = |more: bool| { let mut p = Player::new(1.0); p.apply(MusicCmd::Listen { pid: 5, name: "Chrome".into() }); if more { p.apply(song()); } assert!(p.playing && p.cur == Some(0)); p };
        let (a, me) = (who("a"), who("me")); let silent = |p: &Player, t: &str| assert!(!(p.playing && p.cur == Some(0)), "{t}");
        for t in ["!resume", "!play", "!prev", "!skip"] { for held in [false, true] {
            for pos in [0.0, 9.0] { for more in [false, true] { let mut p = new(more); p.pos = pos; if held { p.hold(); } else { p.order(MusicCmd::Toggle); } p.chat(t, &a, &ears(2)); p.chat(t, &a, &ears(2)); silent(&p, t); } }
        } let mut p = new(true); p.order(MusicCmd::Next); assert_eq!(p.cur, Some(1)); p.chat(t, &a, &ears(2)); silent(&p, t); let mut p = new(false); p.order(MusicCmd::Next); assert!(p.cur.is_none()); p.chat(t, &a, &ears(2)); silent(&p, t); }
        // The queue goes round, whoever wanted that and whenever.
        for early in [false, true] { let mut p = new(true); if early { p.chat("!loop", &a, &ears(2)); } p.order(MusicCmd::Next); if !early { p.chat("!loop", &a, &ears(2)); } assert_eq!(pull(&mut p, 25), 25); assert!(p.repeat && p.cur == Some(1)); p.order(MusicCmd::Next); assert!(p.cur == Some(0) && p.playing); }
        let mut p = new(false); assert_eq!((p.chat("!play", &a, &ears(2)), p.playing), (Say::Nothing, true)); p.order(MusicCmd::Toggle); assert!(said(p.chat("!resume", &a, &ears(2))).starts_with("Only the one")); p.order(MusicCmd::Toggle); assert!(p.playing && !p.queue[0].ask);
        for t in ["!resume", "!play"] { p.chat("!pause", &a, &ears(2)); p.chat("!np", &a, &ears(2)); assert!(!p.playing); p.chat(t, &me, &ears(2)); assert!(p.playing && p.cur == Some(0)); }
        let mut p = new(true); p.order(MusicCmd::Next); p.chat("!prev", &me, &ears(2)); assert!(p.playing && p.cur == Some(0)); p.hold(); p.chat("!np", &a, &ears(2)); p.arrived(); assert!(p.playing);
    }
    #[test]
    fn many_missing_files_are_not_told_one_by_one() {
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: (0..20).map(|i| format!("/nope/{i}.mp3")).collect() }); let mut told = 0;
        for _ in 0..3000 { p.frame(); told += p.error.take().is_some() as u32; if p.cur.is_none() { break; } std::thread::sleep(Duration::from_millis(1)); } assert!(told == 3 && p.cur.is_none() && p.queue.len() == 20);
    }
    fn who(n: &str) -> Who { Who { uid: n.into(), name: n.into(), owner: n == "me" } }
    fn ears(n: usize) -> Vec<String> { ["a", "b", "c", "d", "e", "f", "g", "h", "i"][..n].iter().map(|s| s.to_string()).collect() }
    fn said(s: Say) -> String { match s { Say::Text(t) => t, s => format!("{s:?}") } }
    #[test]
    fn chat_controls() {
        let mut p = Player::new(1.0); let me = who("me");
        p.apply(MusicCmd::Add { items: vec![wav("hs_c.wav", 2.0), wav("hs_d.wav", 2.0)] });
        assert!(said(p.chat("!np", &me, &ears(2))).starts_with("♪ hs_c · 0:00"));
        p.chat("!skip", &me, &ears(9)); assert_eq!(p.cur, Some(1));
        p.chat("!vol ۴۰٪", &me, &ears(2)); assert!((p.volume - 0.4).abs() < 1e-6);
        p.chat("!pause", &me, &ears(2)); assert!(!p.playing);
        p.chat("!play", &me, &ears(2)); assert!(p.playing && p.cur == Some(1));
        assert_eq!(p.chat("hello !skip", &me, &ears(2)), Say::Nothing);
    }
    #[test]
    fn what_others_may_add() {
        let mut p = Player::new(1.0); let (a, b) = (who("a"), who("b")); p.apply(MusicCmd::Add { items: vec![wav("hs_e.wav", 2.0)] });
        assert!(said(p.chat("!play http://x.example/a.mp3", &a, &ears(2))).starts_with("Only the one") && p.queue.len() == 1);
        p.apply(MusicCmd::Rules { songs: true, links: false, folder: String::new(), owner: "me".into(), fa: false });
        assert!(said(p.chat("!play http://x.example/a.mp3", &a, &ears(2))).starts_with("Links are") && p.queue.len() == 1);
        p.chat("!play [URL]http://x.example/a.mp3[/URL]", &who("me"), &ears(2)); assert!(p.queue[1].loc == "http://x.example/a.mp3" && p.queue[1].care && p.queue[1].by.is_empty());
        assert!(said(p.chat("!play https://www.youtube.com/watch?v=1", &who("me"), &ears(2))).starts_with("That site"));
        assert!(said(p.chat("!play C:\\Windows\\win.ini", &a, &ears(2))).starts_with("I have no folder"));
        for _ in 0..EACH { assert!(said(p.chat("!play HS e", &a, &ears(2))).starts_with("+ hs_e")); } assert!(said(p.chat("!play hs_e", &a, &ears(2))).starts_with("You have 5"));
        assert!(said(p.chat("!remove 2", &b, &ears(2))).starts_with("That one")); assert_eq!(said(p.chat("!remove 2", &a, &ears(2))), "− hs_e"); p.chat("!clear", &a, &ears(2)); assert_eq!((p.queue.len(), p.cur), (2, Some(0)));
    }
    #[test]
    fn the_next_song_needs_enough_of_them() {
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: (0..3).map(|_| wav("hs_f.wav", 2.0)).collect() });
        assert_eq!(said(p.chat("!skip", &who("a"), &ears(5))), "⏭ 1 of 3: others write !skip, too"); p.chat("!skip", &who("a"), &ears(5)); p.chat("!skip", &who("b"), &ears(5)); assert_eq!(p.cur, Some(0)); p.chat("!skip", &who("c"), &ears(5)); assert_eq!(p.cur, Some(1));
        p.chat("!skip", &who("a"), &ears(5)); assert_eq!(p.cur, Some(1)); p.chat("!skip", &who("a"), &ears(2)); assert_eq!(p.cur, Some(2)); // two listeners: one is enough
    }
    #[test]
    fn songs_are_found_by_their_names() {
        let d = std::env::temp_dir().join(format!("voxio-songs-{}", std::process::id())); std::fs::create_dir_all(d.join("in")).unwrap();
        for f in ["in/Ali - Khoone (live).mp3", "in/Ali - Khoone.MP3", "علي ياور.ogg", "notes ali.txt"] { std::fs::write(d.join(f), "x").unwrap(); }
        assert!(search(&d, "khoone ALI").unwrap().ends_with("Ali - Khoone.MP3") && search(&d, "علی یاور").is_some() && search(&d, "notes").is_none() && search(&d, "../ali khoone x").is_none() && search(&d, " . ").is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn shuffling_leaves_what_plays() {
        let mut p = Player::new(1.0); p.queue = (0..20).map(|i| Song { loc: i.to_string(), ..Default::default() }).collect(); p.cur = Some(4); let was = p.queue.clone(); p.apply(MusicCmd::Shuffle);
        assert!(p.queue[..5] == was[..5] && p.queue != was); let mut l: Vec<_> = p.queue.iter().map(|s| s.loc.parse::<i32>().unwrap()).collect(); l.sort(); assert_eq!(l, (0..20).collect::<Vec<_>>());
    }
    #[test]
    fn a_full_queue_keeps_what_repeats() {
        let mut p = Player::new(1.0); p.queue = (0..ALL + 50).map(|i| Song { loc: format!("/nope/{i}.mp3"), ..Default::default() }).collect(); p.cur = Some(220);
        p.apply(MusicCmd::Rules { songs: true, links: false, folder: "/nope".into(), owner: "me".into(), fa: false }); let a = who("a");
        p.chat("!play https://www.youtube.com/watch?v=1", &a, &ears(2)); p.found("x", None, &a); assert_eq!((p.queue.len(), p.cur), (ALL + 50, Some(220))); // refused: nothing goes
        p.repeat = true; assert!(p.found("x", Some("/nope/x.mp3".into()), &a).starts_with("The queue is full") && p.queue.len() == ALL + 50);
        p.repeat = false; p.found("x", Some("/nope/x.mp3".into()), &a); assert_eq!((p.queue.len(), p.cur, title(&p.queue[169].loc)), (ALL, Some(169), "220".into()));
    }
    #[test]
    fn songs_without_a_sound_do_not_go_round_for_ever() {
        let f = wav("hs_empty.wav", 0.0); let mut p = Player::new(1.0); p.repeat = true; p.apply(MusicCmd::Add { items: vec![f] }); assert_eq!(pull(&mut p, 5), 0); assert!(p.cur.is_none() && p.error.is_some());
    }
    #[test]
    fn who_left_has_no_vote() {
        let mut p = Player::new(1.0); p.apply(MusicCmd::Add { items: vec![wav("hs_v.wav", 2.0), wav("hs_w.wav", 2.0)] }); let here = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for v in ["a", "b"] { p.chat("!skip", &who(v), &here(&["a", "b", "c", "d", "e", "f"])); } p.chat("!skip", &who("c"), &here(&["c", "d", "e", "f"])); assert_eq!(p.cur, Some(0)); p.chat("!skip", &who("d"), &here(&["c", "d", "e", "f"])); assert_eq!(p.cur, Some(1));
    }
}
