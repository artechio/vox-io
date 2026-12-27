//! The music bot: a second, separate client that sits in a channel and plays a queue.
use crate::{apps, audio::opus, decode::{is_url, Source}, dsp::soft_clip, face::{Faces, Mine}, net::{self, err_code, ConnectReq}, Emit};
use audiopus::{Application, Channels};
use serde::Deserialize;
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
    Toggle, Next, Prev,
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song { pub loc: String, pub by: String, pub name: String, /** Named by somebody else, so it is opened with care. */ pub care: bool }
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

enum Msg { Meta(Option<f32>), Pcm(Vec<f32>), End, Fail(String) }

/// A running program instead of a file. It is live: when nobody takes the sound, it is dropped and not kept for later.
fn listen(pid: u32, stop: Arc<AtomicBool>) -> Receiver<Msg> {
    let (tx, rx) = sync_channel(8);
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Meta(None));
        let mut heard = false;
        tracing::warn!("program sound: listening");
        let r = apps::capture(pid, |f| !stop.load(Relaxed) && match f { Some(f) => { if !heard && loud(&f) { heard = true; tracing::warn!("program sound: first sound"); } !matches!(tx.try_send(Msg::Pcm(f)), Err(TrySendError::Disconnected(_))) } None => true });
        if let Err(e) = r { tracing::warn!("program sound: {e}"); let _ = tx.send(Msg::Fail(e.to_string())); }
    });
    rx
}

fn loud(f: &[f32]) -> bool { f.iter().any(|v| v.abs() > 1e-3) }

fn decode(loc: String, care: bool, stop: Arc<AtomicBool>) -> Receiver<Msg> {
    if let Some((pid, _)) = apps::parse(&loc) { return listen(pid, stop); }
    let (tx, rx) = sync_channel(75); // 1.5 s ahead
    std::thread::spawn(move || {
        let mut s = match Source::song(&loc, care, stop.clone()) { Ok(s) => s, Err(e) => { let _ = tx.send(Msg::Fail(e.to_string())); return; } };
        let _ = tx.send(Msg::Meta(s.duration));
        let mut b = Vec::new();
        loop {
            let more = s.next(&mut b);
            if !more && !b.is_empty() { let n = b.len().div_ceil(1920) * 1920; b.resize(n, 0.0); }
            let n = b.len() / 1920 * 1920;
            for c in b[..n].chunks(1920) { if stop.load(Relaxed) || tx.send(Msg::Pcm(c.to_vec())).is_err() { return; } }
            b.drain(..n);
            if !more { let _ = tx.send(Msg::End); return; }
        }
    });
    rx
}

pub fn title(loc: &str) -> String {
    if let Some((_, n)) = apps::parse(loc) { return n.into(); }
    if is_url(loc) { return loc.split("://").nth(1).unwrap_or(loc).trim_end_matches('/').to_string(); }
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
}

impl Player {
    pub fn new(volume: f32) -> Self {
        Self { queue: vec![], cur: None, playing: false, repeat: false, volume, pos: 0.0, dur: None, rx: None, stop: Default::default(), fails: 0, still: 0, dirty: true, error: None, theirs: false, votes: HashSet::new(), rules: Rules::default(), seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1 }
    }
    pub fn start(&mut self, i: usize) {
        self.stop.store(true, Relaxed);
        self.rx = None; self.still = 0; self.pos = 0.0; self.dur = None; self.dirty = true; self.votes.clear();
        if i >= self.queue.len() { self.cur = None; self.playing = false; return; }
        self.stop = Default::default();
        self.rx = Some(decode(self.queue[i].loc.clone(), self.queue[i].care, self.stop.clone()));
        self.cur = Some(i); self.playing = true;
    }
    pub fn skip(&mut self) {
        let n = self.cur.map_or(0, |c| c + 1);
        if n >= self.queue.len() && self.repeat && self.fails < self.queue.len() { self.start(0) } else { self.start(n) }
    }
    pub fn apply(&mut self, c: MusicCmd) {
        self.dirty = true;
        match c {
            MusicCmd::Add { items } => for loc in items { self.add(Song { loc, ..Default::default() }); }
            MusicCmd::Toggle => if self.cur.is_none() { self.start(0) } else { self.playing = !self.playing },
            MusicCmd::Next => { self.fails = 0; self.skip() }
            MusicCmd::Prev => { let c = self.cur.unwrap_or(0); self.start(if self.pos > 3.0 { c } else { c.saturating_sub(1) }) }
            MusicCmd::Jump { index } => { self.fails = 0; self.start(index) }
            MusicCmd::Remove { index } => if index < self.queue.len() {
                self.queue.remove(index);
                match self.cur { Some(c) if c == index => self.start(index), Some(c) if c > index => self.cur = Some(c - 1), _ => {} }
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
        if !self.playing { return None; }
        self.still += 1;
        loop {
            match self.rx.as_ref()?.try_recv() {
                Ok(Msg::Meta(d)) => { self.dur = d; self.dirty = true; }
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
    fn flop(&mut self, e: &str) { let Some(s) = self.cur.and_then(|c| self.queue.get(c)) else { return }; self.theirs = !s.by.is_empty() || s.care; self.error = Some(format!("{}\n{e}", title(&s.loc))); self.fails += 1; self.skip(); }
    pub fn view(&self, state: &str, channel: Option<u64>) -> serde_json::Value {
        json!({ "state": state, "queue": self.queue.iter().map(|q| title(&q.loc)).collect::<Vec<_>>(), "by": self.queue.iter().map(|q| &q.name).collect::<Vec<_>>(), "cur": self.cur, "playing": self.playing, "live": self.cur.is_some_and(|c| apps::parse(&self.queue[c].loc).is_some()), "quiet": self.still > 150, "repeat": self.repeat,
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
        self.add(Song { loc, by: if who.owner { String::new() } else { who.uid.clone() }, name: if who.owner { String::new() } else { tidy(&who.name) }, care });
        if idle { format!("▶ {}", tidy(&name)) } else { format!("+ {} ({})", tidy(&name), n + 1) }
    }
    /// What the search in the folder found; it may take a moment, so it comes back on its own.
    pub fn found(&mut self, words: &str, file: Option<PathBuf>, who: &Who) -> String {
        let Some(p) = file else { return format!("{} {}", self.t("Not found:", "پیدا نشد:"), tidy(words)) };
        match self.room(who) { Ok(()) => self.put(p.to_string_lossy().into_owned(), false, who), Err(e) => e }
    }
    /// What people in the channel may do. `ears`: those who listen. Files are only ever named, never given as a path; links are
    /// opened with care (`Source::stranger`), and those of others only when the owner allows it, since the address of this computer shows.
    pub fn chat(&mut self, text: &str, who: &Who, ears: &[String]) -> Say {
        let text = text.trim(); let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, "")); let rest = crate::music::bare(rest.trim());
        let number = |s: &str| s.chars().map(|c| match c { '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8), c => c }).collect::<String>().trim_end_matches(['%', '٪']).parse::<usize>().ok();
        let next = self.upcoming(); let own = who.owner || self.cur.is_some_and(|c| self.queue[c].by == who.uid);
        match word.to_lowercase().as_str() {
            "!play" | "!p" | "!add" | "!پخش" => {
                if rest.is_empty() { if !self.playing { self.apply(MusicCmd::Toggle); } return Say::Nothing; }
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
                if own || self.votes.len() >= need { self.apply(MusicCmd::Next); return Say::Nothing; }
                Say::Text(if self.rules.fa { format!("⏭ {} از {}؛ بقیه هم ‎!skip بنویسن", self.votes.len(), need) } else { format!("⏭ {} of {}: others write !skip, too", self.votes.len(), need) })
            }
            "!prev" | "!back" | "!قبلی" => { self.apply(MusicCmd::Prev); Say::Nothing }
            "!pause" | "!stop" | "!بسه" => { self.playing = false; self.dirty = true; Say::Nothing }
            "!resume" | "!ادامه" => { if !self.playing { self.apply(MusicCmd::Toggle); } Say::Nothing }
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
            "!help" | "!کمک" => Say::Text(self.t("♪ !play name or link · !skip · !queue · !np · !pause · !resume · !prev · !vol 40 · !remove 2 · !clear · !shuffle · !loop", "‎!play اسم یا لینک · ‎!skip بعدی · ‎!queue صف · ‎!np چی پخش می‌شه · ‎!pause · ‎!resume · ‎!prev قبلی · ‎!vol 40 · ‎!remove 2 · ‎!clear · ‎!shuffle قاطی · ‎!loop تکرار")),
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

pub async fn run(req: ConnectReq, id: Identity, channel: Option<u64>, volume: f32, emit: Emit, mut rx: mpsc::UnboundedReceiver<MusicCmd>) {
    let mut p = Player::new(volume);
    emit("music", p.view("connecting", None));
    // Not output-muted: the server drops everything a muted client sends, in either direction.
    let mut o = net::options(&req, id).metadata("vox-io-bot"); // not a person: its music can be hushed apart from soundboards
    if let Some(c) = channel { o = o.channel_id(ChannelId(c)); }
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
                None | Some(MusicCmd::Quit) => { net::say_goodbye(&mut con).await; break; }
                Some(MusicCmd::Come { channel, password }) => { let _ = net::move_to(&mut con, ChannelId(channel), &password); }
                Some(c) => p.apply(c),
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
                    p.dirty = false;
                    let ch = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client).map(|c| c.channel.0));
                    emit("music", p.view(if up { "on" } else { "connecting" }, ch));
                }
            }
        }
    }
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
