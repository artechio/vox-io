//! Icons an admin can choose from for channels, groups and the server, so nobody has to search for the logo of a game. None of them is in the
//! app: `packs/*.json` in the `main` branch of this repository, drawn by `tools/packs.py`, asked for when the window with the icons is opened.
//! A pack is one picture with all its icons and a name for each. `packs/index.json` says which packs there are, so a new one needs no update.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};

const SIDE: u32 = 32;
const MOST: usize = 1000;

/// Packs of one kind. `ink`: only shapes, which the page draws in the colour of its theme. `names`: the names of channels are compared with it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Set { pub id: String, pub fa: String, pub en: String, #[serde(default)] pub ink: bool, pub packs: Vec<Part> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part { pub id: String, pub fa: String, pub en: String, #[serde(default)] pub names: bool }
#[derive(Deserialize)]
struct Index { sets: Vec<serde_json::Value> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack { pub cols: u32, pub icons: Vec<(String, String)>, pub sheet: String }

fn cut(s: &str, n: usize) -> String { s.trim().chars().filter(|c| !c.is_control()).take(n).collect() }
/// The name of a pack is part of an address, so it is nothing but small letters, digits and hyphens.
fn plain(id: &str) -> bool { (1..=30).contains(&id.len()) && id != "index" && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') }
/// What a later version adds and this one does not understand is left out.
fn list(s: &str) -> Result<Vec<Set>> {
    let mut l: Vec<Set> = serde_json::from_str::<Index>(s)?.sets.into_iter().filter_map(|mut v| {
        if let Some(p) = v.get_mut("packs").and_then(|p| p.as_array_mut()) { p.retain(|x| serde_json::from_value::<Part>(x.clone()).is_ok()); }
        serde_json::from_value(v).ok()
    }).collect(); let mut seen = std::collections::HashSet::new();
    for s in &mut l { s.fa = cut(&s.fa, 24); s.en = cut(&s.en, 24); s.packs.retain(|p| plain(&p.id) && seen.insert(p.id.clone())); s.packs.truncate(12); for p in &mut s.packs { p.fa = cut(&p.fa, 24); p.en = cut(&p.en, 24); } }
    l.retain(|s| plain(&s.id) && s.id != "own" && !s.packs.is_empty()); l.truncate(6); if l.is_empty() { bail!("no packs"); }
    Ok(l)
}

/// The page gets the sheet as a picture it can show, and only if every icon that is named has its place there.
fn read(s: &str) -> Result<Pack> {
    use base64::Engine;
    let mut p: Pack = serde_json::from_str(s)?;
    if p.icons.is_empty() || p.icons.len() > MOST || !(1..=64).contains(&p.cols) { bail!("size"); }
    let b = base64::engine::general_purpose::STANDARD.decode(&p.sheet)?;
    // The size stands in the first part of every PNG.
    let at = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap())); let rows = (p.icons.len() as u32).div_ceil(p.cols);
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") || at(16) != Some(p.cols * SIDE) || at(20) != Some(rows * SIDE) { bail!("sheet"); }
    p.sheet = crate::net::picture(&b).context("not a picture")?;
    for (n, w) in &mut p.icons { *n = cut(n, 60); *w = cut(w, 200); }
    Ok(p)
}

/// Two addresses of the same file: one of them is sometimes blocked or asked too often.
fn fetch<T>(name: &str, read: fn(&str) -> Result<T>) -> Result<T> {
    let ask = |url: String, accept: &str| -> Result<T> { let mut s = String::new(); crate::web::get(&url, "vox-io", accept, Some(Duration::from_secs(40)))?.into_reader().take(4 << 20).read_to_string(&mut s)?; read(&s) };
    ask(format!("https://raw.githubusercontent.com/artechio/vox-io/main/packs/{name}.json"), "*/*")
        .or_else(|e| { tracing::warn!("icons {name}: {e}"); ask(format!("https://api.github.com/repos/artechio/vox-io/contents/packs/{name}.json?ref=main"), "application/vnd.github.raw+json") })
}
pub fn get(name: &str) -> Result<Pack> { if !plain(name) { bail!("no such pack"); } fetch(name, read) }
pub fn sets() -> Result<Vec<Set>> { fetch("index", list) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_packs_in_the_repository_are_readable() {
        let l = list(include_str!("../../packs/index.json")).unwrap(); assert!(l.len() == 3 && l[0].ink && !l[1].ink);
        for n in l.iter().flat_map(|s| &s.packs).map(|p| &p.id) { let p = read(&std::fs::read_to_string(format!("{}/../packs/{n}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap(); assert!(p.icons.len() > 20 && p.sheet.starts_with("data:image/png;base64,"), "{n}"); }
    }
    #[test]
    fn what_does_not_fit_is_refused() {
        assert!(read("Not Found").is_err()); assert!(read(r#"{"cols":0,"icons":[["a",""]],"sheet":""}"#).is_err()); assert!(read(r#"{"cols":24,"icons":[["a",""]],"sheet":"PHN2Zz4="}"#).is_err()); for n in ["../support", "index", "", "Games", "a?b", "a/b"] { assert!(get(n).is_err(), "{n}"); }
        // What a later version may add does not take the rest away.
        let l = list(r#"{"new":1,"sets":[{"id":7},{"id":"b","fa":"ب","en":"B","more":[],"packs":[{"id":"x","fa":"x","en":"x","names":"?"},{"id":"y","fa":"y","en":"y","size":64}]},{"id":"b2","packs":{}}]}"#).unwrap(); assert!(l.len() == 1 && l[0].packs.len() == 1 && l[0].packs[0].id == "y");
        assert!(list("{}").is_err()); assert!(list(r#"{"sets":[{"id":"a","fa":"","en":"","packs":[{"id":"../x","fa":"","en":""}]}]}"#).is_err());
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../../packs/apps.json")).unwrap(); for _ in 0..30 { v["icons"].as_array_mut().unwrap().push(serde_json::json!(["x", ""])); } assert!(read(&v.to_string()).is_err());
    }
}
