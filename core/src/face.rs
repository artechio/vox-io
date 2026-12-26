//! Pictures of people. TS3 servers keep one for everybody: it is sent as the file `/avatar`, its MD5 stands in the client
//! properties, and the others fetch it under a name made from the unique id. So every client of the server sees it.
use crate::{net::picture, Emit};
use serde_json::json;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedSender;
use tsclientlib::{messages::c2s, ChannelId, Connection, Error, FileDownloadResult, FileUploadResult, FiletransferHandle, MessageHandle, OutCommandExt};

/// Nobody needs more for a face, and a page full of them has to stay light.
const MAX: u64 = 1 << 20;
/// The page sends a small JPEG; servers allow guests about this much.
const MINE: usize = 100_000;
const WAIT: Duration = Duration::from_secs(20);
/// So many in a row that do not arrive mean that the file port is closed.
const GIVE_UP: u32 = 4;
/// How long nothing is asked for after the server said that it is too much.
const REST: Duration = Duration::from_secs(15);
/// Our own transfers are numbered from the top, the library counts from zero.
const UP: u16 = 0xFF00;

/// What the user picked: `None` was never asked for, so what the server has stays. Empty means no picture.
pub type Mine = Option<Vec<u8>>;

/// The data URL of the page as bytes.
pub fn read(url: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    if url.is_empty() { return Ok(vec![]); }
    let b = base64::engine::general_purpose::STANDARD.decode(url.split_once(";base64,").ok_or("not a picture")?.1).map_err(|e| e.to_string())?;
    if b.len() > MINE || !fits(&b) { return Err("not a picture".into()); }
    Ok(b)
}
pub fn md5(b: &[u8]) -> String { use md5::Digest; md5::Md5::digest(b).iter().map(|b| format!("{b:02x}")).collect() }

/// Width and height as the file says. A small file can hold a picture that fills the memory.
fn size(b: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32);
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { let n = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?)); return Some((n(16)?, n(20)?)); }
    if b.starts_with(b"GIF8") { let n = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32); return Some((n(6)?, n(8)?)); }
    if !b.starts_with(b"\xff\xd8") { return None; }
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xff { return None; }
        match *b.get(i + 1)? { 0xff => i += 1, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return Some((be(i + 7)?, be(i + 5)?)), 0x01 | 0xd0..=0xd8 => i += 2, _ => i += 2 + be(i + 2)?.max(2) as usize }
    }
}
fn fits(b: &[u8]) -> bool { size(b).is_some_and(|(w, h)| (1..=4096).contains(&w) && (1..=4096).contains(&h)) }

struct Want { id: u16, msg: MessageHandle, uid: String, hash: String, at: Instant }
struct Sending { id: u16, msg: MessageHandle, face: Vec<u8>, hash: String, at: Instant, /** The file is on its way. */ open: bool }
/// A transfer that ended, told by the task that did it.
pub enum Done { Got(u16, bool), Sent(u16, bool) }

/// The pictures of one connection. One is fetched at a time: servers count commands and throw out who sends too many.
pub struct Faces { want: Option<Want>, had: HashMap<String, String>, missed: u32, up: Option<Sending>, next: u16, rest: Option<Instant>, /** What the server last heard from us; its own copy may be a moment old. */ told: Option<String>, /** Ours still has to be compared with the server's. */ due: bool, tx: UnboundedSender<Done> }
impl Faces {
    pub fn new(tx: UnboundedSender<Done>) -> Self { Self { want: None, had: HashMap::new(), missed: 0, up: None, next: UP, rest: None, told: None, due: true, tx } }
    /// Another picture was picked, or the connection is new.
    pub fn check(&mut self) { self.due = true; self.missed = 0; }
    /// The connection broke; whatever was on its way is lost.
    pub fn lost(&mut self) { self.again(); self.up = None; self.told = None; self.check(); }
    /// What was asked for is asked for once more later.
    fn again(&mut self) { if let Some(w) = self.want.take() { self.had.remove(&w.uid); } }
    fn number(&mut self) -> u16 { self.next = if self.next == u16::MAX { UP } else { self.next + 1 }; self.next }

    /// Called once a second.
    pub fn tick(&mut self, con: &mut Connection, mine: &Mine, emit: &Emit) {
        if self.want.as_ref().is_some_and(|w| w.at.elapsed() > WAIT) { self.want = None; self.missed += 1; }
        if self.up.as_ref().is_some_and(|u| u.at.elapsed() > WAIT) { self.fail(emit, "timeout"); }
        if self.rest.is_some_and(|r| r.elapsed() < REST) { return; }
        if self.due && self.up.is_none() { if let Err(e) = self.put(con, mine, emit) { tracing::warn!("own picture: {e}"); emit("face_sent", json!({ "ok": false, "code": "" })); } }
        if self.want.is_none() && self.missed < GIVE_UP { self.fetch(con); }
    }
    fn put(&mut self, con: &mut Connection, mine: &Mine, emit: &Emit) -> Result<(), Error> {
        let Some(face) = mine else { self.due = false; return Ok(()) };
        // We enter the list of people a moment after the connection stands.
        let Some(has) = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client)).map(|c| c.avatar_hash.clone()) else { return Ok(()) };
        let has = self.told.clone().unwrap_or(has); self.due = false;
        let hash = if face.is_empty() { String::new() } else { md5(face) };
        if has == hash { return Ok(()); }
        if face.is_empty() {
            c2s::OutDeleteFileMessage::new(&mut std::iter::once(c2s::OutDeleteFilePart { channel_id: ChannelId(0), channel_password: "".into(), name: "/avatar".into() })).send(con)?;
            tell(con, "")?; self.told = Some(hash); emit("face_sent", json!({ "ok": true })); return Ok(());
        }
        let id = self.number();
        let msg = c2s::OutInitUploadMessage::new(&mut std::iter::once(c2s::OutInitUploadPart { client_filetransfer_id: id, name: "/avatar".into(), channel_id: ChannelId(0), channel_password: "".into(), overwrite: true, resume: false, size: face.len() as u64, protocol: 1 })).send_with_result(con)?;
        self.up = Some(Sending { id, msg, face: face.clone(), hash, at: Instant::now(), open: false });
        Ok(())
    }
    fn fetch(&mut self, con: &mut Connection) {
        let Ok(s) = con.get_state() else { return }; let here = s.clients.get(&s.own_client).map(|c| c.channel);
        // Those in the same channel first.
        let next = s.clients.values().filter(|c| !c.avatar_hash.is_empty()).filter_map(|c| { let u = c.uid.as_ref()?; let id = u.to_string(); (self.had.get(&id) != Some(&c.avatar_hash)).then(|| (Some(c.channel) != here, c.id.0, id, u.as_avatar(), c.avatar_hash.clone())) }).min();
        let Some((_, _, uid, file, hash)) = next else { return };
        self.had.insert(uid.clone(), hash.clone()); let id = self.number();
        // Asked with an answer, unlike the library does it: a picture that is gone says so at once.
        let r = c2s::OutInitDownloadMessage::new(&mut std::iter::once(c2s::OutInitDownloadPart { client_filetransfer_id: id, name: format!("/avatar_{file}").into(), channel_id: ChannelId(0), channel_password: "".into(), seek_position: 0, protocol: 1 })).send_with_result(con);
        if let Ok(msg) = r { self.want = Some(Want { id, msg, uid, hash, at: Instant::now() }); }
    }

    /// Gives the file back when it is not a face.
    pub fn download(&mut self, id: FiletransferHandle, f: FileDownloadResult, emit: &Emit) -> Option<FileDownloadResult> {
        let Some(w) = self.want.as_ref().filter(|w| w.id == id.0) else { return (id.0 < UP).then_some(f) };
        let (tx, emit, uid, hash) = (self.tx.clone(), emit.clone(), w.uid.clone(), w.hash.clone());
        tokio::spawn(async move {
            let mut b = vec![]; let r = if f.size <= MAX { tokio::time::timeout(WAIT, f.stream.take(f.size).read_to_end(&mut b)).await.is_ok_and(|r| r.is_ok()) } else { false };
            let whole = r && b.len() as u64 == f.size;
            if whole && fits(&b) { if let Some(p) = picture(&b) { emit("face", json!({ "uid": uid, "hash": hash, "data": p })); } }
            let _ = tx.send(Done::Got(id.0, whole || f.size > MAX));
        });
        None
    }
    pub fn upload(&mut self, id: FiletransferHandle, mut f: FileUploadResult) {
        let Some(u) = self.up.as_mut().filter(|u| u.id == id.0) else { return }; u.open = true; u.at = Instant::now();
        let (tx, face, id) = (self.tx.clone(), u.face.clone(), u.id);
        tokio::spawn(async move {
            let r = tokio::time::timeout(WAIT / 2, async { f.stream.write_all(&face).await?; f.stream.flush().await }).await;
            // The server closes when it has everything. The others are told after that, or they would fetch half of it.
            let _ = tokio::time::timeout(Duration::from_secs(3), async { let mut rest = [0u8; 64]; while f.stream.read(&mut rest).await.is_ok_and(|n| n > 0) {} }).await;
            let _ = tx.send(Done::Sent(id, matches!(r, Ok(Ok(())))));
        });
    }
    pub fn failed(&mut self, id: FiletransferHandle, e: &Error, emit: &Emit) {
        if self.want.as_ref().is_some_and(|w| w.id == id.0) { self.want = None; if matches!(e, Error::FiletransferIo(_)) { self.missed += 1; } }
        if self.up.as_ref().is_some_and(|u| u.id == id.0) { tracing::warn!("own picture: {e}"); let code = match e { Error::CommandError(e) => format!("{:?}", e.error), _ => "io".into() }; self.fail(emit, &code); }
    }
    /// The answer to a command. True when it was ours, so nobody else has to speak about it.
    pub fn answer(&mut self, id: MessageHandle, code: &str, emit: &Emit) -> bool {
        let (up, want) = (self.up.as_ref().is_some_and(|u| u.msg == id && !u.open), self.want.as_ref().is_some_and(|w| w.msg == id));
        if (up || want) && code == "ClientIsFlooding" { self.rest = Some(Instant::now()); if up { self.up = None; self.due = true; } else { self.again(); } }
        else if up { self.fail(emit, code); } else if want { self.want = None; }
        up || want
    }
    fn fail(&mut self, emit: &Emit, code: &str) { self.up = None; emit("face_sent", json!({ "ok": false, "code": code })); }
    pub fn done(&mut self, d: Done, con: &mut Connection, emit: &Emit) {
        match d {
            Done::Got(id, ok) => if self.want.as_ref().is_some_and(|w| w.id == id) { self.want = None; if ok { self.missed = 0; } else { self.missed += 1; } },
            Done::Sent(id, ok) => if let Some(u) = self.up.take_if(|u| u.id == id) { if ok && tell(con, &u.hash).is_ok() { self.told = Some(u.hash); emit("face_sent", json!({ "ok": true })); } else { self.fail(emit, "io"); } }
        }
    }
}
/// Everybody sees the new sum and fetches the picture.
fn tell(con: &mut Connection, hash: &str) -> Result<(), Error> {
    c2s::OutClientUpdateMessage::new(&mut std::iter::once(c2s::OutClientUpdatePart { avatar_hash: Some(hash.into()), metadata: None, name: None, input_muted: None, output_muted: None, is_away: None, away_message: None, input_hardware_enabled: None,
        output_hardware_enabled: None, is_channel_commander: None, phonetic_name: None, talk_power_request: None, talk_power_request_message: None, is_recording: None, badges: None })).send(con)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_pictures_of_a_sane_size() {
        let png = |w: u32, h: u32| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &w.to_be_bytes(), &h.to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
        let jpg = |h: u16, w: u16| [&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 1, 0xff, 0xff, 0xc2, 0, 17, 8][..], &h.to_be_bytes(), &w.to_be_bytes(), &[3; 12]].concat();
        assert_eq!((size(&png(200, 100)), size(&jpg(100, 200)), size(b"GIF89a\x10\0\x20\0")), (Some((200, 100)), Some((200, 100)), Some((16, 32))));
        for b in [png(50_000, 50_000), png(0, 5), jpg(9000, 9), vec![], vec![0xff, 0xd8], vec![0xff, 0xd8, 0xff, 0xe0, 0, 0], b"<svg>".to_vec(), b"\x89PNG\r\n\x1a\n".to_vec()] { assert!(!fits(&b)); }
        use base64::Engine; let url = |b: &[u8]| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
        assert_eq!(read(&url(&png(9, 9))).unwrap(), png(9, 9)); assert!(read("").unwrap().is_empty());
        for u in ["x", "data:image/png;base64,??", &url(b"<svg>"), &url(&[png(9, 9), vec![0; MINE]].concat())] { assert!(read(u).is_err()); }
        assert_eq!(md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
}
