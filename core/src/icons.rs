//! Small pictures of channels and groups. They are files of the server, called after their checksum, so one that was fetched once is right for
//! good and on every server: it is kept on the disk. One transfer at a time.
use crate::{face::within, net::picture, Emit};
use serde_json::json;
use std::{collections::{HashSet, VecDeque}, path::PathBuf, sync::OnceLock, time::{Duration, Instant}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, sync::mpsc::UnboundedSender};
use tsclientlib::{messages::c2s, ChannelId, Connection, Error, FileDownloadResult, FileUploadResult, FiletransferHandle, MessageHandle, OutCommandExt, TsError};

/// Where they are kept, if anywhere.
pub static DIR: OnceLock<PathBuf> = OnceLock::new();
const FIRST: u16 = 0xD000;
const LAST: u16 = 0xDFFF;
const MAX: u64 = 256 << 10;
const SIDE: u32 = 512;
const WAIT: Duration = Duration::from_secs(20);
/// So many at once; the others follow one a second, or the server takes it for a flood.
const BURST: u32 = 12;
/// More than this were never looked at again; then the folder starts anew.
const KEPT: usize = 600;

/// Numbers below are pictures the official client brings along, not files.
pub fn real(id: u32) -> bool { id >= 1000 }
enum Job { Get(u32), Put { no: u32, id: u32, bytes: Vec<u8> } }
struct Now { job: Job, id: u16, msg: MessageHandle, at: Instant, open: bool }
pub enum Done { Got(u16, Option<Vec<u8>>), Put(u16, bool) }
pub struct Icons { had: HashSet<u32>, line: VecDeque<Job>, now: Option<Now>, next: u16, quick: u32, rest: Option<Instant>, tx: UnboundedSender<Done> }

fn sum(b: &[u8]) -> u32 { crc32fast::hash(b) }
fn file(id: u32) -> Option<PathBuf> { DIR.get().map(|d| d.join(id.to_string())) }
fn kept(id: u32) -> Option<Vec<u8>> { std::fs::read(file(id)?).ok().filter(|b| sum(b) == id) }
fn keep(id: u32, b: &[u8]) {
    let (Some(p), true) = (file(id), sum(b) == id) else { return }; let dir = p.parent().unwrap(); let _ = std::fs::create_dir_all(dir);
    if std::fs::read_dir(dir).is_ok_and(|d| d.count() > KEPT) { for f in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().bytes().all(|c| c.is_ascii_digit())) { let _ = std::fs::remove_file(f.path()); } }
    let _ = std::fs::write(p, b);
}
fn show(id: u32, b: Option<&[u8]>, emit: &Emit) { emit("icons", json!({ "id": id, "data": b.filter(|b| within(b, SIDE)).and_then(picture) })); }

impl Icons {
    pub fn new(tx: UnboundedSender<Done>) -> Self { Self { had: HashSet::new(), line: VecDeque::new(), now: None, next: FIRST, quick: BURST, rest: None, tx } }
    pub fn lost(&mut self, emit: &Emit) { if let Some(n) = self.now.take() { end(n.job, "lost", emit); } for j in self.line.drain(..) { end(j, "lost", emit); } self.had.clear(); self.quick = BURST; self.rest = None; }
    /// Everything that is to be seen now; each is fetched once.
    pub fn want(&mut self, ids: impl IntoIterator<Item = u32>, emit: &Emit) {
        for id in ids { if !real(id) || self.had.len() > 2000 || !self.had.insert(id) { continue; } if let Some(b) = kept(id) { show(id, Some(&b), emit); } else { self.line.push_back(Job::Get(id)); } }
    }
    /// A new one for the server. The page hears its number.
    pub fn put(&mut self, no: u32, data: &str, emit: &Emit) {
        match crate::shots::read(data) { Ok(bytes) if bytes.len() as u64 <= MAX && within(&bytes, SIDE) => self.line.push_front(Job::Put { no, id: sum(&bytes), bytes }), _ => emit("icon_put", json!({ "no": no, "ok": false, "code": "kind" })) }
    }
    /// Once a second.
    pub fn tick(&mut self, con: &mut Connection, emit: &Emit) { if self.quick == 0 { self.quick = 1; } if let Some(n) = self.now.take_if(|n| n.at.elapsed() > WAIT) { end(n.job, "timeout", emit); } self.go(con, emit); }
    fn go(&mut self, con: &mut Connection, emit: &Emit) {
        if self.now.is_some() || self.quick == 0 || self.rest.is_some_and(|r| r.elapsed() < Duration::from_secs(8)) { return; } let Some(job) = self.line.pop_front() else { return };
        self.quick -= 1; let id = self.next; self.next = if id >= LAST { FIRST } else { id + 1 };
        let r = match &job {
            Job::Get(i) => c2s::OutInitDownloadMessage::new(&mut std::iter::once(c2s::OutInitDownloadPart { client_filetransfer_id: id, name: format!("/icon_{i}").into(), channel_id: ChannelId(0), channel_password: "".into(), seek_position: 0, protocol: 1 })).send_with_result(con),
            Job::Put { id: i, bytes, .. } => c2s::OutInitUploadMessage::new(&mut std::iter::once(c2s::OutInitUploadPart { client_filetransfer_id: id, name: format!("/icon_{i}").into(), channel_id: ChannelId(0), channel_password: "".into(), overwrite: true, resume: false, size: bytes.len() as u64, protocol: 1 })).send_with_result(con),
        };
        match r { Ok(msg) => self.now = Some(Now { job, id, msg, at: Instant::now(), open: false }), Err(e) => { tracing::warn!("icon: {e}"); end(job, "lost", emit); } }
    }
    pub fn upload(&mut self, id: FiletransferHandle, mut f: FileUploadResult) -> Option<FileUploadResult> {
        if !(FIRST..=LAST).contains(&id.0) { return Some(f); } let tx = self.tx.clone(); let n = self.now.as_mut().filter(|n| n.id == id.0)?; n.open = true; let Job::Put { bytes, .. } = &n.job else { return None }; let bytes = bytes.clone();
        tokio::spawn(async move { let r = tokio::time::timeout(WAIT - Duration::from_secs(5), async { f.stream.write_all(&bytes).await?; f.stream.flush().await?; let mut b = [0u8; 64]; while f.stream.read(&mut b).await? > 0 {} std::io::Result::Ok(()) }).await; let _ = tx.send(Done::Put(id.0, matches!(r, Ok(Ok(()))))); }); None
    }
    pub fn download(&mut self, id: FiletransferHandle, f: FileDownloadResult) -> Option<FileDownloadResult> {
        if !(FIRST..=LAST).contains(&id.0) { return Some(f); } let tx = self.tx.clone(); let n = self.now.as_mut().filter(|n| n.id == id.0)?; n.open = true;
        tokio::spawn(async move { let mut b = vec![]; let ok = f.size <= MAX && tokio::time::timeout(WAIT - Duration::from_secs(5), f.stream.take(f.size).read_to_end(&mut b)).await.is_ok_and(|r| r.is_ok()) && b.len() as u64 == f.size; let _ = tx.send(Done::Got(id.0, ok.then_some(b))); }); None
    }
    pub fn failed(&mut self, id: FiletransferHandle, e: &Error, con: &mut Connection, emit: &Emit) -> bool {
        if !(FIRST..=LAST).contains(&id.0) { return false; } if self.now.as_ref().is_none_or(|n| n.id != id.0) { return true; }
        if matches!(e, Error::CommandError(c) if matches!(c.error, TsError::Ok | TsError::FileTransferComplete)) { if self.now.as_ref().is_some_and(|n| n.open && matches!(n.job, Job::Put { .. })) { self.done(Done::Put(id.0, true), con, emit); } return true; }
        let code = match e { Error::CommandError(e) => format!("{:?}", e.error), Error::FiletransferIo(_) => "port".into(), _ => "io".into() }; tracing::warn!("icon: {e}"); let n = self.now.take().unwrap(); end(n.job, &code, emit); self.go(con, emit); true
    }
    pub fn answer(&mut self, msg: MessageHandle, code: &str, con: &mut Connection, emit: &Emit) -> bool {
        if self.now.as_ref().is_none_or(|n| n.msg != msg) { return false; } if self.now.as_ref().unwrap().open { return true; } let n = self.now.take().unwrap();
        if code == "ClientIsFlooding" { self.rest = Some(Instant::now()); self.line.push_front(n.job); } else { end(n.job, code, emit); } self.go(con, emit); true
    }
    pub fn done(&mut self, d: Done, con: &mut Connection, emit: &Emit) {
        let id = match &d { Done::Got(i, _) | Done::Put(i, _) => *i }; let Some(n) = self.now.take_if(|n| n.id == id) else { return };
        match (d, n.job) {
            (Done::Got(_, Some(b)), Job::Get(i)) => { keep(i, &b); show(i, Some(&b), emit); }
            (Done::Put(_, true), Job::Put { no, id, bytes }) => { self.had.insert(id); keep(id, &bytes); show(id, Some(&bytes), emit); emit("icon_put", json!({ "no": no, "ok": true, "id": id })); }
            (_, j) => end(j, "io", emit),
        }
        self.go(con, emit);
    }
}
/// It did not work out. One that is there already is as good as sent: the name is made from what is in it.
fn end(j: Job, code: &str, emit: &Emit) { match j { Job::Get(i) => show(i, None, emit), Job::Put { no, id, bytes } => { let there = code == "FileAlreadyExists"; if there { keep(id, &bytes); show(id, Some(&bytes), emit); } emit("icon_put", json!({ "no": no, "ok": there, "id": id, "code": (!there).then_some(code) })); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_icon_is_kept_only_under_its_own_sum() {
        let dir = std::env::temp_dir().join(format!("voxio-icons-{}", std::process::id())); let _ = DIR.set(dir.clone()); let b = include_bytes!("../model/bot.png"); assert_eq!(sum(b"123456789"), 0xCBF43926);
        keep(sum(b), b); keep(5000, b); assert_eq!(kept(sum(b)).unwrap(), b); assert!(kept(5000).is_none()); std::fs::write(file(sum(b)).unwrap(), b"x").unwrap(); assert!(kept(sum(b)).is_none()); std::fs::remove_dir_all(&dir).unwrap(); assert!(!real(300) && real(1000));
    }
}
