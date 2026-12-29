//! Templates for a whole server: channels, headings and groups. Ours stand in `templates/index.json` of the `main` branch, so they can grow without an
//! update. A template of Discord is read by its link (public, without an account); only its layout is taken: names, order, limits, never the rights.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{io::Read, time::Duration};

const ROOMS: usize = 200;
const GROUPS: usize = 40;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Both { #[serde(default)] pub fa: String, #[serde(default)] pub en: String }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Voice, Title, Text }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Room { pub fa: String, pub en: String, #[serde(default)] pub kind: Kind, #[serde(default)] pub ic: String, /** 0: no limit. */ #[serde(default)] pub max: u32, #[serde(default)] pub music: bool, #[serde(default)] pub topic: String }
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
    for r in &mut p.rooms { r.fa = cut(&r.fa, 100); r.en = cut(&r.en, 100); r.ic = cut(&r.ic, 30); r.topic = cut(&r.topic, 200); r.max = r.max.min(9999); }
    for g in &mut p.groups { g.fa = cut(&g.fa, 100); g.en = cut(&g.en, 100); g.ic = cut(&g.ic, 30); }
    p.rooms.retain(|r| !r.fa.is_empty() && !r.en.is_empty()); p.rooms.truncate(ROOMS); p.groups.retain(|g| !g.fa.is_empty() && !g.en.is_empty()); p.groups.truncate(GROUPS);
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

/// The code in `discord.new/…`, `discord.com/template/…`, or the code alone.
fn code(link: &str) -> Option<String> {
    let s = link.trim(); let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s); let s = s.strip_prefix("www.").unwrap_or(s); let s = s.split(['?', '#']).next()?.trim_end_matches('/');
    let c = ["discord.new/", "discord.com/template/", "discordapp.com/template/"].iter().find_map(|p| s.strip_prefix(p)).unwrap_or(s);
    ((2..=40).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| c.into())
}
fn discord(s: &str) -> Result<Plan> {
    let v: Value = serde_json::from_str(s)?; let g = &v["serialized_source_guild"]; let text = |v: &Value| v.as_str().unwrap_or_default().to_owned(); let num = |v: &Value| v.as_i64().or_else(|| v.as_str()?.parse().ok());
    let all = g["channels"].as_array().context("no channels")?; let kind = |c: &Value| num(&c["type"]).unwrap_or(-1);
    // 2 and 13 are heard, 0, 5, 15 and 16 are written; threads and whatever comes later are left out.
    let room = |c: &Value| { let n = text(&c["name"]); let k = match kind(c) { 2 | 13 => Kind::Voice, 0 | 5 | 15 | 16 => Kind::Text, 4 => Kind::Title, _ => return None }; Some(Room { fa: n.clone(), en: n, kind: k, max: if k == Kind::Voice { num(&c["user_limit"]).unwrap_or(0).clamp(0, 9999) as u32 } else { 0 }, topic: text(&c["topic"]), ..Default::default() }) };
    // As it looks there: first what is in no category, in each the written ones before the others.
    let under = |p: Option<i64>| { let mut l: Vec<&Value> = all.iter().filter(|c| kind(c) != 4 && num(&c["parent_id"]) == p).collect(); l.sort_by_key(|c| (matches!(kind(c), 2 | 13), num(&c["position"]).unwrap_or(0))); l };
    let mut rooms: Vec<Room> = under(None).into_iter().filter_map(room).collect(); let mut cats: Vec<&Value> = all.iter().filter(|c| kind(c) == 4).collect(); cats.sort_by_key(|c| num(&c["position"]).unwrap_or(0));
    for c in cats { rooms.extend(room(c)); if let Some(id) = num(&c["id"]) { rooms.extend(under(Some(id)).into_iter().filter_map(room)); } }
    // The first one is everybody.
    let groups = g["roles"].as_array().map(|l| l.iter().filter(|r| num(&r["id"]) != Some(0) && r["name"] != "@everyone").map(|r| { let n = text(&r["name"]); Group { fa: n.clone(), en: n, ic: String::new() } }).collect()).unwrap_or_default();
    let name = Some(text(&v["name"])).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Discord".into()); let about = text(&v["description"]);
    tidy(Plan { id: "discord".into(), fa: name.clone(), en: name, ic: String::new(), about: Both { fa: about.clone(), en: about }, rooms, groups }).context("empty")
}

fn ask<T>(url: &str, accept: &str, read: fn(&str) -> Result<T>) -> Result<T> { let mut s = String::new(); crate::web::get(url, "vox-io", accept, Some(Duration::from_secs(30)))?.into_reader().take(4 << 20).read_to_string(&mut s)?; read(&s) }
pub fn all() -> Result<Vec<Plan>> {
    ask("https://raw.githubusercontent.com/artechio/vox-io/main/templates/index.json", "*/*", list)
        .or_else(|e| { tracing::warn!("templates: {e}"); ask("https://api.github.com/repos/artechio/vox-io/contents/templates/index.json?ref=main", "application/vnd.github.raw+json", list) })
}
/// Says in one word why not: `link`, `gone`, or `net` (Discord is blocked in some countries).
pub fn from_link(link: &str) -> Result<Plan, &'static str> {
    let c = code(link).ok_or("link")?;
    ask(&format!("https://discord.com/api/v10/guilds/templates/{c}"), "application/json", discord).map_err(|e| { tracing::warn!("template of Discord: {e}"); match e.downcast_ref::<ureq::Error>() { Some(ureq::Error::Status(404, _)) => "gone", _ => "net" } })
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
            assert!(p.rooms.iter().all(|r| r.kind != Kind::Text && (r.kind == Kind::Title || !r.ic.is_empty())) && p.groups.iter().all(|g| !g.ic.is_empty() && g.fa.chars().count() <= 30));
        }
    }
    #[test]
    fn links_of_discord() {
        for l in ["https://discord.new/hgM48av5Q69A", "discord.new/hgM48av5Q69A/", " https://discord.com/template/hgM48av5Q69A?x=1", "hgM48av5Q69A"] { assert_eq!(code(l).as_deref(), Some("hgM48av5Q69A"), "{l}"); }
        for l in ["", "https://evil.example/hgM48av5Q69A", "https://discord.gg/abc", "../../users", "a b", "discord.new/a%2fb"] { assert_eq!(code(l), None, "{l}"); }
    }
    #[test]
    fn a_template_of_discord_becomes_a_plan() {
        let s = r#"{"code":"x","name":"My  Server","description":null,"serialized_source_guild":{"name":"g","roles":[{"id":0,"name":"@everyone"},{"id":1,"name":"Mods","permissions":"8"}],"channels":[
          {"id":5,"type":2,"name":"🎮 Game","position":0,"user_limit":5,"parent_id":3},{"id":3,"type":4,"name":"Voice","position":1,"parent_id":null},{"id":1,"type":4,"name":"Text","position":0},{"id":2,"type":0,"name":"general","position":0,"parent_id":1,"topic":"hi\nthere"},
          {"id":6,"type":13,"name":"Stage","position":1,"parent_id":3},{"id":7,"type":99,"name":"new","position":1,"parent_id":3},{"id":8,"type":2,"name":"Top","position":3,"parent_id":null},{"id":9,"type":0,"name":"notes","position":5,"parent_id":3}]}}"#;
        let p = discord(s).unwrap(); let n: Vec<_> = p.rooms.iter().map(|r| (r.en.as_str(), r.kind, r.max)).collect();
        assert_eq!(n, [("Top", Kind::Voice, 0), ("Text", Kind::Title, 0), ("general", Kind::Text, 0), ("Voice", Kind::Title, 0), ("notes", Kind::Text, 0), ("🎮 Game", Kind::Voice, 5), ("Stage", Kind::Voice, 0)]);
        assert!(p.en == "My Server" && p.rooms[2].topic == "hi there" && p.groups.len() == 1 && p.groups[0].en == "Mods"); assert!(!serde_json::to_string(&p).unwrap().contains("permissions"));
        assert!(discord("{}").is_err() && discord(r#"{"serialized_source_guild":{"channels":[]}}"#).is_err());
        assert!(list(r#"{"templates":[{"id":7},{"id":"a","fa":"a","en":"a","rooms":[{"fa":"x","en":"x","kind":"stage"},{"fa":"y","en":"y","more":1}]}]}"#).unwrap()[0].rooms.len() == 1 && list("{}").is_err());
    }
}
