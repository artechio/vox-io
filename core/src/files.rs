//! Files in the storage of a channel, from and to the disk of the user. One at a time; the page hears how far it is. Reading and writing
//! happens on a thread of its own, so a fast line does not hold up the voices.
use crate::Emit;
use serde_json::json;
use std::{collections::VecDeque, io::{Read, Write}, net::TcpStream, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc}, time::{Duration, Instant}};
use tokio::sync::mpsc::UnboundedSender;
use tsclientlib::{messages::c2s, ChannelId, Connection, Error, FileDownloadResult, FileUploadResult, FiletransferHandle, MessageHandle, OutCommandExt, TsError};

/// Numbers of our transfers, apart from those of pictures (`shots.rs`) and icons.
const FIRST: u16 = 0xE000;
const LAST: u16 = 0xEFFF;
/// How long nothing may come or go.
const QUIET: Duration = Duration::from_secs(30);
/// Later than this, a file with that name may be a good one of somebody else.
const STALE: Duration = Duration::from_secs(120);

#[derive(Debug)]
pub struct Job { pub no: u32, pub up: bool, pub channel: u64, /** In the storage, from its root. */ pub path: String, pub local: PathBuf, pub pass: String }
struct Now { job: Job, id: u16, msg: MessageHandle, at: Instant, open: bool, stop: Arc<AtomicBool>, size: u64 }
impl Drop for Now { fn drop(&mut self) { self.stop.store(true, Relaxed); } }
pub enum Done { Step(u16, u64, u64), End(u16, Result<(), &'static str>) }
pub struct Files { line: VecDeque<Job>, now: Option<Now>, next: u16, rest: Option<Instant>, tx: UnboundedSender<Done>, /** Half files on the server from before the line broke. */ halves: Vec<(u64, String, String, Instant)> }

fn hash(p: &str) -> String { if p.is_empty() { String::new() } else { tsproto_types::crypto::encode_password(p.as_bytes()) } }
pub(crate) fn tell(j: &Job, state: &str, done: u64, size: u64, emit: &Emit) { emit("file", json!({ "no": j.no, "up": j.up, "channel": j.channel.to_string(), "path": j.path, "state": state, "done": done, "size": size })); }

impl Files {
    pub fn new(tx: UnboundedSender<Done>) -> Self { Self { line: VecDeque::new(), now: None, next: FIRST, rest: None, tx, halves: Vec::new() } }
    pub fn push(&mut self, j: Job, con: &mut Connection, emit: &Emit) { if self.line.len() >= 200 { return tell(&j, "full", 0, 0, emit); } tell(&j, "wait", 0, 0, emit); self.line.push_back(j); if self.halves.is_empty() { self.go(con, emit); } }
    pub fn stop(&mut self, no: u32, con: &mut Connection, emit: &Emit) {
        if let Some(i) = self.line.iter().position(|j| j.no == no) { let j = self.line.remove(i).unwrap(); return tell(&j, "stop", 0, 0, emit); }
        if let Some(n) = self.now.take_if(|n| n.job.no == no) { undo(con, &n); tell(&n.job, "stop", 0, 0, emit); } self.go(con, emit);
    }
    /// The user goes while the line still stands.
    pub fn leave(&mut self, con: &mut Connection) { if let Some(n) = &mut self.now { undo(con, n); n.open = false; } }
    pub fn lost(&mut self, emit: &Emit) { self.rest = None; if let Some(n) = self.now.take() { if n.open && n.job.up { self.halves.push((n.job.channel, n.job.path.clone(), n.job.pass.clone(), Instant::now())); } tell(&n.job, "lost", 0, 0, emit); } for j in self.line.drain(..) { tell(&j, "lost", 0, 0, emit); } }
    pub fn tick(&mut self, con: &mut Connection, emit: &Emit) { for (channel, path, pass, _) in self.halves.drain(..).filter(|h| h.3.elapsed() < STALE) { drop_file(con, channel, &path, &pass); } if let Some(n) = self.now.take_if(|n| !n.open && n.at.elapsed() > QUIET) { tell(&n.job, "timeout", 0, 0, emit); } self.go(con, emit); }
    fn go(&mut self, con: &mut Connection, emit: &Emit) {
        while self.now.is_none() && self.rest.is_none_or(|r| r.elapsed() > Duration::from_secs(8)) {
            let Some(job) = self.line.pop_front() else { return };
            let id = self.next; self.next = if id >= LAST { FIRST } else { id + 1 };
            let size = if job.up { match std::fs::metadata(&job.local) { Ok(m) if m.is_file() => m.len(), _ => { tell(&job, "disk", 0, 0, emit); continue; } } } else { 0 };
            let r = if job.up { c2s::OutInitUploadMessage::new(&mut std::iter::once(c2s::OutInitUploadPart { client_filetransfer_id: id, name: job.path.as_str().into(), channel_id: ChannelId(job.channel), channel_password: hash(&job.pass).into(), overwrite: false, resume: false, size, protocol: 1 })).send_with_result(con) }
                else { c2s::OutInitDownloadMessage::new(&mut std::iter::once(c2s::OutInitDownloadPart { client_filetransfer_id: id, name: job.path.as_str().into(), channel_id: ChannelId(job.channel), channel_password: hash(&job.pass).into(), seek_position: 0, protocol: 1 })).send_with_result(con) };
            match r { Ok(msg) => self.now = Some(Now { job, id, msg, at: Instant::now(), open: false, stop: Default::default(), size }), Err(e) => { tracing::warn!("file: {e}"); tell(&job, "lost", 0, 0, emit); } }
        }
    }
    fn begin(&mut self, id: u16, stream: tokio::net::TcpStream, size: Option<u64>) {
        let Some(n) = self.now.as_mut().filter(|n| n.id == id) else { return }; n.open = true; if let Some(s) = size { n.size = s; }
        let (tx, stop, local, up, size) = (self.tx.clone(), n.stop.clone(), n.job.local.clone(), n.job.up, n.size);
        std::thread::spawn(move || { let _ = tx.send(Done::Step(id, 0, size)); let r = stream.into_std().map_err(|_| "io").and_then(|s| { s.set_nonblocking(false).and_then(|_| s.set_read_timeout(Some(QUIET))).and_then(|_| s.set_write_timeout(Some(QUIET))).map_err(|_| "io")?; let step = |n| { let _ = tx.send(Done::Step(id, n, size)); }; if up { send(s, &local, size, &stop, step) } else { save(s, &local, size, &stop, step) } }); let _ = tx.send(Done::End(id, r)); });
    }
    /// Gives the transfer back when it belongs to somebody else.
    pub fn upload(&mut self, id: FiletransferHandle, f: FileUploadResult) -> Option<FileUploadResult> { if !(FIRST..=LAST).contains(&id.0) { return Some(f); } self.begin(id.0, f.stream, None); None }
    pub fn download(&mut self, id: FiletransferHandle, f: FileDownloadResult) -> Option<FileDownloadResult> { if !(FIRST..=LAST).contains(&id.0) { return Some(f); } self.begin(id.0, f.stream, Some(f.size)); None }
    pub fn failed(&mut self, id: FiletransferHandle, e: &Error, con: &mut Connection, emit: &Emit) -> bool {
        if !(FIRST..=LAST).contains(&id.0) { return false; } if self.now.as_ref().is_none_or(|n| n.id != id.0) { return true; }
        // The server has everything of an upload. What is still on its way to us is read to its end.
        if matches!(e, Error::CommandError(c) if matches!(c.error, TsError::Ok | TsError::FileTransferComplete)) { if self.now.as_ref().is_some_and(|n| n.open && n.job.up) { self.done(Done::End(id.0, Ok(())), con, emit); } return true; }
        let code = match e { Error::CommandError(e) => format!("{:?}", e.error), Error::FiletransferIo(_) => "port".into(), _ => "io".into() }; tracing::warn!("file: {e}");
        let n = self.now.take().unwrap(); undo(con, &n); tell(&n.job, &code, 0, 0, emit); self.go(con, emit); true
    }
    /// The answer to a command. True when it was ours.
    pub fn answer(&mut self, msg: MessageHandle, code: &str, con: &mut Connection, emit: &Emit) -> bool {
        if self.now.as_ref().is_none_or(|n| n.msg != msg) { return false; } if self.now.as_ref().unwrap().open { return true; }
        let mut n = self.now.take().unwrap(); if code == "ClientIsFlooding" { self.rest = Some(Instant::now()); let empty = Job { no: 0, up: false, channel: 0, path: String::new(), local: PathBuf::new(), pass: String::new() }; self.line.push_front(std::mem::replace(&mut n.job, empty)); } else { tell(&n.job, code, 0, 0, emit); } self.go(con, emit); true
    }
    pub fn done(&mut self, d: Done, con: &mut Connection, emit: &Emit) {
        match d {
            Done::Step(id, done, size) => if let Some(n) = self.now.as_ref().filter(|n| n.id == id) { tell(&n.job, "run", done, size, emit); },
            Done::End(id, r) => { let Some(n) = self.now.take_if(|n| n.id == id) else { return }; if let Err(why) = r { undo(con, &n); tell(&n.job, why, 0, 0, emit); } else { tell(&n.job, "done", n.size, n.size, emit); } self.go(con, emit); }
        }
    }
}
/// Half a file is worth nothing to the others.
fn undo(con: &mut Connection, n: &Now) { n.stop.store(true, Relaxed); if n.open && n.job.up { drop_file(con, n.job.channel, &n.job.path, &n.job.pass); } }
fn drop_file(con: &mut Connection, channel: u64, path: &str, pass: &str) { let _ = c2s::OutDeleteFileMessage::new(&mut std::iter::once(c2s::OutDeleteFilePart { channel_id: ChannelId(channel), channel_password: hash(pass).into(), name: path.into() })).send(con); }

/// Copies exactly `size` bytes and tells about four times a second how far it is.
fn pump(from: &mut impl Read, to: &mut impl Write, size: u64, stop: &AtomicBool, step: impl Fn(u64), ends: (&'static str, &'static str)) -> Result<(), &'static str> {
    let (mut b, mut done, mut told) = (vec![0u8; 64 << 10], 0u64, Instant::now());
    while done < size {
        if stop.load(Relaxed) { return Err("stop"); }
        let want = b.len().min((size - done).min(usize::MAX as u64) as usize); let n = match from.read(&mut b[..want]) { Ok(0) => return Err(ends.0), Ok(n) => n, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(_) => return Err(ends.0) };
        if stop.load(Relaxed) { return Err("stop"); } to.write_all(&b[..n]).map_err(|_| ends.1)?; done += n as u64; if told.elapsed() > Duration::from_millis(250) { told = Instant::now(); step(done); }
    }
    Ok(())
}
fn send(mut s: TcpStream, local: &Path, size: u64, stop: &AtomicBool, step: impl Fn(u64)) -> Result<(), &'static str> {
    let mut f = std::fs::File::open(local).map_err(|_| "disk")?; pump(&mut f, &mut s, size, stop, &step, ("disk", "io"))?; step(size);
    // Written means only that the system has taken it. The server closes when it has everything, or says so (see `failed`).
    let mut rest = [0u8; 64]; loop { if stop.load(Relaxed) { return Err("stop"); } match s.read(&mut rest) { Ok(0) => return Ok(()), Ok(_) => {} Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => { std::thread::sleep(Duration::from_secs(2)); return Err("io"); } } }
}
/// A new file beside the real one, never one that was there: that may belong to another program, or to a download that is just ending.
fn part_of(local: &Path) -> Option<(std::fs::File, PathBuf)> {
    static NO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    for _ in 0..1000 { let p = local.with_file_name(format!(".voxio-{}-{}.part", std::process::id(), NO.fetch_add(1, Relaxed))); match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) { Ok(f) => return Some((f, p)), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(_) => return None } } None
}
/// Under another name until it is whole, so nobody takes half a file for the real one.
fn save(mut s: TcpStream, local: &Path, size: u64, stop: &AtomicBool, step: impl Fn(u64)) -> Result<(), &'static str> {
    let (f, part) = part_of(local).ok_or("disk")?;
    let r = Some(f).ok_or("disk").and_then(|mut f| { pump(&mut s, &mut f, size, stop, step, ("io", "disk"))?; f.flush().map_err(|_| "disk") }).and_then(|_| { from_outside(&part); std::fs::rename(&part, local).map_err(|_| "disk") });
    if r.is_err() { let _ = std::fs::remove_file(&part); } r
}
/// Windows then asks before it starts a program that came this way, as for one from a browser.
#[cfg(windows)]
fn from_outside(p: &Path) { let mut n = p.as_os_str().to_owned(); n.push(":Zone.Identifier"); let _ = std::fs::write(PathBuf::from(n), "[ZoneTransfer]\r\nZoneId=3\r\n"); }
#[cfg(not(windows))]
fn from_outside(_: &Path) {}

/// At most 150 letters. What stands after the last dot stays, and nothing from the middle takes its place.
fn short(n: &str) -> String {
    let (len, cut) = (n.chars().count(), |s: &str, k: usize| s.chars().take(k).collect::<String>().trim_end_matches([' ', '.']).to_string()); if len <= 150 { return n.into(); }
    match n.rsplit_once('.') { Some((a, e)) if e.chars().count() <= 16 => format!("{}.{e}", cut(a, 149 - e.chars().count())), _ => cut(n, 150).replace('.', "_") }
}
/// A name for the disk, whatever the server calls it: no way into another folder, and nothing Windows cannot write.
pub fn tidy(name: &str) -> String {
    let n: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) { '_' } else { c }).collect();
    let n = short(n.trim_matches([' ', '.'])); let stem = n.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let taken = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if n.is_empty() { "file".into() } else if taken { format!("_{n}") } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    fn pair() -> (TcpStream, TcpStream) { let l = TcpListener::bind("127.0.0.1:0").unwrap(); let a = TcpStream::connect(l.local_addr().unwrap()).unwrap(); (a, l.accept().unwrap().0) }
    #[test]
    fn a_name_stays_in_its_folder() {
        for (a, b) in [("a.txt", "a.txt"), ("../../x.exe", "x.exe"), ("C:\\w\\y", "y"), ("..", "file"), ("", "file"), ("nul.txt", "_nul.txt"), ("COM1", "_COM1"), ("a:b?.jpg", "a_b_.jpg"), ("عکس ۱.png", "عکس ۱.png"), ("gpj\u{202e}exe.x", "gpj_exe.x"), ("x. ", "x")] { assert_eq!(tidy(a), b, "{a:?}"); }
        let (a, b) = (tidy(&format!("{}.pdf", "x".repeat(200))), tidy(&format!("{}.exe - photo.jpg", "x".repeat(146)))); assert!(a.ends_with("x.pdf") && a.len() == 150 && b.ends_with(".jpg") && b.len() <= 150); assert!(!tidy(&format!("{}.exe {}", "x".repeat(146), "y".repeat(40))).contains('.'));
    }
    #[test]
    fn a_file_goes_there_and_back() {
        let dir = std::env::temp_dir().join(format!("voxio-files-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap(); let (from, to) = (dir.join("a"), dir.join("b")); let data: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect(); std::fs::write(&from, &data).unwrap(); std::fs::write(dir.join("b.part"), "of somebody else").unwrap(); let no = AtomicBool::new(false); let n = data.len() as u64;
        let (a, mut b) = pair(); let t = std::thread::spawn(move || { let mut v = vec![0; 300_000]; b.read_exact(&mut v).unwrap(); v }); send(a, &from, n, &no, |_| {}).unwrap(); assert_eq!(t.join().unwrap(), data);
        let (a, mut b) = pair(); let d = data.clone(); std::thread::spawn(move || b.write_all(&d).unwrap()); save(a, &to, n, &no, |_| {}).unwrap(); assert_eq!(std::fs::read(&to).unwrap(), data);
        // a line that breaks, and a user who thinks better of it: the old file stays, and nothing half is left
        let (a, mut b) = pair(); std::thread::spawn(move || b.write_all(&[1; 10]).unwrap()); assert_eq!(save(a, &to, n, &no, |_| {}), Err("io")); let (a, _b) = pair(); assert_eq!(save(a, &to, n, &AtomicBool::new(true), |_| {}), Err("stop"));
        assert_eq!(std::fs::read(&to).unwrap(), data); assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3); assert_eq!(std::fs::read(dir.join("b.part")).unwrap(), b"of somebody else"); std::fs::remove_dir_all(&dir).unwrap();
    }
}
