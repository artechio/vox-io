//! What went wrong in the last run, for a report to the maker of the app. It leaves only after the user agreed, through a small relay
//! (`relay/` in the repository) that puts it where only the maker reads it. What cannot be sent now waits in `reports/`.
use std::{fs, path::{Path, PathBuf}, sync::{Mutex, OnceLock}, time::{Duration, SystemTime}};
use crate::report::clean;

pub const RELAY: &str = "https://logs.artechio.com/";
const TEXT: usize = 40_000;
const WAIT: usize = 5;
const OLD: Duration = Duration::from_secs(14 * 86400);

/// Where the last words of an app that falls go. Not into the log: whoever falls may be holding it.
pub static FELL: OnceLock<PathBuf> = OnceLock::new();
pub fn fell(why: &str) { if let Some(p) = FELL.get() { let _ = fs::write(p, why.chars().take(1500).collect::<String>()); } }

#[derive(Default, Clone)]
pub struct Run { pub log: String, pub fell: String }

fn own(l: &str) -> Option<&str> { let i = l.find(" voxio")?; (i < 45).then(|| l[i..].split_once(": ").map_or("", |x| x.1)) }
/// Stricter than for a report the user reads first: nothing in quotes, no links, no names of hosts but those of the app, and of the libraries only who spoke.
fn strict(text: &str, secrets: &[String]) -> String {
    const KNOWN: &[&str] = &["github.com", "githubusercontent.com", "artechio.com", "myinstants.com"];
    const FILES: &[&str] = &["rs", "js", "json", "dat", "bak", "tmp", "exe", "dll", "txt", "html", "css", "wav", "ini", "localhost"];
    let word = |w: &str| {
        let t = w.trim_matches(|c: char| !c.is_alphanumeric());
        if w.contains("://") && !w.contains("tauri.localhost") { return Some("[link]"); }
        let h = t.split([':', '/']).next().unwrap_or(t).to_lowercase(); let (_, end) = h.rsplit_once('.')?;
        (!FILES.contains(&end) && end.chars().count() > 1 && end.chars().all(char::is_alphabetic) && !KNOWN.iter().any(|k| h == *k || h.ends_with(&format!(".{k}")))).then_some("[address]")
    };
    clean(text, secrets).lines().map(|l| {
        let mut out = String::new(); let mut inside = false;
        for c in l.chars() { if c == '"' { if !inside { out.push_str("\"…\""); } inside = !inside; } else if !inside { out.push(c); } }
        out.split(' ').map(|w| word(w).unwrap_or(w)).collect::<Vec<_>>().join(" ")
    }).collect::<Vec<_>>().join("\n")
}
fn strict_log(log: &str, secrets: &[String]) -> String {
    // The libraries write values of the server as they came, names as well.
    let l: Vec<String> = log.lines().filter_map(|l| if own(l).is_some() { Some(l.to_string()) } else { let mut w = l.split_whitespace(); let (t, k) = (w.next()?, w.next()?); (k == "WARN" || k == "ERROR").then(|| format!("{t} {k} [library]")) }).collect();
    strict(&l.join("\n"), secrets)
}
/// Lines that mean something is broken, not only that the network was slow.
fn bad(m: &str) -> bool {
    if ["voice problem: ", "page: ", "overlay: ", "tray: ", "identities not saved", "old key not", "music.json", "copy of a file", "mic: open, but nothing comes", "microphone state refused"].iter().any(|k| m.starts_with(k)) { return true; }
    if let Some(r) = ["mic: ", "speaker: "].iter().find_map(|k| m.strip_prefix(k)) { return !r.starts_with("open") && !r.starts_with("the chosen one") && !r.contains(" Hz, "); }
    m.strip_prefix("program sound: ").is_some_and(|r| r != "listening" && r != "first sound")
}
/// The talk key was held and nearly nothing was heard.
fn dumb(m: &str) -> bool {
    let of = |a: &str| m.split_once(a)?.1.split(' ').next()?.parse::<f32>().ok();
    m.starts_with("voice: ") && of("key down ").zip(of("silent for ")).is_some_and(|(k, s)| k >= 10.0 && s > k * 0.8)
}
/// The same for the same trouble: numbers do not count.
fn sign(m: &str) -> String {
    let mut o = String::new();
    for c in m.split_whitespace().collect::<Vec<_>>().join(" ").chars() { if !c.is_ascii_digit() { o.push(c); } else if !o.ends_with('#') { o.push('#'); } }
    o.chars().take(100).collect()
}
fn version(r: &Run) -> String { r.log.split_once("Vox I/O ").and_then(|x| x.1.split_whitespace().next()).unwrap_or("?").chars().filter(|c| c.is_ascii_digit() || *c == '.').take(12).collect() }

impl Run {
    /// Everything that went wrong, the worst first.
    pub fn what(&self, secrets: &[String]) -> Vec<String> {
        let mut l = vec![]; if !self.fell.trim().is_empty() { l.push(sign(&format!("fell: {}", strict(&self.fell, secrets)))); }
        for m in self.log.lines().filter_map(own) { let s = if dumb(m) { "talk key without a voice".into() } else if bad(m) { sign(&strict(m, secrets)) } else { continue }; if !l.contains(&s) { l.push(s); } }
        l
    }
    pub fn text(&self, secrets: &[String]) -> String {
        let f = strict(&self.fell, secrets); let l = strict_log(&self.log, secrets);
        cut(&if f.trim().is_empty() { l } else { format!("{l}\n\n{f}") })
    }
}
/// The start says which devices there are, the end what happened.
fn cut(t: &str) -> String {
    let n = t.chars().count(); if n <= TEXT { return t.into(); }
    let (a, b) = (3000, TEXT - 3000); format!("{}\n…\n{}", t.chars().take(a).collect::<String>(), t.chars().skip(n - b).collect::<String>())
}

fn told(dir: &Path) -> Vec<String> { fs::read_to_string(dir.join("told.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
/// What this version has not told yet from this computer: the same trouble every day teaches nothing new.
pub fn fresh(dir: &Path, r: &Run, secrets: &[String]) -> Vec<String> { let t = told(dir); let v = version(r); r.what(secrets).into_iter().filter(|w| !t.contains(&format!("{v} {w}"))).take(5).collect() }
pub fn mark(dir: &Path, r: &Run, what: &[String]) {
    let v = version(r); let mut t = told(dir); t.extend(what.iter().map(|w| format!("{v} {w}"))); let n = t.len().saturating_sub(200); t.drain(..n);
    let _ = fs::create_dir_all(dir).and_then(|_| fs::write(dir.join("told.json"), serde_json::to_string(&t).unwrap_or_default()));
}
pub fn auto(dir: &Path, r: &Run, what: &[String], secrets: &[String]) { mark(dir, r, what); put(dir, "auto", &version(r), what, &r.text(secrets)); }

/// Lays a report down to be sent; more than a few never wait.
pub fn put(dir: &Path, kind: &str, version: &str, what: &[String], text: &str) {
    let what: Vec<String> = what.iter().map(|w| w.chars().take(2000).collect()).collect();
    let body = serde_json::json!({ "app": version, "kind": kind, "what": what, "text": cut(text), "windows": windows() }).to_string();
    let n = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
    let _ = fs::create_dir_all(dir).and_then(|_| fs::write(dir.join(format!("{n}-{kind}.json")), body));
    let l = waiting(dir); for p in &l[..l.len().saturating_sub(WAIT)] { let _ = fs::remove_file(p); }
}
fn waiting(dir: &Path) -> Vec<PathBuf> { let mut l: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("-auto.json") || n.ends_with("-mine.json"))).collect(); l.sort(); l }
/// Switched off: what the user did not send by hand goes away unsent.
pub fn forget(dir: &Path) { for p in waiting(dir) { if p.to_string_lossy().ends_with("-auto.json") { let _ = fs::remove_file(p); } } }

/// Sends what waits. `true` when nothing is left.
pub fn flush(dir: &Path) -> bool { flush_by(dir, |b| crate::web::post(RELAY, "VoxIO", b)) }
fn flush_by(dir: &Path, send: impl Fn(&str) -> Result<(), ureq::Error>) -> bool {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for p in waiting(dir) {
        let old = fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > OLD);
        let Some(b) = fs::read_to_string(&p).ok().filter(|_| !old) else { let _ = fs::remove_file(&p); continue };
        match send(&b) {
            // The relay looked at it and does not want it: asking again changes nothing.
            Ok(()) | Err(ureq::Error::Status(400 | 413, _)) => { let _ = fs::remove_file(&p); }
            Err(e) => { tracing::warn!("report not sent: {}", match e { ureq::Error::Status(n, _) => n.to_string(), e => e.kind().to_string() }); return false; }
        }
    }
    true
}

#[cfg(windows)]
fn windows() -> String {
    use windows_sys::{core::w, Win32::System::Registry::HKEY_LOCAL_MACHINE};
    crate::machine::text(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), w!("CurrentBuild")).unwrap_or_default()
}
#[cfg(not(windows))]
fn windows() -> String { String::new() }

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "2026-12-26T02:14:19.289530Z  WARN voxio_core::";
    fn run(l: &[&str]) -> Run { Run { log: format!("2026-12-26T02:14:19.289530Z  WARN voxio: Vox I/O 0.26.0 started\n{}", l.iter().map(|m| format!("{T}net: {m}\n")).collect::<String>()), fell: String::new() } }
    #[test]
    fn only_what_is_broken_counts() {
        let quiet = run(&["mic: open", "speaker: the chosen one is not there, the default is open", "mic: Microphone at 48000 Hz, 2 channels, f32", "program sound: first sound", "update check: x", "voice: 5 sent, 0 held; sending mode Ptt, key down 40.0 s, silent for 3.0 s of it"]); assert!(quiet.what(&[]).is_empty());
        let mut r = run(&["mic: device 12 is gone", "mic: device 9 is gone", "voice: 5 sent; key down 40.0 s, silent for 39.0 s of it", "page: x is null (app.js:12:3)"]); r.fell = "panicked at core/src/net.rs:12:3:\nno \"Nick\"".into();
        assert_eq!(r.what(&[]), ["fell: panicked at core/src/net.rs:#:#: no \"…\"", "mic: device # is gone", "talk key without a voice", "page: x is null (app.js:#:#)"]);
    }
    #[test]
    fn nothing_private_goes_by_itself() {
        let r = run(&["voice problem: no way to play.friends.ir:9987 or voice.example.org, 203.0.113.7, https://a.b/c?key=1 as \"Nick Name\"", "web: raw.githubusercontent.com in net.rs"]);
        let r = Run { log: r.log + "2026-12-26T02:14:19.289530Z  WARN Connection{id=1}: tsclientlib: Unreadable value client_nickname=Nora\n  second line Nora", ..r }; let t = r.text(&[]);
        for x in ["friends", "example", "203.", "key=1", "Nick", "Nora"] { assert!(!t.contains(x), "{x} in {t}"); }
        assert!(t.contains("0.26.0") && t.contains("raw.githubusercontent.com in net.rs") && t.contains("[library]"), "{t}");
    }
    #[test]
    fn it_is_told_once_and_waits_for_a_way() {
        let d = std::env::temp_dir().join(format!("voxio_reports_{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        let r = run(&["voice problem: x"]); let w = fresh(&d, &r, &[]); assert_eq!(w.len(), 1); auto(&d, &r, &w, &[]); assert!(fresh(&d, &r, &[]).is_empty());
        assert_eq!(fresh(&d, &Run { log: r.log.replace("0.26.0", "0.27.0"), ..r.clone() }, &[]).len(), 1);
        let no = |n: u16| Err(ureq::Error::Status(n, ureq::Response::new(n, "x", "").unwrap()));
        assert!(!flush_by(&d, |_| no(503)) && waiting(&d).len() == 1); std::thread::sleep(Duration::from_millis(3)); put(&d, "mine", "0.26.0", &["y".into()], &"ä".repeat(TEXT * 2)); forget(&d); assert_eq!(waiting(&d).len(), 1);
        assert!(flush_by(&d, |b| { let v: serde_json::Value = serde_json::from_str(b).unwrap(); assert!(v["kind"] == "mine" && v["app"] == "0.26.0" && v["text"].as_str().unwrap().chars().count() <= TEXT + 3); Ok(()) }) && waiting(&d).is_empty());
        for _ in 0..9 { put(&d, "mine", "", &[], ""); std::thread::sleep(Duration::from_millis(3)); } assert_eq!(waiting(&d).len(), WAIT); assert!(flush_by(&d, |_| no(400)) && waiting(&d).is_empty()); let _ = fs::remove_dir_all(&d);
    }
}
