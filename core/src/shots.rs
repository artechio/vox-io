//! Pictures in the chat of a channel. The file goes into the file storage of that channel, as the official client does it, and a message with a
//! `ts3file` link follows, so those with another client get a link they can open. One transfer at a time.
use crate::{face, net::picture, Emit};
use serde_json::json;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedSender;
use tsclientlib::{messages::c2s, ChannelId, Connection, Error, FileDownloadResult, FileUploadResult, FiletransferHandle, MessageHandle, MessageTarget, OutCommandExt, TsError};

/// Larger ones are left to the official client.
pub const MAX: u64 = 5 << 20;
const WAIT: Duration = Duration::from_secs(60);
/// The largest one over a slow line.
const PUT: Duration = Duration::from_secs(150);
/// Numbers of our transfers: apart from those of faces (`0xFF00` and up) and of the server icon.
const FIRST: u16 = 0xF000;
const LAST: u16 = 0xFEFF;

pub enum Job { Put { no: u32, channel: u64, bytes: Vec<u8>, pass: String }, Get { key: String, channel: u64, path: String, pass: String } }
/// The transfer itself: it ends when nobody waits for it any more.
struct Task(tokio::task::AbortHandle);
impl Drop for Task { fn drop(&mut self) { self.0.abort(); } }
struct Now { task: Option<Task>, id: u16, msg: MessageHandle, at: Instant, job: Job, name: String, open: bool }
pub enum Done { Put(u16, bool), Get(u16, Result<String, &'static str>) }

/// The file is there, and the message with its link is on its way.
struct Told { msg: MessageHandle, no: u32, channel: u64, name: String, pass: String }

pub struct Shots { told: Vec<Told>, line: VecDeque<Job>, now: Option<Now>, next: u16, rest: Option<Instant>, tx: UnboundedSender<Done> }

/// The data URL of the page. Only a real picture of a sane size.
pub fn read(url: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let b = base64::engine::general_purpose::STANDARD.decode(url.split_once(";base64,").ok_or("not a picture")?.1).map_err(|e| e.to_string())?;
    if b.len() as u64 > MAX || !face::fits(&b) || picture(&b).is_none() { return Err("not a picture".into()); }
    Ok(b)
}
fn kind(b: &[u8]) -> &'static str { if b.starts_with(b"\x89PNG") { "png" } else if b.starts_with(b"GIF8") { "gif" } else { "jpg" } }
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Host and port of an address as the user writes it.
fn place(a: &str) -> (String, u16) {
    let a = a.trim(); let port = |p: &str| p.parse().ok();
    if let Some((h, r)) = a.strip_prefix('[').and_then(|r| r.split_once(']')) { return (h.into(), r.strip_prefix(':').and_then(port).unwrap_or(9987)); }
    match a.rsplit_once(':') { Some((h, p)) if !h.contains(':') => (h.into(), port(p).unwrap_or(9987)), _ => (a.into(), 9987) }
}
/// What everybody gets to see: the way the official client writes a file into the chat.
fn link(address: &str, uid: &str, channel: u64, name: &str, size: usize, at: i64) -> String {
    let (host, port) = place(address);
    format!("[URL=ts3file://{}?port={port}&serverUID={}&channel={channel}&path=%2F&filename={}&isDir=0&size={size}&fileDateTime={at}]{name}[/URL]", enc(&host), enc(uid), enc(name))
}

impl Shots {
    pub fn new(tx: UnboundedSender<Done>) -> Self { Self { told: vec![], line: VecDeque::new(), now: None, next: FIRST, rest: None, tx } }
    pub fn push(&mut self, j: Job, con: &mut Connection, emit: &Emit) { if self.line.len() > 60 { return fail(j, "full", emit); } if matches!(j, Job::Put { .. }) { self.line.push_front(j); } else { self.line.push_back(j); } self.go(con, emit); }
    /// The connection broke: nothing of it will arrive.
    pub fn lost(&mut self, emit: &Emit) { self.rest = None; if let Some(n) = self.now.take() { fail(n.job, "lost", emit); } for j in self.line.drain(..) { fail(j, "lost", emit); } for t in self.told.drain(..) { sent(t.no, Some("lost"), emit); } }
    pub fn tick(&mut self, con: &mut Connection, emit: &Emit) {
        if let Some(mut n) = self.now.take_if(|n| n.at.elapsed() > if n.open && matches!(n.job, Job::Put { .. }) { PUT } else { WAIT }) { n.task = None; undo(con, &n); fail(n.job, "timeout", emit); } self.go(con, emit);
    }
    fn go(&mut self, con: &mut Connection, emit: &Emit) {
        if self.now.is_some() || self.rest.is_some_and(|r| r.elapsed() < Duration::from_secs(8)) { return; } let Some(job) = self.line.pop_front() else { return };
        let id = self.next; self.next = if id >= LAST { FIRST } else { id + 1 };
        let hash = |p: &str| if p.is_empty() { String::new() } else { tsproto_types::crypto::encode_password(p.as_bytes()) };
        let (name, r) = match &job {
            Job::Put { bytes, channel, pass, .. } => {
                // The name tells nothing and cannot be guessed, since files of a channel are named by whoever sends them.
                let name = format!("voxio-{}.{}", &face::md5(&[&bytes[..], format!("{:?}", std::time::SystemTime::now()).as_bytes()].concat())[..16], kind(bytes));
                let r = c2s::OutInitUploadMessage::new(&mut std::iter::once(c2s::OutInitUploadPart { client_filetransfer_id: id, name: format!("/{name}").into(), channel_id: ChannelId(*channel), channel_password: hash(pass).into(), overwrite: false, resume: false, size: bytes.len() as u64, protocol: 1 })).send_with_result(con); (name, r)
            }
            Job::Get { channel, path, pass, .. } => (String::new(), c2s::OutInitDownloadMessage::new(&mut std::iter::once(c2s::OutInitDownloadPart { client_filetransfer_id: id, name: path.as_str().into(), channel_id: ChannelId(*channel), channel_password: hash(pass).into(), seek_position: 0, protocol: 1 })).send_with_result(con)),
        };
        match r { Ok(msg) => self.now = Some(Now { task: None, id, msg, at: Instant::now(), job, name, open: false }), Err(e) => { tracing::warn!("chat picture: {e}"); fail(job, "lost", emit); } }
    }
    fn mine(&mut self, id: u16) -> Option<&mut Now> { self.now.as_mut().filter(|n| n.id == id) }
    /// Gives the transfer back when it belongs to somebody else.
    pub fn upload(&mut self, id: FiletransferHandle, mut f: FileUploadResult) -> Option<FileUploadResult> {
        if !(FIRST..=LAST).contains(&id.0) { return Some(f); } let tx = self.tx.clone(); let n = self.mine(id.0)?; n.open = true; n.at = Instant::now();
        let Job::Put { bytes, .. } = &n.job else { return None }; let (bytes, id) = (bytes.clone(), id.0);
        let t = tokio::spawn(async move {
            // Written means only that the system has taken it. The server closes when it has everything (or says so, see `failed`); before that
            // the others would fetch half of it.
            let r: std::io::Result<()> = async { f.stream.write_all(&bytes).await?; f.stream.flush().await?; let mut rest = [0u8; 64]; while f.stream.read(&mut rest).await? > 0 {} Ok(()) }.await;
            if r.is_err() { tokio::time::sleep(Duration::from_secs(3)).await; } // the good news may still be on its way
            let _ = tx.send(Done::Put(id, r.is_ok()));
        }); n.task = Some(Task(t.abort_handle())); None
    }
    pub fn download(&mut self, id: FiletransferHandle, f: FileDownloadResult) -> Option<FileDownloadResult> {
        if !(FIRST..=LAST).contains(&id.0) { return Some(f); } let tx = self.tx.clone(); let n = self.mine(id.0)?; n.open = true; n.at = Instant::now(); let id = id.0;
        let t = tokio::spawn(async move {
            let mut b = vec![]; if f.size > MAX { let _ = tx.send(Done::Get(id, Err("big"))); return; }
            let ok = tokio::time::timeout(WAIT - Duration::from_secs(3), f.stream.take(f.size).read_to_end(&mut b)).await.is_ok_and(|r| r.is_ok()) && b.len() as u64 == f.size;
            let _ = tx.send(Done::Get(id, if !ok { Err("io") } else { picture(&b).filter(|_| face::fits(&b)).ok_or("kind") }));
        }); n.task = Some(Task(t.abort_handle())); None
    }
    pub fn failed(&mut self, id: FiletransferHandle, e: &Error, con: &mut Connection, address: &str, emit: &Emit) -> bool {
        if !(FIRST..=LAST).contains(&id.0) { return false; }
        if matches!(e, Error::CommandError(c) if matches!(c.error, TsError::Ok | TsError::FileTransferComplete)) { if self.mine(id.0).is_some_and(|n| n.open && matches!(n.job, Job::Put { .. })) { self.done(Done::Put(id.0, true), con, address, emit); } return true; }
        if self.mine(id.0).is_some() { let mut n = self.now.take().unwrap(); tracing::warn!("chat picture: {e}"); let code = match e { Error::CommandError(e) => format!("{:?}", e.error), Error::FiletransferIo(_) => "port".into(), _ => "io".into() }; n.task = None; undo(con, &n); fail(n.job, &code, emit); self.go(con, emit); } true
    }
    /// The answer to the message with the link. True when it was ours.
    pub fn told(&mut self, msg: MessageHandle, code: Option<&str>, con: &mut Connection, emit: &Emit) -> bool {
        let Some(i) = self.told.iter().position(|t| t.msg == msg) else { return false }; let t = self.told.remove(i);
        if code.is_some() { remove(con, t.channel, &format!("/{}", t.name), &t.pass); } sent(t.no, code, emit); true
    }
    /// The answer to a command. True when it was ours.
    pub fn answer(&mut self, msg: MessageHandle, code: &str, con: &mut Connection, emit: &Emit) -> bool {
        let Some(n) = self.now.take_if(|n| n.msg == msg) else { return false };
        if n.open { self.now = Some(n); return true; } // the file is on its way already
        if code == "ClientIsFlooding" { self.rest = Some(Instant::now()); self.line.push_front(n.job); } else { fail(n.job, code, emit); } self.go(con, emit); true
    }
    pub fn done(&mut self, d: Done, con: &mut Connection, address: &str, emit: &Emit) {
        let id = match &d { Done::Put(i, _) | Done::Get(i, _) => *i }; let Some(mut n) = self.now.take_if(|n| n.id == id) else { return }; if matches!(d, Done::Put(_, false)) { n.task = None; undo(con, &n); }
        match (d, n.job) {
            (Done::Get(_, Ok(data)), Job::Get { key, .. }) => emit("shot", json!({ "key": key, "data": data })),
            (Done::Get(_, Err(why)), j) => fail(j, why, emit),
            (Done::Put(_, true), Job::Put { no, channel, bytes, pass }) => {
                let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                // Who went somewhere else meanwhile does not want it to turn up there.
                let r = con.get_state().ok().and_then(|s| (s.clients.get(&s.own_client)?.channel.0 == channel).then(|| s.send_message(MessageTarget::Channel, &link(address, &s.server.public_key.get_uid(), channel, &n.name, bytes.len(), at))));
                // The page is told first, so it knows its own picture when the message comes back.
                let r = r.map(|m| { emit("shot_sent", json!({ "no": no, "key": format!("{channel}/{}", n.name) })); m.send_with_result(con) });
                match r { Some(Ok(msg)) => self.told.push(Told { msg, no, channel, name: n.name, pass }), r => { remove(con, channel, &format!("/{}", n.name), &pass); sent(no, Some(if r.is_none() { "moved" } else { "lost" }), emit); } }
            }
            (_, j) => fail(j, "io", emit),
        }
        self.go(con, emit);
    }
}
fn remove(con: &mut Connection, channel: u64, path: &str, pass: &str) { let _ = c2s::OutDeleteFileMessage::new(&mut std::iter::once(c2s::OutDeleteFilePart { channel_id: ChannelId(channel), channel_password: if pass.is_empty() { "".into() } else { tsproto_types::crypto::encode_password(pass.as_bytes()).into() }, name: path.into() })).send(con); }
/// What arrived of a file that did not make it.
fn undo(con: &mut Connection, n: &Now) { if let (true, Job::Put { channel, pass, .. }) = (n.open, &n.job) { remove(con, *channel, &format!("/{}", n.name), pass); } }
fn sent(no: u32, code: Option<&str>, emit: &Emit) { emit("shot_sent", json!({ "no": no, "ok": code.is_none(), "code": code })); }
fn fail(j: Job, code: &str, emit: &Emit) { match j { Job::Put { no, .. } => sent(no, Some(code), emit), Job::Get { key, .. } => emit("shot", json!({ "key": key, "data": null, "why": code })) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_link_the_official_client_can_read() {
        assert_eq!(link("ts.example.com:1234", "a+/b=", 7, "x.jpg", 9, 5), "[URL=ts3file://ts.example.com?port=1234&serverUID=a%2B%2Fb%3D&channel=7&path=%2F&filename=x.jpg&isDir=0&size=9&fileDateTime=5]x.jpg[/URL]");
        for (a, h, p) in [("a", "a", 9987), (" a:1 ", "a", 1), ("[::1]:5", "::1", 5), ("::1", "::1", 9987), ("a:x", "a", 9987)] { assert_eq!(place(a), (h.to_string(), p)); }
    }
    #[test]
    fn only_pictures_are_sent() {
        use base64::Engine; let url = |b: &[u8]| format!("data:x;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
        assert!(read(&url(include_bytes!("../model/bot.png"))).is_ok() && read(&url(b"<svg>")).is_err() && read("x").is_err());
    }
}
