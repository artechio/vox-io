//! Sounds from myinstants.com. Nothing of it comes with the app: the user searches, listens and takes what they like.
//! The site has no interface for programs, so its pages are read; if they change, the search finds nothing and the site can still be opened.
use crate::{decode, even, web};
use anyhow::{bail, ensure, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{io::Read, path::{Path, PathBuf}, time::Duration};

const SITE: &str = "https://www.myinstants.com";
const PAGE: u64 = 2 << 20;
const CLIP: u64 = 6 << 20;
/// More than that is music, not a joke.
const SECS: usize = 30;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found { pub name: String, pub url: String }

fn get(url: &str, max: u64) -> Result<Vec<u8>> {
    let mut b = vec![]; web::get(url, "Mozilla/5.0 (compatible; vox-io)", "*/*", Some(Duration::from_secs(25)))?.into_reader().take(max + 1).read_to_end(&mut b)?;
    ensure!(b.len() as u64 <= max, "too large"); Ok(b)
}
/// Letters, digits and a few signs; everything else as %XX.
fn code(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// The few entities that names contain.
fn plain(s: &str) -> String {
    let (mut o, mut r) = (String::new(), s);
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]); r = &r[i..];
        let known = r.find(';').filter(|e| *e < 10).and_then(|e| Some((e, match &r[1..e] { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ',
            n => { let n = n.strip_prefix('#')?; char::from_u32(match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? })? } })));
        match known { Some((e, c)) => { o.push(c); r = &r[e + 1..]; } None => { o.push('&'); r = &r[1..]; } }
    }
    o.push_str(r); o.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect()
}
/// A file of the site, never anything else that a page may name.
fn file(path: &str) -> Option<String> {
    let p = path.strip_prefix(SITE).unwrap_or(path);
    let name = p.strip_prefix("/media/sounds/")?; let ok = !name.is_empty() && name.len() < 200 && !name.contains("..") && !name.chars().any(|c| c.is_control() || c.is_whitespace() || "/\\?#'\"<>&".contains(c));
    ok.then(|| format!("{SITE}{p}"))
}
/// Every button of a page says `play('/media/sounds/x.mp3', …)`; the link after it carries the name.
fn read(page: &str) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    for part in page.split("play('").skip(1) {
        let Some(url) = part.split('\'').next().and_then(file) else { continue };
        let name = part.find("instant-link").and_then(|i| part[i..].split_once('>')).and_then(|(_, r)| r.split_once('<')).map(|(n, _)| plain(n)).filter(|n| !n.is_empty());
        let Some(name) = name.or_else(|| Some(plain(page.split_once("<title>")?.1.split_once('<')?.0.split(" - ").next()?)).filter(|n| !n.is_empty())) else { continue };
        if !out.iter().any(|f| f.url == url) { out.push(Found { name, url }); }
    }
    out
}
/// Shelves of the site, asked for as `#memes`.
const SHELVES: [&str; 8] = ["memes", "reactions", "games", "movies", "sound effects", "anime & manga", "viral", "sports"];
/// Where to look: a link to one sound, a shelf, words to search for, or what is popular now.
fn address(q: &str, page: u32) -> String {
    let q = q.trim();
    if let Some(p) = q.split_once("myinstants.com/").map(|(_, p)| p.split(['?', '#']).next().unwrap_or("")).filter(|p| p.contains("instant/") && p.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.%".contains(c)) && !p.contains("..")) { return format!("{SITE}/{p}"); }
    if let Some(s) = q.strip_prefix('#').filter(|s| SHELVES.contains(s)) { return format!("{SITE}/en/categories/{}/us/?page={page}", code(s)); }
    if q.is_empty() { format!("{SITE}/en/index/us/?page={page}") } else { format!("{SITE}/en/search/?name={}&page={page}", code(q)) }
}
/// The site answers "not found" when there is nothing, also for the page after the last one.
pub fn search(q: &str, page: u32) -> Result<Vec<Found>> {
    let r = get(&address(q, page), PAGE);
    if matches!(r.as_ref().map_err(|e| e.downcast_ref::<ureq::Error>()), Err(Some(ureq::Error::Status(404, _)))) { return Ok(vec![]); }
    let one = address(q, 1) == address(q, 2); let mut l = read(&String::from_utf8_lossy(&r?)); if one { l.truncate(if page > 1 { 0 } else { 1 }); } Ok(l)
}

/// For the user: did the site say no, or did nobody answer?
pub fn why(e: &anyhow::Error) -> &'static str { match e.downcast_ref::<ureq::Error>() { Some(ureq::Error::Status(..)) => "refused", Some(_) => "unreachable", None => "broken" } }

/// Where a sound lies once it was fetched. The name says nothing, so a page cannot choose it.
fn place(url: &str, dir: &Path) -> PathBuf { dir.join(Sha256::digest(url.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect::<String>() + ".mp3") }
/// Fetches a sound once; what cannot be played is not kept.
pub fn fetch(url: &str, dir: &Path) -> Result<PathBuf> {
    let Some(url) = file(url) else { bail!("not from there") };
    let to = place(&url, dir); if to.is_file() { return Ok(to); }
    let b = get(&url, CLIP)?; std::fs::create_dir_all(dir)?;
    let tmp = to.with_extension(format!("{:?}.tmp", std::thread::current().id()).replace(['(', ')'], ""));
    let r = std::fs::write(&tmp, b).map_err(anyhow::Error::from).and_then(|_| clip(&tmp)).and_then(|_| Ok(std::fs::rename(&tmp, &to)?));
    if r.is_err() { let _ = std::fs::remove_file(&tmp); } r?; Ok(to)
}
/// A clip as it is played: not too long, not too loud.
pub fn clip(p: &Path) -> Result<Vec<f32>> { let mut x = decode::load_mp3(&p.to_string_lossy(), SECS)?; even::even(&mut x); prompt(&mut x); Ok(x) }
/// Many clips start with silence, some with a second of it; a joke must not wait. Stereo, 48 kHz; 10 ms are left before the first sound.
fn prompt(x: &mut Vec<f32>) { let top = x.iter().fold(0f32, |m, v| m.max(v.abs())); if let Some(i) = x.iter().position(|v| v.abs() > top * 0.02) { x.drain(..(i / 2).saturating_sub(480) * 2); } }
/// Was this file put here by `fetch`? Then it is a stranger's, and is played as it was when the user tried it.
pub fn ours(path: &str) -> bool { let p = Path::new(path); p.parent().and_then(|d| d.file_name()).is_some_and(|d| d == "sounds") && p.extension().is_some_and(|e| e == "mp3") && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_hexdigit())) }
/// What was only listened to does not stay for ever: at the start everything goes that no pad plays.
pub fn sweep(dir: &Path, keep: &[&str]) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() { let p = f.path(); if (ours(&p.to_string_lossy()) || p.extension().is_some_and(|e| e == "tmp")) && !keep.iter().any(|k| Path::new(k).file_name() == p.file_name()) { let _ = std::fs::remove_file(p); } }
}
/// Only files that were put here by `fetch`.
pub fn drop(path: &str, dir: &Path) { let p = Path::new(path); if p.parent() == Some(dir) && p.extension().is_some_and(|e| e == "mp3") { let _ = std::fs::remove_file(p); } }

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: &str = r#"<title>Boom &amp; co - Instant Sound</title><div class="instant"><button class="small-button" onclick="play('/media/sounds/tom-boom_2.mp3', 'loader-1', 'tom-1')" title="Play"></button>
        <a href="/en/instant/tom-1/" class="instant-link link-secondary">Tom&#x27;s  BOOM &amp; more</a></div><button onclick="play('/media/sounds/../../x.mp3')"></button><a class="instant-link">bad</a>
        <button onclick="play('https://evil.example/media/sounds/a.mp3')"></button><a class="instant-link">worse</a><button onclick="play('/media/sounds/tom-boom_2.mp3')"></button><a class="instant-link">again</a>
        <button onclick="play('/media/sounds/b%C3%A9.mp3')"></button>"#;
    #[test]
    fn a_page_gives_names_and_only_its_own_files() {
        let l = read(PAGE); assert_eq!(l.len(), 2, "{l:?}");
        assert_eq!(l[0], Found { name: "Tom's BOOM & more".into(), url: format!("{SITE}/media/sounds/tom-boom_2.mp3") }); assert_eq!(l[1].name, "Boom & co");
        assert!(read("").is_empty() && read("play('").is_empty() && plain("a & b &#0; &#xD800; &").starts_with("a & b"));
    }
    #[test]
    fn words_links_and_nothing() {
        assert_eq!(address(" bruh é&x ", 2), format!("{SITE}/en/search/?name=bruh%20%C3%A9%26x&page=2"));
        assert_eq!(address("#anime & manga", 3), format!("{SITE}/en/categories/anime%20%26%20manga/us/?page=3")); assert!(address("#x", 1).contains("name=%23x"));
        assert_eq!(address("", 1), format!("{SITE}/en/index/us/?page=1"));
        assert_eq!(address("https://www.myinstants.com/en/instant/bruh-1/?a=b", 1), format!("{SITE}/en/instant/bruh-1/"));
        assert!(address("https://x.example/myinstants.com/instant/../../a", 1).starts_with(&format!("{SITE}/en/search/")));
    }
    #[test]
    fn strangers_bring_only_mp3() {
        // A WAV without a sample rate panics in the decoder, also behind an ID3 tag.
        let d = std::env::temp_dir().join(format!("voxio-mp3-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = d.join("a.mp3");
        let mut w = b"RIFF\x64\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\0\0\0\0\0\0\0\0\x02\0\x10\0data\x40\0\0\0".to_vec(); w.extend([1; 64]);
        for x in [w.clone(), [&b"ID3\x03\0\0\0\0\0\0"[..], &w].concat(), b"hello".to_vec()] { std::fs::write(&p, x).unwrap(); assert!(clip(&p).is_err()); }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn silence_before_a_clip_goes() {
        let mut x = vec![0.001f32; 96000]; x.extend([0.5, -0.5].repeat(4800)); prompt(&mut x); assert_eq!(x.len(), 960 + 9600); prompt(&mut x); assert_eq!(x.len(), 960 + 9600);
        let mut n = vec![0f32; 100]; prompt(&mut n); assert_eq!(n.len(), 100); prompt(&mut vec![]);
    }
    #[test]
    fn only_listened_to_goes_at_the_start() {
        let d = std::env::temp_dir().join(format!("voxio-sweep-{}/sounds", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let (a, b) = ("a1".repeat(12) + ".mp3", "b2".repeat(12) + ".mp3");
        for f in [&a[..], &b, "x.tmp", "mine.mp3"] { std::fs::write(d.join(f), "x").unwrap(); }
        sweep(&d, &[&d.join(&a).to_string_lossy()]); assert_eq!([&a[..], &b, "x.tmp", "mine.mp3"].map(|f| d.join(f).exists()), [true, false, false, true]); std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }
    #[test]
    fn only_files_from_here_are_removed() {
        let d = std::env::temp_dir().join(format!("voxio-find-{}", std::process::id())); std::fs::create_dir_all(d.join("in")).unwrap();
        for f in ["a.mp3", "in/b.mp3", "in/c.txt"] { std::fs::write(d.join(f), "x").unwrap(); }
        for f in ["a.mp3", "in/../a.mp3", "in/b.mp3", "in/c.txt"] { drop(&d.join(f).to_string_lossy(), &d.join("in")); }
        assert!(d.join("a.mp3").exists() && !d.join("in/b.mp3").exists() && d.join("in/c.txt").exists());
        assert!(fetch("https://evil.example/a.mp3", &d).is_err()); std::fs::remove_dir_all(d).unwrap();
    }
}
