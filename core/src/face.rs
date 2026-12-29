//! Pictures of people. TS3 servers keep one for everybody: it is sent as the file `/avatar`, its MD5 stands in the client
//! properties, and the others fetch it under a name made from the unique id. So every client of the server sees it.
use crate::{net::picture, Emit};
use serde_json::json;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedSender;
use tsclientlib::{messages::c2s, ChannelId, ClientId, Connection, Error, FileDownloadResult, FileUploadResult, FiletransferHandle, MessageHandle, OutCommandExt, TsError};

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

/// After this time the pictures that did not arrive are tried once more.
const HEAL: Duration = Duration::from_secs(300);

/// What the user picked. Without a picture the server is left alone, unless it still has one that was taken away here:
/// `gone` are the sums of those. A picture set with another client is not ours to delete.
#[derive(Clone, Default, PartialEq)]
pub struct Mine { pub face: Vec<u8>, pub gone: Vec<String> }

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
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { let n = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?)); return if b.get(12..16)? == b"IHDR" { Some((n(16)?, n(20)?)) } else { None }; }
    if b.starts_with(b"GIF8") { return gif(b); }
    if !b.starts_with(b"\xff\xd8") { return None; }
    let mut i = 2;
    // only what surely has a length is stepped over: a decoder goes on right behind anything else, and would read another size there
    loop {
        if *b.get(i)? != 0xff { return None; }
        match *b.get(i + 1)? { 0xff => i += 1, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return Some((be(i + 7)?, be(i + 5)?)), 0x01 | 0xd0..=0xd7 => i += 2, 0xc4 | 0xcc | 0xdb..=0xdd | 0xe0..=0xef | 0xfe => i += 2 + be(i + 2)?.max(2) as usize, _ => return None }
    }
}
/// The largest of the canvas and every frame: a browser makes room for a frame that is larger than the canvas. A file may be cut off, but not strange.
fn gif(b: &[u8]) -> Option<(u32, u32)> {
    let n = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32);
    let colours = |f: u8| if f & 0x80 != 0 { 3usize << ((f & 7) + 1) } else { 0 };
    let (mut w, mut h, mut i, mut any) = (n(6)?, n(8)?, 13 + colours(*b.get(10)?), false);
    while let Some(&kind) = b.get(i) {
        i += match kind {
            0x21 => 2,
            0x2c => { let (Some(x), Some(y), Some(fw), Some(fh), Some(&f)) = (n(i + 1), n(i + 3), n(i + 5), n(i + 7), b.get(i + 9)) else { break }; (w, h, any) = (w.max(x + fw), h.max(y + fh), true); 11 + colours(f) }
            0 => { i += 1; continue }
            0x3b => break,
            _ => return None,
        };
        while let Some(&n) = b.get(i) { i += 1 + n as usize; if n == 0 { break; } }
    }
    any.then_some((w, h))
}
pub fn within(b: &[u8], most: u32) -> bool { size(b).is_some_and(|(w, h)| (1..=most).contains(&w) && (1..=most).contains(&h)) }
pub fn fits(b: &[u8]) -> bool { within(b, 4096) }

/// A person with a picture: in another channel, number, unique id, sum.
type Seen = (bool, u16, String, String);
/// Whose picture is fetched next: those in the same channel first. Somebody who is here twice counts once, or the two sums would take turns for ever.
fn next(seen: &[Seen], had: &HashMap<String, String>) -> Option<Seen> {
    let once = |s: &&Seen| !s.3.is_empty() && !seen.iter().any(|o| o.2 == s.2 && !o.3.is_empty() && o.1 < s.1);
    seen.iter().filter(once).filter(|s| had.get(&s.2) != Some(&s.3)).min().cloned()
}
/// Whoever took the picture away may set the same one again.
fn forget(seen: &[Seen], had: &mut HashMap<String, String>) { had.retain(|u, _| !seen.iter().any(|s| &s.2 == u) || seen.iter().any(|s| &s.2 == u && !s.3.is_empty())); }

struct Want { id: u16, msg: MessageHandle, uid: String, hash: String, at: Instant }
struct Sending { id: u16, msg: MessageHandle, face: Vec<u8>, hash: String, at: Instant, /** The file is on its way. */ open: bool }
/// A transfer that ended, told by the task that did it.
pub enum Done { Got(u16, bool), Sent(u16, bool) }

/// The pictures of one connection. One is fetched at a time: servers count commands and throw out who sends too many.
pub struct Faces { want: Option<Want>, had: HashMap<String, String>, /** Did not arrive, perhaps only now. */ bad: Vec<String>, healed: Instant, missed: u32, up: Option<Sending>, next: u16, rest: Option<Instant>, /** What the server last heard from us; its own copy may be a moment old. */ told: Option<String>, /** Ours still has to be compared with the server's. */ due: bool, /** Only sends, looks at nobody. */ blind: bool, tx: UnboundedSender<Done> }
impl Faces {
    pub fn new(tx: UnboundedSender<Done>) -> Self { Self { want: None, had: HashMap::new(), bad: vec![], healed: Instant::now(), missed: 0, up: None, next: UP, rest: None, told: None, due: true, blind: false, tx } }
    /// For the bot, who has a picture but no eyes.
    pub fn blind(tx: UnboundedSender<Done>) -> Self { Self { blind: true, ..Self::new(tx) } }
    /// Another picture was picked, or the connection is new.
    pub fn check(&mut self) { self.due = true; self.heal(); }
    fn heal(&mut self) { self.missed = 0; self.healed = Instant::now(); for u in self.bad.drain(..) { self.had.remove(&u); } }
    fn miss(&mut self) { if let Some(w) = self.want.take() { self.bad.push(w.uid); self.missed += 1; } }
    /// The connection broke; whatever was on its way is lost.
    pub fn lost(&mut self) { self.again(); self.up = None; self.told = None; self.check(); }
    /// What was asked for is asked for once more later.
    fn again(&mut self) { if let Some(w) = self.want.take() { self.had.remove(&w.uid); } }
    fn number(&mut self) -> u16 { self.next = if self.next == u16::MAX { UP } else { self.next + 1 }; self.next }

    /// Called once a second.
    pub fn tick(&mut self, con: &mut Connection, mine: &Mine, emit: &Emit) {
        let seen: Vec<Seen> = con.get_state().map(|s| { let here = s.clients.get(&s.own_client).map(|c| c.channel); s.clients.values().filter_map(|c| Some((Some(c.channel) != here, c.id.0, c.uid.as_ref()?.to_string(), c.avatar_hash.clone()))).collect() }).unwrap_or_default();
        forget(&seen, &mut self.had);
        if self.want.as_ref().is_some_and(|w| w.at.elapsed() > WAIT) { self.miss(); }
        if self.want.is_none() && !self.bad.is_empty() && self.healed.elapsed() > HEAL { self.heal(); }
        if self.up.as_ref().is_some_and(|u| u.at.elapsed() > WAIT) { self.fail(emit, "timeout"); }
        if self.rest.is_some_and(|r| r.elapsed() < REST) { return; }
        if self.due && self.up.is_none() { if let Err(e) = self.put(con, mine, emit) { tracing::warn!("own picture: {e}"); emit("face_sent", json!({ "ok": false, "code": "" })); } }
        if !self.blind && self.want.is_none() && self.missed < GIVE_UP { if let Some(s) = next(&seen, &self.had) { self.fetch(con, s); } }
    }
    fn put(&mut self, con: &mut Connection, mine: &Mine, emit: &Emit) -> Result<(), Error> {
        if *mine == Mine::default() { self.due = false; return Ok(()); }
        let face = &mine.face;
        // We enter the list of people a moment after the connection stands.
        let Some(has) = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client)).map(|c| c.avatar_hash.clone()) else { return Ok(()) };
        let has = self.told.clone().unwrap_or(has); self.due = false;
        let hash = if face.is_empty() { String::new() } else { md5(face) };
        if has == hash { emit("face_sent", json!({ "ok": true })); return Ok(()); }
        if face.is_empty() && !mine.gone.contains(&has) { return Ok(()); }
        if face.is_empty() {
            c2s::OutDeleteFileMessage::new(&mut std::iter::once(c2s::OutDeleteFilePart { channel_id: ChannelId(0), channel_password: "".into(), name: "/avatar".into() })).send(con)?;
            tell(con, "")?; self.told = Some(hash); emit("face_sent", json!({ "ok": true })); return Ok(());
        }
        let id = self.number();
        let msg = c2s::OutInitUploadMessage::new(&mut std::iter::once(c2s::OutInitUploadPart { client_filetransfer_id: id, name: "/avatar".into(), channel_id: ChannelId(0), channel_password: "".into(), overwrite: true, resume: false, size: face.len() as u64, protocol: 1 })).send_with_result(con)?;
        self.up = Some(Sending { id, msg, face: face.clone(), hash, at: Instant::now(), open: false });
        Ok(())
    }
    fn fetch(&mut self, con: &mut Connection, (_, from, uid, hash): Seen) {
        let Some(file) = con.get_state().ok().and_then(|s| Some(s.clients.get(&ClientId(from))?.uid.as_ref()?.as_avatar())) else { return };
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
            if whole { if let Some(p) = picture(&b) { emit("face", json!({ "uid": uid, "hash": hash, "data": p })); } }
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
        // The server also reports in this way that a file has arrived; what follows then comes from the task.
        if matches!(e, Error::CommandError(c) if matches!(c.error, TsError::Ok | TsError::FileTransferComplete)) { return; }
        if self.want.as_ref().is_some_and(|w| w.id == id.0) { if matches!(e, Error::FiletransferIo(_)) { self.miss(); } else { self.want = None; } }
        if self.up.as_ref().is_some_and(|u| u.id == id.0) { tracing::warn!("own picture: {e}"); let code = match e { Error::CommandError(e) => format!("{:?}", e.error), Error::FiletransferIo(_) => "port".into(), _ => "io".into() }; self.fail(emit, &code); }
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
            Done::Got(id, ok) => if self.want.as_ref().is_some_and(|w| w.id == id) { if ok { self.want = None; self.missed = 0; } else { self.miss(); } },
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
    fn everybody_is_asked_for_once() {
        let s = |far, id, uid: &str, sum: &str| (far, id, uid.to_string(), sum.to_string());
        let mut had = HashMap::new(); let mut order = vec![];
        // d is here twice with two sums, e has no picture
        let mut seen = vec![s(true, 1, "a", "A"), s(false, 5, "b", "B"), s(true, 3, "d", "D"), s(false, 4, "d", "X"), s(false, 2, "e", "")];
        while let Some(n) = next(&seen, &had) { assert!(order.len() < 9); had.insert(n.2.clone(), n.3); order.push(n.2); }
        assert_eq!(order, ["b", "a", "d"]);
        seen[0].3 = "A2".into(); assert_eq!(next(&seen, &had).unwrap().3, "A2");
        // taken away and set again; one of two without a picture changes nothing; who left stays known
        seen[0].3.clear(); seen[3].3.clear(); seen.remove(1); forget(&seen, &mut had); assert!(!had.contains_key("a") && had.contains_key("b") && had.contains_key("d"));
        seen[0].3 = "A".into(); assert_eq!(next(&seen, &had).unwrap().2, "a");
    }
    #[test]
    fn only_real_pictures_of_a_sane_size() {
        let png = |w: u32, h: u32| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &w.to_be_bytes(), &h.to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
        let jpg = |h: u16, w: u16| [&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 1, 0xff, 0xff, 0xc2, 0, 17, 8][..], &h.to_be_bytes(), &w.to_be_bytes(), &[3; 12]].concat();
        assert_eq!((size(&png(200, 100)), size(&jpg(100, 200))), (Some((200, 100)), Some((200, 100))));
        for b in [png(50_000, 50_000), png(0, 5), jpg(9000, 9), vec![], vec![0xff, 0xd8], vec![0xff, 0xd8, 0xff, 0xe0, 0, 0], b"<svg>".to_vec(), b"\x89PNG\r\n\x1a\n".to_vec()] { assert!(!fits(&b)); }
        use base64::Engine; let url = |b: &[u8]| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
        assert_eq!(read(&url(&png(9, 9))).unwrap(), png(9, 9)); assert!(read("").unwrap().is_empty());
        for u in ["x", "data:image/png;base64,??", &url(b"<svg>"), &url(&[png(9, 9), vec![0; MINE]].concat())] { assert!(read(u).is_err()); }
        assert!(within(&png(1024, 1), 1024) && !within(&png(1025, 1), 1024));
        assert_eq!(md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
    /// A size inside of a comment or of a chunk nobody knows is not the size of the picture.
    #[test]
    fn a_size_is_read_where_a_browser_reads_it() {
        let sof = |side: u16| [&[0xff, 0xc0, 0, 17, 8][..], &side.to_be_bytes(), &side.to_be_bytes(), &[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]].concat();
        let jpg = |before: &[u8]| { let c = sof(16); [&[0xff, 0xd8][..], before, &[0xff, 0xfe], &(c.len() as u16 + 2).to_be_bytes(), &c, &sof(300)].concat() };
        // EXIF with a small picture in it, tables, fill bytes and markers without a length
        for b in [&[][..], &[&[0xff, 0xe1, 0, 27][..], b"Exif\0\0", &sof(9)].concat(), &[0xff, 0xdb, 0, 3, 1, 0xff, 0xc4, 0, 3, 1, 0xff, 0xdd, 0, 4, 0, 8], &[0xff, 0xff, 0xff, 0x01, 0xff, 0xd0]] { assert_eq!(size(&jpg(b)), Some((300, 300)), "{b:x?}"); }
        for m in [0x00, 0x02, 0xbf, 0xc8, 0xd8, 0xd9, 0xda, 0xde, 0xf0, 0xfd] { assert_eq!(size(&jpg(&[0xff, m, 0, 6])), None, "{m:x}"); assert_eq!(size(&jpg(&[0xff, 0xff, m, 0, 6])), None, "{m:x}"); }
        let png = [&b"\x89PNG\r\n\x1a\n\0\0\0\x08voXx"[..], &[0, 0, 0, 16, 0, 0, 0, 16, 1, 2, 3, 4, 0, 0, 0, 13], b"IHDR", &[0, 0, 0x5a, 0, 0, 0, 0x5a, 0]].concat();
        assert_eq!(size(&png), None);
    }
    /// The canvas says 1 x 1, a frame may say more.
    #[test]
    fn a_gif_is_as_large_as_its_frames() {
        let le = |v: [u16; 4]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let head = |w: u16, h: u16| [b"GIF89a", &w.to_le_bytes()[..], &h.to_le_bytes(), &[0x80, 0, 0], &[7; 6]].concat(); // two colours
        let frame = |x, y, w, h| [&[0x2c][..], &le([x, y, w, h]), &[0x81], &[0x2c; 12], &[2, 3, 0x2c, 0x2c, 0x3b, 1, 9, 0]].concat(); // four colours of its own
        let more = [&[0x21, 0xff, 11][..], b"NETSCAPE2.0", &[3, 1, 0, 0, 0], &[0x21, 0xf9, 4, 0, 0, 0, 0, 0]].concat();
        let end = vec![0x3b]; let g = |p: &[&[u8]]| p.concat();
        let good = g(&[&head(16, 32), &more, &frame(0, 0, 16, 32), &more, &frame(4, 4, 2, 2), &end]);
        assert_eq!(size(&good), Some((16, 32))); assert!(fits(&good));
        assert_eq!(size(&good[..good.len() - 4]), Some((16, 32))); // cut off, still shown by a browser
        assert_eq!(size(&g(&[&head(1, 1), &more, &frame(0, 0, 23000, 23000), &end])), Some((23000, 23000)));
        assert_eq!(size(&g(&[&head(1, 1), &frame(0, 0, 1, 1), &frame(5000, 7, 1, 1), &end])), Some((5001, 8)));
        assert_eq!(size(&g(&[&head(1, 1), &frame(0, 0, 65535, 65535)])), Some((65535, 65535)));
        for b in [g(&[&head(1, 1)]), g(&[&head(1, 1), &more, &end]), g(&[&head(1, 1), &[0x99], &frame(0, 0, 1, 1)]), good[..9].to_vec()] { assert_eq!(size(&b), None); }
        for n in 0..good.len() { size(&good[..n]); }
    }
}
