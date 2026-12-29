//! Icons an admin can choose from for channels, groups and the server, so nobody has to search for the logo of a game. None of them is in the
//! app: `packs/*.json` in the `main` branch of this repository, drawn by `tools/packs.py`, asked for when the window with the icons is opened.
//! A pack is one picture with all its icons and a name for each.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};

const PACKS: [&str; 3] = ["games", "signs", "apps"];
const SIDE: u32 = 32;
const MOST: usize = 1000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack { pub cols: u32, pub icons: Vec<(String, String)>, pub sheet: String }

/// The page gets the sheet as a picture it can show, and only if every icon that is named has its place there.
fn read(s: &str) -> Result<Pack> {
    use base64::Engine;
    let mut p: Pack = serde_json::from_str(s)?; let cut = |s: &str, n| s.trim().chars().filter(|c| !c.is_control()).take(n).collect::<String>();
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
pub fn get(name: &str) -> Result<Pack> {
    if !PACKS.contains(&name) { bail!("no such pack"); }
    let ask = |url: String, accept: &str| -> Result<Pack> { let mut s = String::new(); crate::web::get(&url, "vox-io", accept, Some(Duration::from_secs(40)))?.into_reader().take(4 << 20).read_to_string(&mut s)?; read(&s) };
    ask(format!("https://raw.githubusercontent.com/artechio/vox-io/main/packs/{name}.json"), "*/*")
        .or_else(|e| { tracing::warn!("icons {name}: {e}"); ask(format!("https://api.github.com/repos/artechio/vox-io/contents/packs/{name}.json?ref=main"), "application/vnd.github.raw+json") })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_packs_in_the_repository_are_readable() {
        for n in PACKS { let p = read(&std::fs::read_to_string(format!("{}/../packs/{n}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap(); assert!(p.icons.len() > 20 && p.sheet.starts_with("data:image/png;base64,"), "{n}"); }
    }
    #[test]
    fn what_does_not_fit_is_refused() {
        assert!(read("Not Found").is_err()); assert!(read(r#"{"cols":0,"icons":[["a",""]],"sheet":""}"#).is_err()); assert!(read(r#"{"cols":24,"icons":[["a",""]],"sheet":"PHN2Zz4="}"#).is_err()); assert!(get("../support").is_err());
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../../packs/apps.json")).unwrap(); for _ in 0..30 { v["icons"].as_array_mut().unwrap().push(serde_json::json!(["x", ""])); } assert!(read(&v.to_string()).is_err());
    }
}
