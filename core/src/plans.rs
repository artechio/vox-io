//! Templates for a whole server: channels, headings and groups. Ours stand in `templates/index.json` of the `main` branch, so they can grow without an
//! update. People give each other the layout of their servers as a code (`to_code`, `from_code`): names, order and limits, never rights, passwords or addresses.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{io::{Read, Write}, time::Duration};

const ROOMS: usize = 200;
const GROUPS: usize = 40;
const DEEP: u8 = 9;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Both { #[serde(default)] pub fa: String, #[serde(default)] pub en: String }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Voice, Title, /** Only drawn across the list. */ Line }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Room { pub fa: String, pub en: String, #[serde(default)] pub kind: Kind, #[serde(default)] pub ic: String, /** 0: no limit. */ #[serde(default)] pub max: u32, #[serde(default)] pub music: bool, /** How deep below the channel before it. */ #[serde(default)] pub sub: u8, /** A limit of nobody, as signs and news have it. */ #[serde(default)] pub shut: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Group { pub fa: String, pub en: String, #[serde(default)] pub ic: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan { pub id: String, pub fa: String, pub en: String, #[serde(default)] pub ic: String, #[serde(default)] pub about: Both, pub rooms: Vec<Room>, #[serde(default)] pub groups: Vec<Group> }

/// In one line, without signs that cannot be seen or turn the text around.
fn cut(s: &str, n: usize) -> String {
    let s: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !matches!(*c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>().trim().into()
}
/// The page makes them fit for a server; here they are only kept within bounds.
fn tidy(mut p: Plan) -> Option<Plan> {
    p.id = cut(&p.id, 40); p.fa = cut(&p.fa, 60); p.en = cut(&p.en, 60); p.ic = cut(&p.ic, 30); p.about = Both { fa: cut(&p.about.fa, 160), en: cut(&p.about.en, 160) };
    for r in &mut p.rooms { r.fa = cut(&r.fa, 100); r.en = cut(&r.en, 100); r.ic = cut(&r.ic, 30); r.max = r.max.min(9999); }
    for g in &mut p.groups { g.fa = cut(&g.fa, 100); g.en = cut(&g.en, 100); g.ic = cut(&g.ic, 30); }
    p.rooms.truncate(ROOMS * 10); let none = |r: &Room| r.fa.is_empty() || r.en.is_empty();
    for i in 0..p.rooms.len() { if p.rooms[i].kind == Kind::Voice && none(&p.rooms[i]) { let d = p.rooms[i].sub; for r in p.rooms[i + 1..].iter_mut().take_while(|r| r.kind == Kind::Voice && r.sub > d) { r.sub -= 1; } } } // what hung below it goes up
    p.rooms.retain(|r| !r.fa.is_empty() && !r.en.is_empty()); p.rooms.truncate(ROOMS); p.groups.retain(|g| !g.fa.is_empty() && !g.en.is_empty()); p.groups.truncate(GROUPS);
    let mut most = 0; for r in &mut p.rooms { if r.kind == Kind::Voice { r.sub = r.sub.min(most); most = (r.sub + 1).min(DEEP); } else { r.sub = 0; r.max = 0; most = 0; } }
    (!p.rooms.is_empty() || !p.groups.is_empty()).then_some(p)
}
/// What a later version adds and this one does not understand is left out.
fn list(s: &str) -> Result<Vec<Plan>> {
    let v: Value = serde_json::from_str(s)?; let mut l: Vec<Plan> = v["templates"].as_array().context("no templates")?.iter().filter_map(|t| {
        let mut t = t.clone(); if let Some(r) = t.get_mut("rooms").and_then(|r| r.as_array_mut()) { r.retain(|x| serde_json::from_value::<Room>(x.clone()).is_ok()); }
        if let Some(g) = t.get_mut("groups").and_then(|g| g.as_array_mut()) { g.retain(|x| serde_json::from_value::<Group>(x.clone()).is_ok()); }
        serde_json::from_value(t).ok().and_then(tidy)
    }).collect(); l.truncate(40); if l.is_empty() { bail!("no templates"); } Ok(l)
}

/// A template as a text people give to each other; no server is needed between them. The number says which way it is packed.
const MARK: &str = "voxt1.";
/// Name; rooms: how (0-9 how deep, 10 more for better sound, 30 more when nobody may enter; 20 a heading, 21 a line), most people, name; names of the groups.
#[derive(Serialize, Deserialize)]
struct Packed(String, Vec<(u8, u32, String)>, Vec<String>);
pub fn to_code(p: Plan) -> Result<String> {
    use base64::Engine;
    if p.rooms.len() > ROOMS || p.groups.len() > GROUPS { bail!("many"); } let p = tidy(p).context("empty")?; let how = |r: &Room| match r.kind { Kind::Title => 20, Kind::Line => 21, Kind::Voice => r.sub + if r.music { 10 } else { 0 } + if r.shut { 30 } else { 0 } };
    let s = serde_json::to_vec(&Packed(p.en, p.rooms.iter().map(|r| (how(r), r.max, r.en.clone())).collect(), p.groups.into_iter().map(|g| g.en).collect()))?;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best()); z.write_all(&s)?; Ok(format!("{MARK}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish()?)))
}
/// Comes from anybody: words around it and broken lines do no harm, and it is kept within bounds. A piece that is missing is noticed.
pub fn from_code(text: &str) -> Result<Plan> {
    use base64::Engine;
    if text.len() > 400_000 { bail!("too long"); } let own = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_'; let gap = |c: char| c.is_whitespace() || c == '>'; // a quoted mail
    let text: String = text.chars().filter(|c| !matches!(*c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).collect();
    let open = |c: &str| -> Result<Plan> {
        let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(c)?; let mut s = String::new(); flate2::read::ZlibDecoder::new(&b[..]).take(1 << 20).read_to_string(&mut s)?; let Packed(name, rooms, groups) = serde_json::from_str(&s)?;
        let rooms = rooms.into_iter().filter_map(|(how, max, n)| { let (kind, sub, music) = match how { 0..=19 | 30..=49 => (Kind::Voice, how % 10, how / 10 % 3 == 1), 20 => (Kind::Title, 0, false), 21 => (Kind::Line, 0, false), _ => return None }; Some(Room { fa: n.clone(), en: n, kind, sub, max, music, shut: how >= 30, ..Default::default() }) }).collect();
        let name = if cut(&name, 60).is_empty() { "Vox I/O".into() } else { name }; tidy(Plan { id: "shared".into(), fa: name.clone(), en: name, rooms, groups: groups.into_iter().map(|n| Group { fa: n.clone(), en: n, ic: String::new() }).collect(), ..Default::default() }).context("empty")
    };
    // Where it ends nobody says, so one piece after the other is added until it opens.
    let mut tries = 0;
    for (i, _) in text.match_indices(MARK).take(10) {
        let l = &text[i + MARK.len()..]; let l = &l[..l.find(|c| !own(c) && !gap(c)).unwrap_or(l.len())]; let mut c = String::new();
        for w in l.split(gap).filter(|w| !w.is_empty()) { c.push_str(w); tries += 1; if tries > 200 { bail!("no code"); } if let Ok(p) = open(&c) { return Ok(p); } }
    }
    bail!("no code")
}

fn ask<T>(url: &str, accept: &str, read: fn(&str) -> Result<T>) -> Result<T> { let mut s = String::new(); crate::web::get(url, "vox-io", accept, Some(Duration::from_secs(30)))?.into_reader().take(4 << 20).read_to_string(&mut s)?; read(&s) }
pub fn all() -> Result<Vec<Plan>> {
    ask("https://raw.githubusercontent.com/artechio/vox-io/main/templates/index.json", "*/*", list)
        .or_else(|e| { tracing::warn!("templates: {e}"); ask("https://api.github.com/repos/artechio/vox-io/contents/templates/index.json?ref=main", "application/vnd.github.raw+json", list) })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ours_are_whole() {
        let s = include_str!("../../templates/index.json"); let l = list(s).unwrap(); let raw: Value = serde_json::from_str(s).unwrap(); assert_eq!(l.len(), raw["templates"].as_array().unwrap().len());
        for (p, r) in l.iter().zip(raw["templates"].as_array().unwrap()) {
            assert!(p.rooms.len() == r["rooms"].as_array().unwrap().len() && p.groups.len() == r["groups"].as_array().unwrap().len(), "{}", p.id);
            for f in [|r: &Room| r.fa.clone(), |r: &Room| r.en.clone()] { let mut n: Vec<_> = p.rooms.iter().map(|r| (r.kind == Kind::Title, f(r))).collect(); let k = n.len(); assert!(n.iter().all(|x| x.1.chars().count() <= 40)); n.sort(); n.dedup(); assert_eq!(n.len(), k, "{}", p.id); }
            assert!(p.rooms.iter().all(|r| r.kind != Kind::Line && (r.kind == Kind::Title || !r.ic.is_empty())) && p.groups.iter().all(|g| !g.ic.is_empty() && g.fa.chars().count() <= 30));
        }
    }
    #[test]
    fn a_code_brings_everything_back() {
        let r = |en: &str, kind, sub, max, music| Room { fa: "x".into(), en: en.into(), kind, sub, max, music, ..Default::default() }; let g = |n: &str| Group { fa: n.into(), en: n.into(), ic: "Crown".into() };
        let p = Plan { id: "a".into(), fa: "x".into(), en: "بچه‌ها 🎮".into(), rooms: vec![r("Play", Kind::Title, 0, 0, false), r("CS2", Kind::Voice, 0, 5, false), r("تیم ۱", Kind::Voice, 1, 0, true), r("-", Kind::Line, 0, 0, false)], groups: vec![g("Boss")], ..Default::default() };
        let c = to_code(p).unwrap(); let is = |t: &str| { let p = from_code(t).unwrap(); assert_eq!(p.rooms.iter().map(|r| (r.en.as_str(), r.fa.as_str(), r.kind, r.sub, r.max, r.music)).collect::<Vec<_>>(), [("Play", "Play", Kind::Title, 0, 0, false), ("CS2", "CS2", Kind::Voice, 0, 5, false), ("تیم ۱", "تیم ۱", Kind::Voice, 1, 0, true), ("-", "-", Kind::Line, 0, 0, false)]); assert!(p.en == "بچه‌ها 🎮" && p.groups[0].en == "Boss" && p.groups.len() == 1); };
        is(&c); is(&format!("take this:\n{c} and tell me")); is(&format!("«{c}»")); let (a, b) = c.split_at(40); is(&format!("{a}\n  {b}\n")); is(&format!("> {a}\n> {b}\nthanks and have fun")); is(&format!("the voxt1. code {a} no: {c} thanks")); is(&format!("{a}\u{200b}{b}\u{200e}"));
        for t in ["", "voxt1.", "voxt1.AAAA", "voxt2.abc", "hello", &c[..c.len() - 4], &c.replace("voxt1.", "voxt1.x")] { assert!(from_code(t).is_err(), "{t}"); }
        assert!(to_code(Plan::default()).is_err());
        let many = |n: usize| Plan { rooms: (0..n).map(|i| r(&format!("کانال شماره‌ی {i}"), Kind::Voice, 0, 5, false)).collect(), fa: "x".into(), en: "x".into(), ..Default::default() }; assert!(to_code(many(40)).unwrap().len() < 900 && to_code(many(ROOMS + 1)).is_err());
        let p = from_code(&to_code(Plan { rooms: vec![Room { shut: true, ..r("News", Kind::Voice, 0, 0, false) }, Room { shut: true, ..r("a", Kind::Voice, 1, 0, true) }, r("\u{200b}", Kind::Voice, 1, 0, false), r("b", Kind::Voice, 2, 0, false)], fa: "x".into(), en: "x".into(), ..Default::default() }).unwrap()).unwrap();
        assert_eq!(p.rooms.iter().map(|r| (r.en.as_str(), r.sub, r.shut, r.music)).collect::<Vec<_>>(), [("News", 0, true, false), ("a", 1, true, true), ("b", 1, false, false)]);
    }
    #[test]
    fn a_code_of_a_stranger_is_kept_in_bounds() {
        use base64::Engine; let pack = |s: &[u8]| { let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best()); z.write_all(s).unwrap(); format!("{MARK}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap())) };
        let p = from_code(&pack("[\"\\u202e\",[[3,99999999,\"a\\nb\\u202e\"],[9,0,\"c\"],[20,7,\"t\"],[5,0,\"d\"],[77,0,\"later\"],[0,0,\" \"]],[]]".as_bytes())).unwrap();
        assert_eq!(p.rooms.iter().map(|r| (r.en.as_str(), r.sub, r.max)).collect::<Vec<_>>(), [("a b", 0, 9999), ("c", 1, 0), ("t", 0, 0), ("d", 0, 0)]); assert_eq!(p.en, "Vox I/O");
        let many = format!("[\"x\",[{}[0,0,\"z\"]],[]]", "[1,0,\"y\"],".repeat(900)); assert_eq!(from_code(&pack(many.as_bytes())).unwrap().rooms.len(), ROOMS);
        assert!(from_code(&pack(&vec![b' '; 50 << 20])).is_err() && from_code(&pack(b"{}")).is_err() && from_code(&pack(b"[\"x\",[],[]]")).is_err());
    }
    #[test]
    fn a_later_list_does_no_harm() {
        assert!(list(r#"{"templates":[{"id":7},{"id":"a","fa":"a","en":"a","rooms":[{"fa":"x","en":"x","kind":"stage"},{"fa":"y","en":"y","more":1}]}]}"#).unwrap()[0].rooms.len() == 1 && list("{}").is_err());
    }
}
