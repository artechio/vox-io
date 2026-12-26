//! The music bot: a second, separate client that sits in a channel and plays a queue.
use crate::{apps, audio::opus, decode::{is_url, Source}, dsp::soft_clip, face::{Faces, Mine}, net::{self, err_code, ConnectReq}, Emit};
use audiopus::{Application, Channels};
use serde::Deserialize;
use serde_json::json;
use std::path::Path;
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{sync_channel, Receiver, TryRecvError, TrySendError}, Arc};
use std::time::Duration;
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
    Come { channel: u64, #[serde(default)] password: String },
    #[serde(skip)] Quit,
}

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

fn decode(loc: String, stop: Arc<AtomicBool>) -> Receiver<Msg> {
    if let Some((pid, _)) = apps::parse(&loc) { return listen(pid, stop); }
    let (tx, rx) = sync_channel(75); // 1.5 s ahead
    std::thread::spawn(move || {
        let mut s = match Source::open(&loc) { Ok(s) => s, Err(e) => { let _ = tx.send(Msg::Fail(e.to_string())); return; } };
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

pub struct Player {
    pub queue: Vec<String>,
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
    pub error: Option<String>,
}

impl Player {
    pub fn new(volume: f32) -> Self {
        Self { queue: vec![], cur: None, playing: false, repeat: false, volume, pos: 0.0, dur: None, rx: None, stop: Default::default(), fails: 0, still: 0, dirty: true, error: None }
    }
    pub fn start(&mut self, i: usize) {
        self.stop.store(true, Relaxed);
        self.rx = None; self.still = 0; self.pos = 0.0; self.dur = None; self.dirty = true;
        if i >= self.queue.len() { self.cur = None; self.playing = false; return; }
        self.stop = Default::default();
        self.rx = Some(decode(self.queue[i].clone(), self.stop.clone()));
        self.cur = Some(i); self.playing = true;
    }
    pub fn skip(&mut self) {
        let n = self.cur.map_or(0, |c| c + 1);
        if n >= self.queue.len() && self.repeat && self.fails < self.queue.len() { self.start(0) } else { self.start(n) }
    }
    pub fn apply(&mut self, c: MusicCmd) {
        self.dirty = true;
        match c {
            MusicCmd::Add { items } => { let n = self.queue.len(); self.queue.extend(items); if self.cur.is_none() { self.start(n); } }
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
            MusicCmd::Come { .. } | MusicCmd::Quit => {}
        }
    }
    /// The next 20 ms, if there is something to play.
    pub fn frame(&mut self) -> Option<Vec<f32>> {
        if !self.playing { return None; }
        self.still += 1;
        loop {
            match self.rx.as_ref()?.try_recv() {
                Ok(Msg::Meta(d)) => { self.dur = d; self.dirty = true; }
                Ok(Msg::Pcm(mut p)) => {
                    self.fails = 0; self.pos += 0.02;
                    if loud(&p) { self.still = 0; }
                    let g = self.volume * self.volume;
                    for v in p.iter_mut() { *v = soft_clip(*v * g); }
                    return Some(p);
                }
                Ok(Msg::Fail(e)) => { self.error = Some(format!("{}\n{e}", title(&self.queue[self.cur?]))); self.fails += 1; self.skip(); return None; }
                Ok(Msg::End) => { self.skip(); return None; }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => { self.skip(); return None; }
            }
        }
    }
    pub fn view(&self, state: &str, channel: Option<u64>) -> serde_json::Value {
        json!({ "state": state, "queue": self.queue.iter().map(|q| title(q)).collect::<Vec<_>>(), "cur": self.cur, "playing": self.playing, "live": self.cur.is_some_and(|c| apps::parse(&self.queue[c]).is_some()), "quiet": self.still > 150, "repeat": self.repeat,
            "volume": self.volume, "pos": self.pos, "dur": self.dur, "channel": channel.map(|c| c.to_string()) })
    }
    /// What people in the channel may do. Deliberately no way to add files or links from chat.
    pub fn chat(&mut self, text: &str) -> Option<String> {
        let mut w = text.trim().split_whitespace();
        match w.next()?.to_lowercase().as_str() {
            "!skip" | "!next" | "!بعدی" => { self.apply(MusicCmd::Next); None }
            "!prev" | "!قبلی" => { self.apply(MusicCmd::Prev); None }
            "!pause" | "!stop" | "!بسه" => { self.playing = false; self.dirty = true; None }
            "!play" | "!پخش" => { if !self.playing { self.apply(MusicCmd::Toggle); } None }
            "!vol" | "!صدا" => { let v: f32 = w.next()?.parse().ok()?; self.apply(MusicCmd::Volume { volume: v / 100.0 }); None }
            "!np" | "!چیه" => Some(self.cur.map(|c| title(&self.queue[c])).unwrap_or_else(|| "Nothing is playing / چیزی پخش نمی‌شه".into())),
            "!help" | "!کمک" => Some("!play  !pause  !skip  !prev  !vol 40  !np".into()),
            _ => None,
        }
    }
}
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
                            if let Some(r) = p.chat(&message) { let m = s.send_message(MessageTarget::Channel, &r); let _ = m.send(&mut con); }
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
                if let Some(e) = p.error.take() { emit("error", json!({ "code": "Track", "detail": e })); }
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
    #[test]
    fn chat_controls() {
        let mut p = Player::new(1.0);
        p.apply(MusicCmd::Add { items: vec![wav("hs_c.wav", 2.0), wav("hs_d.wav", 2.0)] });
        assert_eq!(p.chat("!np").unwrap(), "hs_c");
        p.chat("!skip"); assert_eq!(p.cur, Some(1));
        p.chat("!vol 40"); assert!((p.volume - 0.4).abs() < 1e-6);
        p.chat("!pause"); assert!(!p.playing);
        p.chat("!play"); assert!(p.playing && p.cur == Some(1));
        assert!(p.chat("!play http://evil").is_none() && p.queue.len() == 2);
    }
}
