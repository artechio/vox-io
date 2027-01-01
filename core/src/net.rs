//! One server connection: state snapshots, chat, moving around, voice in and out.
use crate::{audio::Shared, blame::Blame, desk::{self, Desk}, face::Faces, files::{self, Files}, game, icons::{real, Icons}, shots::{self, Job, Shots}, why, Emit};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{atomic::Ordering::Relaxed, Arc};
use std::time::Duration;
use tokio::{io::AsyncReadExt, sync::mpsc};
use tsclientlib::messages::c2s;
use tsclientlib::{
    audio::Error as AudioError, data, events::{Event, ExtraInfo, PropertyId, PropertyValue}, messages::s2c::InMessage, prelude::*, ChannelGroupId, ChannelId, ChannelType, ClientId, ClientType, Codec, GroupType, MaxClients, Reason, ServerGroupId, Connection, DisconnectOptions, Error,
    Identity, MessageTarget, OutCommandExt, StreamItem, TemporaryDisconnectReason,
};
use tsproto_packets::packets::{AudioData, CodecType};

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct ConnectReq { pub address: String, pub nickname: String, pub password: String, pub channel: String, pub identity: String }

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum NetCmd {
    Join { channel: u64, #[serde(default)] password: String },
    /// The line is gone: try again at once, without waiting for the next turn.
    Now,
    /// With a number the page hears whether it got through ("through") or not ("said").
    Say { target: String, #[serde(default)] id: u16, text: String, #[serde(default)] no: Option<u32> },
    Poke { id: u16, text: String },
    Away { on: bool, #[serde(default)] text: String },
    Rename { name: String },
    Volume { id: u16, volume: f32 },
    /// Noise removal for one person; none means the general setting.
    Clean { id: u16, on: Option<bool> },
    /// Make a dull voice clear.
    Bright { id: u16, on: bool },
    /// The soundboard of one person, for these ears only.
    Board { id: u16, on: bool },
    /// The user's own voice comes back from this person and is left out.
    Undo { id: u16, on: Option<bool> },
    // Moderation. The server decides who may; a refusal comes back as an error.
    Kick { id: u16, server: bool, #[serde(default)] text: String },
    /// Zero seconds is for good.
    Ban { id: u16, secs: u32, #[serde(default)] text: String },
    Move { id: u16, channel: u64, #[serde(default)] password: String },
    Group { id: u16, group: u64, on: bool },
    ChannelGroup { id: u16, group: u64 },
    Describe { id: u16, text: String },
    Grant { id: u16, on: bool },
    Complain { id: u16, text: String },
    Info { id: u16 },
    /// Asks for the right to talk where it is needed, or takes that back.
    Beg { on: bool, #[serde(default)] text: String },
    /// A sign beside the name; people can whisper to all who have it.
    Commander { on: bool },
    /// Everything about the server itself, answered with the number.
    Admin { no: u32, ask: desk::Ask },
    /// A picture into the chat of the channel; `data` is a data URL.
    Picture { no: u32, data: String, #[serde(default)] password: String },
    /// A picture somebody else sent there.
    Look { key: String, channel: u64, path: String, #[serde(default)] password: String },
    /// Icons to choose from; those of channels and groups come by themselves.
    Icons { ids: Vec<u32> },
    /// A new icon for the server; `data` is a data URL.
    IconPut { no: u32, data: String },
    FileStop { no: u32 },
    /// The page never names a place on the disk: the window of Windows does.
    #[serde(skip)] File(files::Job),
    /// An admin key ("privilege key").
    Key { token: String },
    #[serde(skip)] Mutes,
    #[serde(skip)] Game,
    #[serde(skip)] Face,
    #[serde(skip)] Quit,
}

/// Loads a saved identity, or makes one. The second value is what should be saved.
pub fn identity(s: &str) -> (Identity, String) {
    let i = match serde_json::from_str::<Identity>(s) {
        Ok(i) => match RAISED.lock().unwrap().iter().find(|r| same(r, &i) && r.level() > i.level()) { Some(r) => r.clone(), None => return (i, s.to_string()) },
        Err(_) => Identity::create(),
    };
    let s = serde_json::to_string(&i).unwrap_or_default();
    (i, s)
}

/// Identities a server wanted a higher security level of. The work takes minutes, so it is done once: `identity` gives the better one back
/// for the old one, and whoever keeps the file is told by `ON_RAISED` to go through what is saved.
static RAISED: std::sync::Mutex<Vec<Identity>> = std::sync::Mutex::new(Vec::new());
pub static ON_RAISED: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
fn same(a: &Identity, b: &Identity) -> bool { a.key().to_short() == b.key().to_short() }
fn raised(i: &Identity) {
    { let mut r = RAISED.lock().unwrap(); r.retain(|o| !same(o, i)); r.push(i.clone()); }
    tracing::warn!("identity raised to level {}", i.level()); if let Some(f) = ON_RAISED.get() { f(); }
}

pub fn err_code(e: &Error) -> (String, String) {
    let c = match e {
        Error::ConnectTs(t) => format!("{t:?}"),
        Error::CommandError(c) => format!("{:?}", c.error),
        Error::ConnectFailed { errors, .. } => {
            // Nothing was even tried: the name leads nowhere.
            return errors.iter().map(err_code).find(|c| c.0 != "Timeout").unwrap_or((if errors.is_empty() { "NotFound" } else { "Timeout" }.into(), e.to_string()));
        }
        Error::ResolveAddress(_) => "BadAddress".into(),
        Error::Connect(_) | Error::ConnectionFailed(_) | Error::InitserverTimeout | Error::InitserverWait(_) => "Timeout".into(),
        Error::IdentityLevel(_) | Error::IdentityLevelIncreaseFailedThread => "IdentityLevel".into(),
        _ => "Other".into(),
    };
    (c, e.to_string())
}

pub fn options(r: &ConnectReq, id: Identity) -> tsclientlib::ConnectOptions {
    let mut o = Connection::build(r.address.trim().to_string()).name(r.nickname.trim().to_string()).identity(id);
    if let Some(n) = crate::machine::number() { o = o.hardware_id(n); }
    if !r.password.is_empty() { o = o.password(r.password.clone()); }
    if !r.channel.is_empty() { o = o.channel(r.channel.clone()); }
    o
}

/// Channels in display order: TeamSpeak stores "the channel above me" instead of an index.
pub fn ordered(chs: &HashMap<ChannelId, data::Channel>) -> Vec<(ChannelId, u32)> {
    let mut by: HashMap<(ChannelId, ChannelId), Vec<ChannelId>> = HashMap::new();
    for c in chs.values() { by.entry((c.parent, c.order)).or_default().push(c.id); }
    let mut out = Vec::with_capacity(chs.len());
    let mut stack = vec![(ChannelId(0), ChannelId(0), 0u32)];
    let mut seen = std::collections::HashSet::new();
    while let Some((parent, prev, d)) = stack.pop() {
        let Some(mut v) = by.remove(&(parent, prev)) else { continue };
        v.sort_by_key(|c| c.0);
        for id in v.into_iter().rev() {
            if !seen.insert(id) { continue; }
            // pushed in reverse: the channel itself, its children, then its next sibling
            stack.push((parent, id, d));
            stack.push((id, ChannelId(0), d + 1));
            out.push((id, d));
        }
    }
    // Broken links must not hide a channel.
    let mut rest: Vec<_> = chs.keys().filter(|c| !seen.contains(c)).copied().collect();
    rest.sort_by_key(|c| c.0);
    out.extend(rest.into_iter().map(|c| (c, 0)));
    out
}

const ICON_MAX: u64 = 1 << 20;
/// Pixels a side: an icon is drawn small, and the server may change it often.
const ICON_SIDE: u32 = 1024;
const ICON_REST: Duration = Duration::from_secs(5);
/// A picture the page may show, or nothing. The type is read from the bytes, never taken from the server, and so is the size.
pub fn picture(b: &[u8]) -> Option<String> {
    use base64::Engine;
    let t = if b.starts_with(b"\x89PNG\r\n\x1a\n") { "png" } else if b.starts_with(b"\xff\xd8\xff") { "jpeg" } else if b.starts_with(b"GIF8") { "gif" } else { return None };
    if !crate::face::fits(b) { return None; }
    Some(format!("data:image/{t};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

fn tag(sh: &Shared) -> String { let raw = sh.cfg.lock().unwrap().noise == "off"; game::tag(sh.game.lock().unwrap().as_ref(), raw) }
/// Vox I/O says so when it connects; other clients leave the field empty.
fn is_vox(c: &data::Client) -> bool { game::is_vox(&c.metadata) }

/// Which groups there are now. The library only ever adds some, so what the last list did not have is gone. A list may come in pieces.
#[derive(Default)]
struct Groups { s: Vec<u64>, c: Vec<u64>, at: [Option<std::time::Instant>; 2] }
impl Groups {
    /// The events of one message.
    fn hear(&mut self, evs: &[Event]) {
        self.put(0, evs.iter().filter_map(|e| match e { Event::PropertyAdded { id: PropertyId::ServerGroup(g), .. } => Some(g.0), _ => None }).collect());
        self.put(1, evs.iter().filter_map(|e| match e { Event::PropertyAdded { id: PropertyId::ChannelGroup(g), .. } => Some(g.0), _ => None }).collect());
    }
    /// One that is there already means that the list starts again, however soon.
    fn put(&mut self, k: usize, ids: Vec<u64>) {
        if ids.is_empty() { return; } let l = if k == 0 { &mut self.s } else { &mut self.c }; if self.at[k].is_none_or(|t| t.elapsed() > Duration::from_secs(1)) || ids.iter().any(|i| l.contains(i)) { l.clear(); }
        self.at[k] = Some(std::time::Instant::now()); l.extend(ids);
    }
}
/// The group an admin puts the commander of a team into; the same name stands in `ui/allow.js`. The star everybody can give themselves where the server allows it, so it does not count here.
const BOSS: &str = "Vox: commander";
/// An admin is who has the role for it on a TeamSpeak server, Server Admin or that of ServerQuery (his rule; a moderator who may ban is none). Many servers give that group
/// another name, so it is known by the right to change the server, `b_virtualserver_modify_name`, which no other role has by default. The server tells us by itself
/// what we may, also after every change.
const ADMIN: u32 = 52;
fn is_boss(s: &data::Connection, c: &data::Client) -> bool { c.server_groups.iter().filter_map(|g| s.server_groups.get(g)).any(|g| g.group_type == GroupType::Regular && g.name == BOSS) }
/// Whom a whisper of ours may reach: an admin everybody (None), a commander the other commanders and their own channel, anybody else their own channel.
fn reach(s: &data::Connection, admin: bool) -> Option<std::collections::HashSet<u16>> {
    if admin { return None; } let me = s.clients.get(&s.own_client); let boss = me.is_some_and(|c| is_boss(s, c));
    Some(s.clients.values().filter(|c| c.id != s.own_client && (me.is_some_and(|m| m.channel == c.channel) || boss && is_boss(s, c))).map(|c| c.id.0).collect())
}
/// `sure`: the server had the time to say which channels we may look into.
fn snapshot(con: &Connection, now: &Groups, sure: bool, admin: bool) -> Option<Value> {
    let s = con.get_state().ok()?; let here = s.clients.get(&s.own_client).map(|c| c.channel);
    let channels: Vec<Value> = ordered(&s.channels).into_iter().filter_map(|(id, depth)| {
        let c = s.channels.get(&id)?;
        Some(json!({ "id": id.0.to_string(), "name": c.name, "depth": depth, "topic": c.topic, "rule": c.phonetic_name, "locked": c.has_password.unwrap_or(false),
            "talkPower": c.needed_talk_power.unwrap_or(0), "parent": c.parent.0.to_string(), "order": c.order.0.to_string(),
            "kind": match c.channel_type { ChannelType::Permanent => "perm", ChannelType::SemiPermanent => "semi", ChannelType::Temporary => "temp" }, "first": c.is_default.unwrap_or(false),
            "max": match c.max_clients { Some(MaxClients::Limited(n)) => n as i32, _ => -1 }, "dark": sure && !c.subscribed && Some(id) != here, "music": c.codec == Codec::OpusMusic, "quality": c.codec_quality, "icon": c.icon.map(|i| i.0).filter(|i| real(*i)) }))
    }).collect();
    let mut clients: Vec<Value> = s.clients.values().filter(|c| matches!(c.client_type, ClientType::Normal)).map(|c| {
        let groups: Vec<&str> = c.server_groups.iter().filter_map(|g| s.server_groups.get(g)).filter(|g| g.name != "Guest" && g.name != "Normal").map(|g| g.name.as_str()).collect();
        let g = game::read(&c.metadata);
        json!({ "id": c.id.0, "db": c.database_id.0, "name": c.name, "channel": c.channel.0.to_string(), "uid": c.uid.as_ref().map(|u| u.to_string()),
            "mic": !c.input_muted && c.input_hardware_enabled, "ears": !c.output_muted && c.output_hardware_enabled,
            "away": c.away_message, "rec": c.is_recording, "groups": groups, "gids": c.server_groups.iter().map(|g| g.0).collect::<Vec<_>>(), "cg": c.channel_group.0, "desc": c.description, "country": c.country_code, "power": c.talk_power, "first": c.is_priority_speaker, "boss": is_boss(s, c), "star": c.is_channel_commander, "granted": c.talk_power_granted, "begs": c.talk_power_request.as_ref().map(|r| r.message.clone()), "vox": is_vox(c), "raw": game::is_raw(&c.metadata), "face": (!c.avatar_hash.is_empty()).then_some(&c.avatar_hash), "bot": c.metadata == "vox-io-bot", "game": g.as_ref().map(|g| &g.name), "app": g.as_ref().and_then(|g| g.app) })
    }).collect();
    clients.sort_by_key(|c| c["name"].as_str().unwrap_or("").to_lowercase());
    let mut sg: Vec<_> = s.server_groups.values().filter(|g| g.group_type == GroupType::Regular && now.s.contains(&g.id.0)).collect();
    sg.sort_by_key(|g| (g.sort_id, g.id.0));
    let mut cg: Vec<_> = s.channel_groups.values().filter(|g| g.group_type == GroupType::Regular && now.c.contains(&g.id.0)).collect();
    cg.sort_by_key(|g| (g.sort_id, g.id.0));
    Some(json!({ "sgroups": sg.iter().map(|g| json!({ "id": g.id.0, "name": g.name, "kept": g.is_permanent, "shut": g.needed_member_add_power > 0 && g.needed_member_remove_power.unwrap_or(0) > 0, "icon": real(g.icon.0).then_some(g.icon.0) })).collect::<Vec<_>>(), "cgroups": cg.iter().map(|g| json!({ "id": g.id.0, "name": g.name, "icon": real(g.icon.0).then_some(g.icon.0) })).collect::<Vec<_>>(), "mail": s.clients.get(&s.own_client).map_or(0, |c| c.unread_messages), "first": { "s": s.server.default_server_group.0, "c": s.server.default_channel_group.0 }, "banner": (!s.server.hostbanner_gfx_url.is_empty()).then(|| json!({ "gfx": s.server.hostbanner_gfx_url, "link": s.server.hostbanner_url, "every": s.server.hostbanner_gfx_interval.whole_seconds() })), "button": (!s.server.hostbutton_url.is_empty()).then(|| json!({ "text": s.server.hostbutton_tooltip, "link": s.server.hostbutton_url, "gfx": s.server.hostbutton_gfx_url })), "server": s.server.name, "me": s.own_client.0, "admin": admin, "channels": channels, "clients": clients }))
}

/// Counts voice in both directions, so the log can tell where it gets lost. No names, no addresses.
#[derive(Default)]
struct Voice { sent: u64, held: u64, failed: u64, got: u64, bad: u64, why: String, peak: f32, told: Option<(u64, u64, u64, u64, u64)>, room: String }

impl Voice {
    fn count(&self) -> (u64, u64, u64, u64, u64) { (self.sent, self.held, self.failed, self.got, self.bad) }
    fn fail(&mut self, e: String) { if self.why != e { tracing::warn!("voice problem: {e}"); self.why = e; } }
    /// Quiet when nothing moved since the last time.
    fn report(&mut self, sh: &Shared) {
        if self.told != Some(self.count()) {
            tracing::warn!("voice: {} sent, {} held back (muted or away), {} failed; {} received, {} unplayable; mic open {}, loudest {:.0} dB; speaker open {}; at the mic: peak {:.0} dB, {} clipped, {} losses; {} dropped before the network; echo removal {}, echo {:.0} dB against the voice; sending mode {}, key down {:.1} s, silent for {:.1} s of it",
                self.sent, self.held, self.failed, self.got, self.bad, sh.in_ok.load(Relaxed), self.peak, sh.out_ok.load(Relaxed), 20.0 * f32::from_bits(sh.raw_peak.swap(0, Relaxed)).max(1e-5).log10(), sh.clip.load(Relaxed), sh.lost.load(Relaxed), sh.full.load(Relaxed), if sh.echo_on.load(Relaxed) { "in use" } else { "not in use" }, f32::from_bits(sh.echo_db.load(Relaxed)), sh.cfg.lock().unwrap().mode, sh.keyed.load(Relaxed) as f32 / 100.0, sh.dumb.load(Relaxed) as f32 / 100.0);
            let l: Vec<String> = sh.mix.lock().unwrap().clean.level.values().filter_map(|l| l.told()).map(|(l, g)| format!("{l:.0}{g:+.0}")).collect(); if !l.is_empty() { tracing::warn!("others: their voices and what is added, in dB: {}; volume {:.2}", l.join(", "), sh.cfg.lock().unwrap().out_gain); }
            self.told = Some(self.count());
        }
        self.peak = -100.0;
    }
    /// What the server lets us do where we are now, as far as we know.
    fn room(&mut self, con: &Connection) {
        let Ok(s) = con.get_state() else { return };
        let r = match s.clients.get(&s.own_client) {
            None => "own client unknown".into(),
            Some(c) => match s.channels.get(&c.channel) {
                None => "own channel unknown".into(),
                Some(ch) => format!("talk power {} of {}, granted {}, unencrypted {:?}, server encryption {:?}", c.talk_power, ch.needed_talk_power.unwrap_or(0), c.talk_power_granted, ch.is_unencrypted, s.server.codec_encryption_mode),
            },
        };
        if r != self.room { tracing::warn!("channel: {r}"); self.room = r; }
    }
}

pub async fn next(con: &mut Connection) -> Option<Result<StreamItem, Error>> {
    let r = con.events().next().await;
    if let (Some(Ok(StreamItem::IdentityLevelIncreased)), Some(i)) = (&r, con.get_options().get_identity()) { raised(i); } r
}

/// How long a login that nobody wants any more may take, and the goodbye, which is sent again when it gets lost.
const LOGIN: Duration = Duration::from_secs(20);
const GOODBYE: Duration = Duration::from_secs(5);
pub async fn say_goodbye(con: &mut Connection) {
    con.cancel_identity_level_increase(); // ends the waiting below at once, too
    // Still logging in. Before our name went out the server knows nobody. After that it lets us in, however late we hear of it, and only somebody who is in can leave:
    // up to 0.28.0 we went after 3 s, and on a slow line a ghost of us stood there for a while.
    if con.get_state().is_err() { if con.get_options().progress().step() < 2 { return; } let _ = tokio::time::timeout(LOGIN, async { while con.get_state().is_err() && matches!(con.events().next().await, Some(Ok(_))) {} }).await; }
    if con.get_state().is_err() { return; }
    if con.disconnect(DisconnectOptions::new()).is_ok() {
        let _ = tokio::time::timeout(GOODBYE, async { while con.events().next().await.is_some() {} }).await;
    }
}

/// A word from one Vox I/O client to another, by the way TS3 has for plugins.
const NAME: &str = "vox-io";
const ECHO: &str = "echo";
/// Another Vox I/O in the same channel. Nobody else has a say about our microphone.
fn near(con: &Connection, id: ClientId) -> bool { con.get_state().is_ok_and(|s| id != s.own_client && s.clients.get(&id).is_some_and(|c| is_vox(c) && s.clients.get(&s.own_client).is_some_and(|m| m.channel == c.channel))) }

/// From whom an echo comes. The page shows it, and their own client is told: there it can be taken out for everybody.
#[derive(Default)]
struct Echoes { told: Vec<ClientId>, since: HashMap<ClientId, u32> }
impl Echoes {
    /// Every two seconds. An echo has to last for 14 before it is said, and is said again after a minute.
    fn look(&mut self, con: &mut Connection, sh: &Shared, emit: &Emit) {
        let all = sh.mix.lock().unwrap().clean.echoes(); let now: Vec<_> = all.iter().map(|e| e.0).collect();
        if now != self.told { emit("echoes", json!(now.iter().map(|c| c.0).collect::<Vec<_>>())); self.told = now.clone(); }
        self.since.retain(|k, _| now.contains(k));
        for (id, _) in all.into_iter().filter(|e| e.1) {
            let n = self.since.entry(id).or_insert(0); *n += 1;
            if *n % 30 == 7 && near(con, id) { let _ = c2s::OutPluginCommandRequestMessage::new(&mut std::iter::once(c2s::OutPluginCommandRequestPart { name: NAME.into(), data: ECHO.into(), target: tsclientlib::PluginTargetMode::Client, target_client_id: Some(id) })).send(con); }
        }
    }
}

/// Whose line is bad: theirs, ours or the server's. The page is told only when it changes.
struct Line { blame: Blame, since: std::time::Instant, /** What the server misses of our voice, and the question for it. */ up: f32, msg: Option<tsclientlib::MessageHandle>, refused: bool, sent: u64, n: u32, told: Value, /** When the ping last jumped about. */ shook: Option<std::time::Instant> }
impl Default for Line { fn default() -> Self { Self { blame: Blame::default(), since: std::time::Instant::now(), up: 0.0, msg: None, refused: false, sent: 0, n: 0, told: json!(null), shook: None } } }
impl Line {
    fn lost(&mut self, emit: &Emit) { *self = Self { refused: self.refused, ..Self::default() }; emit("line", json!({ "who": [], "up": 0 })); }
    /// Our own question must not become an error on the screen.
    fn answer(&mut self, h: tsclientlib::MessageHandle, no: bool) -> bool { if self.msg != Some(h) { return false; } self.msg = None; self.refused |= no; true }
    /// Every two seconds.
    fn look(&mut self, con: &mut Connection, sent: u64, emit: &Emit) {
        // Only the server knows how our voice reaches it, so it is asked now and then, while we talk.
        self.n += 1; if self.n % 8 == 0 { let talked = sent - self.sent > 100; self.sent = sent; if !talked { self.up = 0.0; } else if !self.refused && self.msg.is_none() { let me = con.get_state().map(|s| s.own_client); if let Ok(me) = me { self.msg = c2s::OutClientConnectionInfoRequestMessage::new(&mut std::iter::once(c2s::OutClientConnectionInfoRequestPart { client_id: me })).send_with_result(con).ok(); } } }
        if con.get_network_stats().is_ok_and(|s| s.rtt_dev > Duration::from_millis(70)) { self.shook = Some(std::time::Instant::now()); } let shaky = self.shook.is_some_and(|s| s.elapsed().as_secs() < 9);
        let step = |v: f32| (v * 20.0).round() as u32 * 5; // per cent, in fives: the number is a hint, not a meter
        let now = json!({ "who": self.blame.look(shaky).into_iter().map(|(c, w, r)| json!([c.0, w.word(), step(r).max(5)])).collect::<Vec<_>>(), "up": if self.up >= 0.05 { step(self.up) } else { 0 } });
        if now != self.told { if !self.told.is_null() || now["up"] != 0 || now["who"].as_array().is_some_and(|w| !w.is_empty()) { emit("line", now.clone()); } self.told = now; }
    }
}

/// The icon of the server: fetched with every connection and whenever it changes. One that was taken away, or whose file is gone, goes here too.
#[derive(Default)]
struct Sign { id: u16, icon: Option<u32>, msg: Option<tsclientlib::MessageHandle>, at: Option<std::time::Instant> }
impl Sign {
    fn look(&mut self, con: &mut tsclientlib::Connection, emit: &Emit, address: &str) {
        let Ok(now) = con.get_state().map(|s| s.server.icon.0) else { return }; if self.icon == Some(now) { return; }
        if now >= 1000 && !self.due() { return; }
        self.icon = Some(now); self.msg = None; self.id = self.id % 1000 + 1;
        // Below 1000 are pictures that come with the official client, not files on the server.
        if now < 1000 { emit("icon", json!({ "address": address, "data": null })); return; }
        let r = c2s::OutInitDownloadMessage::new(&mut std::iter::once(c2s::OutInitDownloadPart { client_filetransfer_id: self.id, name: format!("/icon_{now}").into(), channel_id: ChannelId(0), channel_password: "".into(), seek_position: 0, protocol: 1 })).send_with_result(con);
        match r { Ok(m) => self.msg = Some(m), Err(e) => tracing::warn!("server icon: {e}") }
    }
    /// One file in a while; the next look brings what changed meanwhile.
    fn due(&mut self) -> bool { let due = self.at.is_none_or(|t| t.elapsed() >= ICON_REST); if due { self.at = Some(std::time::Instant::now()); } due }
    /// Only a file that is not there takes the icon away; a transfer that failed says nothing about it.
    fn failed(&self, code: tsclientlib::TsError, emit: &Emit, address: &str) {
        use tsclientlib::TsError as E; if matches!(code, E::Ok | E::FileTransferComplete) { return; }
        tracing::warn!("server icon: {code:?}"); if gone(code) { emit("icon", json!({ "address": address, "data": null })); }
    }
}
fn gone(code: tsclientlib::TsError) -> bool { use tsclientlib::TsError as E; matches!(code, E::FileNotFound | E::FileInvalidName | E::FileInvalidPath | E::FileNoFilesAvailable) }

pub async fn run(req: ConnectReq, id: Identity, sh: Arc<Shared>, emit: Emit, mut rx: mpsc::UnboundedReceiver<NetCmd>, me: Arc<std::sync::Mutex<Option<(u64, String)>>>, gen: u32, before: Option<tokio::sync::oneshot::Receiver<()>>) {
    // Whatever an old connection still has to say must not reach the screen of the next one.
    let emit: Emit = { let (e, s) = (emit, sh.clone()); Arc::new(move |n, v| if s.gen.load(Relaxed) == gen { e(n, v) }) };
    emit("status", json!({ "state": "connecting", "step": 0 }));
    // First the old line to this server says goodbye: together they would be two of us there, a name with a number, or too many for the server. Whoever gives up meanwhile still waits, as the next one waits for us only.
    if let Some(mut b) = before {
        let end = tokio::time::sleep(LOGIN); tokio::pin!(end); let mut quit = false;
        loop { tokio::select! { _ = &mut b => break, _ = &mut end => break, c = rx.recv(), if !quit => match c {
            None | Some(NetCmd::Quit) => { quit = true; emit("status", json!({ "state": "off" })); }
            Some(NetCmd::Say { no: Some(no), .. }) => unsaid(&emit, no, "offline", ""),
            Some(NetCmd::File(j)) => crate::files::tell(&j, "lost", 0, 0, &emit),
            _ => {}
        } } }
        if quit { return; }
    }
    let mutes = || (sh.muted.load(Relaxed), sh.deaf.load(Relaxed));
    // What the server last heard from us. The local copy of the server is not asked: it can be stale.
    let mut told = mutes();
    // The question the server has not answered yet, and how often it refused. While it takes us for muted, it drops our voice without a word.
    let (mut asked, mut refused) = (None::<tsclientlib::MessageHandle>, 0u32);
    let mut away = None::<String>;
    // Seconds until it is said again: 1, 2, 4 … 32.
    let mut wait = 0u32;
    let mut voice = Voice { peak: -100.0, ..Default::default() };
    let opts = options(&req, id).input_muted(told.0).output_muted(told.1); let way = opts.progress();
    let mut con = match opts.connect() {
        Ok(c) => c,
        Err(e) => { let (code, detail) = err_code(&e); emit("status", json!({ "state": "off", "code": code, "detail": detail })); return; }
    };
    let (atx, mut arx) = mpsc::channel(32);
    // When we came in: those who are there already are no news.
    let mut came = std::time::Instant::now();
    let mut up = false;
    // The way in, until we are in for the first time: how far it was told, what is known about the network of the user, and when to look at that because it takes long.
    let (mut been, mut step, mut netw) = (false, 0u8, None::<why::Net>);
    let (wtx, mut wrx) = mpsc::unbounded_channel(); let mut slow = Box::pin(tokio::time::sleep(SLOW)); let mut looked = false;
    let mut dirty = false;
    // Whether we know by now which channels are closed to our eyes, and what the server had to say to everybody.
    let (mut seen, mut hosted) = (false, (0u8, String::new()));
    let mut bye: Option<Value> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(66));
    let mut stat = tokio::time::interval(Duration::from_secs(2));
    let mut log = tokio::time::interval_at(tokio::time::Instant::now() + Duration::from_secs(30), Duration::from_secs(30));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut talking = false;
    // Whose last word was whispered, and what the page knows of it.
    let (mut soft, mut hush) = (std::collections::HashSet::<ClientId>::new(), vec![]);
    let mut heard = Echoes::default();
    let (stx, mut srx) = mpsc::unbounded_channel();
    let (mut shots, mut desk) = (Shots::new(stx), Desk::default());
    let (itx, mut irx) = mpsc::unbounded_channel(); let mut icons = Icons::new(itx);
    let (dtx, mut drx) = mpsc::unbounded_channel(); let mut disk = Files::new(dtx);
    let mut groups = Groups::default();
    let mut line = Line::default();
    // What the user wrote and the server has not answered yet.
    let mut said = Vec::<(tsclientlib::MessageHandle, u32)>::new();
    let (ftx, mut frx) = mpsc::unbounded_channel();
    let mut faces = Faces::new(ftx);
    let mut sign = Sign::default();
    let mut pics = tokio::time::interval(Duration::from_millis(1000));
    // Channel commander, which a server forgets with the line: what the user wants, whether it is being said again, the question about it, and when to ask once more.
    let (mut boss, mut regain, mut crown, mut crowns) = (false, false, None, (0u32, 0u32));
    let mut admin = false; // see `ADMIN`
    let mut peek = 0u8; // seconds until all channels are asked for again
    pics.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            ev = next(&mut con) => match ev {
                None => break,
                Some(Err(e)) => {
                    let (mut code, detail) = err_code(&e);
                    // Silence has many reasons. While they are looked for, leaving must still work.
                    if !been && matches!(code.as_str(), "Timeout" | "NotFound" | "Other") {
                        emit("status", json!({ "state": "connecting", "step": 3 }));
                        let found = why::find(why::Tried::new(&req.address, way.address(), way.step() > 1, &e), netw); tokio::pin!(found);
                        let w = loop { tokio::select! { w = &mut found => break Some(w), c = rx.recv() => if matches!(c, None | Some(NetCmd::Quit)) { break None; } } };
                        match w { Some(w) => if code != "Other" || w == "Strange" { code = w.into(); }, None => break }
                    }
                    bye = Some(json!({ "state": "off", "code": code, "detail": detail })); break; }
                Some(Ok(StreamItem::Audio(p))) => {
                    let (from, empty, quietly) = match p.data().data() { AudioData::S2C { from, data, .. } => (ClientId(*from), data.len() <= 1, false), AudioData::S2CWhisper { from, data, .. } => (ClientId(*from), data.len() <= 1, true), _ => continue };
                    // Whispered packets are counted on their own, so the queue of the other kind cannot go on with them.
                    if quietly != soft.contains(&from) { if empty { continue; } { let mut m = sh.mix.lock().unwrap(); m.handler.get_mut_queues().remove(&from); if quietly { m.soft.insert(from); } else { m.soft.remove(&from); } } line.blame.forget(from); if quietly { soft.insert(from); } else { soft.remove(&from); } }
                    if voice.got == 0 { tracing::warn!("first voice packet received"); }
                    voice.got += 1;
                    let music = p.data().data().codec() == CodecType::OpusMusic;
                    let id = p.data().data().id();
                    let r = { let mut m = sh.mix.lock().unwrap(); m.clean.packet(from, music, empty); m.handler.handle_packet(from, p) };
                    // Late or doubled packets are normal on a network; the rest would mean silence.
                    line.blame.packet(from, id, empty, !matches!(r, Err(AudioError::TooLate { .. })), line.since.elapsed().as_secs_f64());
                    if let Err(e) = r { voice.bad += 1; if matches!(e, AudioError::UnsupportedCodec(_) | AudioError::CreateDecoder(_) | AudioError::GetPacketSample(_)) { voice.fail(e.to_string()); } }
                }
                Some(Ok(StreamItem::BookEvents(evs))) => {
                    dirty = true;
                    if !up {
                        up = true; seen = false; came = std::time::Instant::now();
                        *sh.sink.lock().unwrap() = Some(atx.clone());
                        if let Ok(s) = con.get_state() {
                            let welcome = s.server.welcome_message.clone(); let host = (s.server.hostmessage.trim().to_string(), s.server.hostmessage_mode);
                            let sub = s.server.set_subscribed(true);
                            let _ = sub.send(&mut con);
                            if !welcome.trim().is_empty() { emit("chat", json!({ "kind": "server", "system": true, "text": welcome })); }
                            // Said once, not again with every reconnect.
                            let now = (desk::how(host.1), host.0);
                            if now.0 > 0 && !now.1.is_empty() && hosted != now { emit("host", json!({ "mode": now.0, "text": now.1 })); hosted = now; }
                        }
                        been = true; tracing::warn!("the line is up"); emit("status", json!({ "state": "on" }));
                        // The button may have been pressed while we were connecting.
                        refused = 0; asked = None; if told != mutes() { if let Ok(h) = say_mutes(&mut con, &sh, &away) { asked = Some(h); told = mutes(); } }
                        regain = boss; crowns = (0, 0); crown = if boss { commander(&mut con, true).ok() } else { None };
                        if tag(&sh) != "vox-io" { let _ = on_cmd(&mut con, NetCmd::Game, &sh, &emit); }
                    }
                    sign.look(&mut con, &emit, &req.address);
                    desk.look(&con, &emit); let own = con.get_state().map(|s| s.own_client).ok();
                    // Another group may look into other channels, but the server shows them only when asked again: a moment later, so that several changes are one question.
                    if evs.iter().any(|e| matches!(e, Event::PropertyAdded { id: PropertyId::ClientServerGroup(c, _), .. } | Event::PropertyRemoved { id: PropertyId::ClientServerGroup(c, _), .. } if Some(*c) == own)) && came.elapsed() > SETTLED { peek = 2; }
                    groups.hear(&evs); for e in evs { match &e {
                        Event::PropertyChanged { id: PropertyId::ClientInputMuted(c) | PropertyId::ClientAwayMessage(c), .. } => line.blame.rest(*c),
                        Event::PropertyChanged { id: PropertyId::ClientChannel(c), .. } => if Some(*c) == own { line.blame.clear() } else { line.blame.forget(*c) },
                        _ => {}
                    } if let Ok(s) = con.get_state() { on_event(s, e, &sh, &emit, &mut bye, came.elapsed() > SETTLED); } }
                }
                Some(Ok(StreamItem::NetworkStatsUpdated)) => { let (all, lost) = con.get_network_stats().map_or((0, 0), |s| s.voice_in()); line.blame.second(all, lost); }
                // Faces, pictures of the chat and the server's icon are the only files ever asked for.
                Some(Ok(StreamItem::FileUpload(h, f))) => if let Some(f) = icons.upload(h, f).and_then(|f| disk.upload(h, f)).and_then(|f| shots.upload(h, f)) { faces.upload(h, f) },
                Some(Ok(StreamItem::FiletransferFailed(h, e))) => if !icons.failed(h, &e, &mut con, &emit) && !disk.failed(h, &e, &mut con, &emit) && !shots.failed(h, &e, &mut con, &req.address, &emit) { if h.0 == sign.id { match &e { tsclientlib::Error::CommandError(e) => sign.failed(e.error, &emit, &req.address), e => tracing::warn!("server icon: {e}") } } faces.failed(h, &e, &emit) }
                Some(Ok(StreamItem::FileDownload(h, f))) => if let Some(f) = icons.download(h, f).and_then(|f| disk.download(h, f)).and_then(|f| shots.download(h, f)).and_then(|f| faces.download(h, f, &emit)).filter(|_| h.0 == sign.id) {
                    let (emit, address) = (emit.clone(), req.address.clone());
                    tokio::spawn(async move {
                        let mut b = vec![];
                        let r = tokio::time::timeout(Duration::from_secs(15), f.stream.take(f.size.min(ICON_MAX)).read_to_end(&mut b)).await;
                        if let (Ok(Ok(_)), true, Some(p)) = (r, b.len() as u64 == f.size && crate::face::within(&b, ICON_SIDE), picture(&b)) { emit("icon", json!({ "address": address, "data": p })); }
                    });
                }
                Some(Ok(StreamItem::MessageResult(h, r))) if asked == Some(h) => { asked = None; match r {
                    Ok(_) => refused = 0,
                    Err(e) => { refused += 1; wait = 1 << (refused - 1).min(5); tracing::warn!("microphone state refused: {:?}", e.error); if refused == MUTE_TRIES { tracing::warn!("microphone state given up: {:?}", e.error); emit("error", json!({ "code": format!("{:?}", e.error), "detail": e.to_string() })); } }
                } }
                // Right after coming back a server may find all our questions too much at once.
                Some(Ok(StreamItem::MessageResult(h, r))) if crown == Some(h) => { crown = None; match r {
                    Err(e) if regain && crowns.0 < 5 && format!("{:?}", e.error) == "ClientIsFlooding" => { crowns = (crowns.0 + 1, 2 << crowns.0); }
                    Err(e) => { regain = false; dirty = true; emit("error", json!({ "code": format!("{:?}", e.error), "detail": e.to_string() })); }
                    Ok(_) => { regain = false; dirty = true; }
                } }
                Some(Ok(StreamItem::MessageResult(h, r))) if said.iter().any(|s| s.0 == h) => { let i = said.iter().position(|s| s.0 == h).unwrap(); let no = said.remove(i).1; if let Err(e) = r { unsaid(&emit, no, &format!("{:?}", e.error), &e.to_string()); } else { emit("through", json!(no)); } }
                Some(Ok(StreamItem::MessageResult(h, r))) => if desk.answer(&con, h, r.as_ref().err().map(|e| format!("{:?}", e.error)), r.as_ref().err().and_then(|e| e.missing_permission).map(|p| p.0), &emit) || line.answer(h, r.is_err()) || shots.told(h, r.as_ref().err().map(|e| format!("{:?}", e.error)).as_deref(), &mut con, &emit) {} else if let Err(e) = r { let code = format!("{:?}", e.error); if shots.answer(h, &code, &mut con, &emit) || icons.answer(h, &code, &mut con, &emit) || disk.answer(h, &code, &mut con, &emit) {} else if sign.msg == Some(h) { sign.failed(e.error, &emit, &req.address) } else if !faces.answer(h, &format!("{:?}", e.error), &emit) { emit("error", json!({ "code": format!("{:?}", e.error), "detail": e.to_string(), "lack": e.missing_permission.map(|p| p.0) })) } },
                Some(Ok(StreamItem::IdentityLevelIncreasing(l))) => { step = way.step(); emit("status", json!({ "state": "identity", "level": l })); }
                Some(Ok(StreamItem::IdentityLevelIncreased)) => emit("status", json!({ "state": "connecting", "step": step })),
                Some(Ok(StreamItem::DisconnectedTemporarily(why))) => {
                    tracing::warn!("the line is gone after {} s", came.elapsed().as_secs());
                    for (_, no) in said.drain(..) { unsaid(&emit, no, "offline", ""); }
                    up = false; faces.lost(); shots.lost(&emit); icons.lost(&emit); disk.lost(&emit); desk.lost(&emit); line.lost(&emit); sign.icon = None;
                    *sh.sink.lock().unwrap() = None;
                    // Everybody may come back under another number.
                    sh.mix.lock().unwrap().leave(); soft.clear(); sh.near(Some(Default::default())); admin = false;
                    emit("status", match why { TemporaryDisconnectReason::Serverstop(t) => json!({ "state": "reconnecting", "code": "Serverstop", "text": t }), _ => json!({ "state": "reconnecting" }) });
                }
                Some(Ok(StreamItem::MessageEvent(InMessage::PluginCommand(m)))) => for p in m.iter() {
                    if p.name != NAME || p.data != ECHO || !p.invoker_id.is_some_and(|i| near(&con, i)) { continue; }
                    sh.echo_told.store(true, Relaxed);
                    emit("echo_told", json!({ "off": !sh.cfg.lock().unwrap().echo }));
                },
                Some(Ok(StreamItem::MessageEvent(InMessage::ClientConnectionInfo(m)))) => for i in m.iter() {
                    if con.get_state().is_ok_and(|s| s.own_client == i.client_id) { line.up = i.client_to_server_packetloss_speech; }
                    emit("info", json!({ "id": i.client_id.0, "ping": i.ping.map(|d| d.as_seconds_f32() * 1000.0), "time": i.connected_time.map(|d| d.whole_seconds()), "idle": i.idle_time.whole_seconds(), "ip": i.ip.as_ref().map(|x| x.to_string()) }));
                },
                Some(Ok(StreamItem::MessageEvent(InMessage::ClientNeededPermissions(m)))) => for p in m.iter() { if p.permission_id.0 & 0x7fff == ADMIN { let now = p.permission_value.unwrap_or(0) > 0; if now != admin { admin = now; dirty = true; } } },
                Some(Ok(StreamItem::MessageEvent(m))) => desk.hear(&m),
                Some(Ok(_)) => {}
            },
            // Talk power is for the server to judge. Refusing here on a stale copy made us silent for good.
            Some(p) = arx.recv() => if sh.muted.load(Relaxed) || away.is_some() { voice.held += 1; } else {
                match con.send_audio(p) {
                    Ok(()) => { if voice.sent == 0 { tracing::warn!("first voice packet sent"); } voice.sent += 1; sh.trail[2].fetch_add(1, Relaxed); }
                    Err(e) => { voice.failed += 1; voice.fail(e.to_string()); }
                }
            },
            c = rx.recv() => match c {
                None | Some(NetCmd::Quit) => { if sh.gen.load(Relaxed) == gen { *sh.sink.lock().unwrap() = None; { let mut m = sh.mix.lock().unwrap(); m.reel.room(None); m.past = Default::default(); } emit("status", json!({ "state": "off" })); } voice.report(&sh); if up { disk.leave(&mut con); } disk.lost(&emit); say_goodbye(&mut con).await; return; }
                // Not connected yet: sent as soon as we are.
                Some(NetCmd::Mutes | NetCmd::Game) if !up => {}
                Some(NetCmd::Now) => con.reconnect_now(),
                // It is being said again already, and more than once if need be.
                Some(NetCmd::Commander { on: true }) if regain => {}
                Some(c @ NetCmd::Commander { .. }) if regain => { regain = false; crown = None; crowns = (0, 0); if let Err(e) = on_cmd(&mut con, c, &sh, &emit) { tracing::warn!("commander: {e}"); } }
                Some(c @ (NetCmd::Mutes | NetCmd::Away { .. })) => match { if let NetCmd::Away { on, text } = c { away = on.then(|| text.chars().take(AWAY_MAX).collect()); } say_mutes(&mut con, &sh, &away) } { Ok(h) => { asked = Some(h); refused = 0; let now = mutes(); if told.1 != now.1 { line.blame.clear(); } told = now; } Err(e) => { let (code, detail) = err_code(&e); emit("error", json!({ "code": code, "detail": detail })); } },
                Some(NetCmd::Say { target, id, text, no: Some(no) }) => match say(&mut con, &target, id, &text) { Ok(h) => said.push((h, no)), Err(e) => { let (code, detail) = err_code(&e); if con.get_state().is_err() { unsaid(&emit, no, "offline", "") } else { unsaid(&emit, no, &code, &detail) } } },
                Some(NetCmd::Face) => faces.check(),
                Some(NetCmd::Admin { no, ask }) => desk.ask(&mut con, no, ask, &emit),
                Some(NetCmd::Icons { ids }) => { icons.want(ids.into_iter().take(200), &emit); icons.tick(&mut con, &emit); }
                Some(NetCmd::IconPut { no, data }) => { icons.put(no, &data, &emit); icons.tick(&mut con, &emit); }
                Some(NetCmd::File(j)) => disk.push(j, &mut con, &emit),
                Some(NetCmd::FileStop { no }) => disk.stop(no, &mut con, &emit),
                Some(NetCmd::Look { key, channel, path, password }) => shots.push(Job::Get { key, channel, path, pass: password }, &mut con, &emit),
                Some(NetCmd::Picture { no, data, password }) => match (shots::read(&data), con.get_state().ok().and_then(|s| s.clients.get(&s.own_client)).map(|c| c.channel.0)) {
                    (Ok(bytes), Some(channel)) => shots.push(Job::Put { no, channel, bytes, pass: password }, &mut con, &emit),
                    (r, _) => emit("shot_sent", json!({ "no": no, "ok": false, "code": if r.is_err() { "kind" } else { "lost" } })),
                },
                Some(c) => {
                    if let Err(e) = on_cmd(&mut con, c, &sh, &emit) { let (code, detail) = err_code(&e); emit("error", json!({ "code": code, "detail": detail })); }
                }
            },
            Some(d) = frx.recv() => faces.done(d, &mut con, &emit),
            Some(d) = srx.recv() => shots.done(d, &mut con, &req.address, &emit),
            Some(d) = irx.recv() => icons.done(d, &mut con, &emit),
            Some(d) = drx.recv() => disk.done(d, &mut con, &emit),
            _ = pics.tick() => if up { if crowns.1 > 0 { crowns.1 -= 1; if crowns.1 == 0 && regain { crown = commander(&mut con, true).ok(); } } if peek > 0 { peek -= 1; if peek == 0 { if let Ok(sub) = con.get_state().map(|s| s.server.set_subscribed(true)) { let _ = sub.send(&mut con); } } } icons.tick(&mut con, &emit); disk.tick(&mut con, &emit); if asked.is_none() && refused > 0 { wait = wait.saturating_sub(1); if wait == 0 { if let Ok(h) = say_mutes(&mut con, &sh, &away) { asked = Some(h); told = mutes(); } } } desk.look(&con, &emit); sign.look(&mut con, &emit, &req.address); shots.tick(&mut con, &emit); let mine = sh.face.lock().unwrap().clone(); faces.tick(&mut con, &mine, &emit) },
            _ = log.tick() => voice.report(&sh),
            _ = &mut slow, if !been && !looked => { looked = true; let w = wtx.clone(); tokio::spawn(async move { let _ = w.send(why::network().await); }); }
            Some(n) = wrx.recv() => { netw = Some(n); if !been && way.step() < 2 && !way.address().is_some_and(|a| why::at_home(a.ip())) { if let Some(w) = n.off() { emit("status", json!({ "state": "connecting", "step": step, "hint": w })); } } }
            _ = tick.tick() => {
                if !been && way.step() != step { step = way.step(); emit("status", json!({ "state": "connecting", "step": step })); }
                voice.peak = voice.peak.max(f32::from_bits(sh.mic_db.load(Relaxed)));
                if up && !seen && came.elapsed() > SETTLED { seen = true; dirty = true; }
                if dirty && up { voice.room(&con); if !regain { boss = con.get_state().ok().and_then(|s| s.clients.get(&s.own_client)).is_some_and(|c| c.is_channel_commander); }
                    if let Ok(s) = con.get_state() {
                        let hifi = |c: &data::Client| s.channels.get(&c.channel).is_some_and(|h| h.codec == tsclientlib::Codec::OpusMusic) && c.metadata != "vox-io-bot";
                        let raw = s.clients.values().filter(|c| game::is_raw(&c.metadata)).map(|c| c.id).collect();
                        let (vox, plain) = (s.clients.values().filter(|c| is_vox(c)).map(|c| c.id).collect(), s.clients.values().filter(|c| hifi(c)).map(|c| c.id).collect());
                        let mut mix = sh.mix.lock().unwrap(); let c = &mut mix.clean; (c.vox, c.plain, c.raw) = (vox, plain, raw); c.ours = s.clients.values().filter(|c| c.metadata == "vox-io-bot").map(|c| c.id).collect(); c.sure();
                        c.first = s.clients.values().filter(|c| c.is_priority_speaker).map(|c| c.id).collect(); c.dim = dim(s.server.priority_speaker_dimm_modificator);
                        let here = s.clients.get(&s.own_client).map(|c| c.channel); mix.reel.room(here.map(|c| c.0)); sh.near(reach(s, admin)); let sit = s.clients.values().filter(|c| Some(c.channel) == here && c.id != s.own_client && c.metadata != "vox-io-bot" && (is_vox(c) || !mix.clean.bots.contains(&c.id)) && matches!(c.client_type, ClientType::Normal)).map(|c| c.id).collect(); mix.seats.sit(sit);
                    }
                    if let Ok(s) = con.get_state() { let l: Vec<u32> = s.channels.values().filter_map(|c| c.icon).chain(s.server_groups.values().map(|g| g.icon)).chain(s.channel_groups.values().map(|g| g.icon)).map(|i| i.0).collect(); icons.want(l, &emit); }
                    if let Some(s) = snapshot(&con, &groups, seen, admin) {
                    let own = s["me"].as_u64();
                    if let Some(c) = s["clients"].as_array().and_then(|a| a.iter().find(|c| c["id"].as_u64() == own)) {
                        *me.lock().unwrap() = c["channel"].as_str().and_then(|c| c.parse().ok()).map(|c| (c, s["server"].as_str().unwrap_or("").to_string()));
                    }
                    emit("state", s); dirty = false;
                } }
                let levels: HashMap<String, f32> = { let m = sh.mix.lock().unwrap();
                    m.handler.get_queues().keys().map(|k| (k.0.to_string(), m.levels.get(k).copied().unwrap_or(0.0).max(0.001))).collect() };
                let now: Vec<u16> = soft.iter().map(|c| c.0).filter(|c| levels.contains_key(&c.to_string())).collect(); if now != hush { emit("whispers", json!(now)); hush = now; }
                if !levels.is_empty() || talking { talking = !levels.is_empty(); emit("talk", json!(levels)); }
            }
            _ = stat.tick() => if up { heard.look(&mut con, &sh, &emit); line.look(&mut con, voice.sent, &emit); if let Ok(s) = con.get_network_stats() {
                emit("net", json!({ "ping": s.rtt.as_secs_f32() * 1000.0, "loss": s.get_packetloss() * 100.0 }));
            } }
        }
    }
    voice.report(&sh);
    for (_, no) in said { unsaid(&emit, no, "offline", ""); }
    if sh.gen.load(Relaxed) != gen { return; }
    *sh.sink.lock().unwrap() = None;
    *me.lock().unwrap() = None;
    { let mut m = sh.mix.lock().unwrap(); m.leave(); m.past = Default::default(); }
    emit("status", bye.unwrap_or(json!({ "state": "off" })));
}

/// Connecting that takes this long makes us look whether the network is there at all.
const SLOW: Duration = Duration::from_secs(2);
/// Whoever turns up this soon after us was there before.
const SETTLED: Duration = Duration::from_secs(2);
/// Where somebody comes from who comes into view, or goes to who leaves it: 0 is outside of the server, any other number a channel we cannot
/// look into. Nothing when they did not move and only our view changed.
fn beyond(x: &ExtraInfo) -> Option<u64> { (x.reason != Some(Reason::Subscription)).then(|| x.channel.map_or(0, |c| c.0)) }

/// How far everybody else goes down under a priority speaker. The server says it in dB, with the sign or without.
fn dim(db: f32) -> f32 { if db.is_finite() { 10f32.powf(-db.abs().min(60.0) / 20.0) } else { 1.0 } }

fn on_event(s: &data::Connection, e: Event, sh: &Shared, emit: &Emit, bye: &mut Option<Value>, settled: bool) {
    let me = s.own_client;
    let uid = |c: &data::Client| c.uid.as_ref().map(|u| u.to_string());
    let by = |i: &Option<tsclientlib::Invoker>| i.as_ref()?.uid.as_ref().map(|u| u.to_string());
    let why = |x: &ExtraInfo| x.reason.map(|r| format!("{r:?}"));
    match e {
        Event::Message { target, invoker, message } => {
            let (kind, peer) = match target {
                MessageTarget::Server => ("server", 0), MessageTarget::Channel => ("channel", 0),
                MessageTarget::Client(t) => ("private", if invoker.id == me { t.0 } else { invoker.id.0 }),
                MessageTarget::Poke(_) => ("poke", invoker.id.0),
            };
            emit("chat", json!({ "kind": kind, "peer": peer, "from": invoker.id.0, "name": invoker.name, "uid": invoker.uid.as_ref().map(|u| u.to_string()), "mine": invoker.id == me, "text": message }));
        }
        Event::PropertyAdded { id: PropertyId::Client(id), extra, invoker } if id != me && settled => {
            let c = s.clients.get(&id).filter(|c| matches!(c.client_type, ClientType::Normal));
            if let (Some(c), Some(from)) = (c, beyond(&extra)) {
                if from == 0 { emit("people", json!({ "what": "joined", "id": id.0, "bot": c.metadata == "vox-io-bot", "uid": uid(c), "name": c.name, "channel": c.channel.0.to_string() })); }
                else { emit("people", json!({ "what": "moved", "id": id.0, "bot": c.metadata == "vox-io-bot", "uid": uid(c), "byUid": by(&invoker), "name": c.name, "from": from.to_string(), "channel": c.channel.0.to_string(), "why": why(&extra), "text": extra.message, "by": invoker.map(|i| i.name) })); }
            }
        }
        Event::PropertyRemoved { id: PropertyId::Client(id), old, invoker, extra } => {
            let mut m = sh.mix.lock().unwrap();
            m.volumes.remove(&id); m.levels.remove(&id); m.clean.forget(&id); m.handler.get_mut_queues().remove(&id);
            if id == me {
                *bye = Some(json!({ "state": "off", "code": extra.reason.map_or("None".into(), |r| format!("{r:?}")), "text": extra.message, "secs": extra.ban_time, "byUid": by(&invoker), "by": invoker.map(|i| i.name) }));
            } else if let (PropertyValue::Client(c), Some(to)) = (old, beyond(&extra)) { if !matches!(c.client_type, ClientType::Normal) { /* A program of the server: its coming was not told either. */ } else if to != 0 { emit("people", json!({ "what": "moved", "id": id.0, "bot": c.metadata == "vox-io-bot", "uid": uid(&c), "byUid": by(&invoker), "name": c.name, "from": c.channel.0.to_string(), "channel": to.to_string(), "why": why(&extra), "text": extra.message, "by": invoker.map(|i| i.name) })); } else { emit("people", json!({ "what": "left", "why": why(&extra), "text": extra.message.as_ref().filter(|_| matches!(extra.reason, Some(Reason::KickServer | Reason::KickServerBan))), "secs": extra.ban_time, "id": id.0, "bot": c.metadata == "vox-io-bot", "uid": uid(&c), "name": c.name, "byUid": by(&invoker), "by": invoker.map(|i| i.name), "channel": c.channel.0.to_string() })); } }
        }
        Event::PropertyChanged { id: PropertyId::ClientChannel(id), old: PropertyValue::ChannelId(from), invoker, extra } => {
            if let Some(c) = s.clients.get(&id) { emit("people", json!({ "what": "moved", "id": id.0, "bot": c.metadata == "vox-io-bot", "uid": uid(c), "byUid": by(&invoker), "name": c.name, "from": from.0.to_string(), "channel": c.channel.0.to_string(), "why": why(&extra), "text": extra.message, "by": invoker.map(|i| i.name) })); }
        }
        _ => {}
    }
}

pub fn move_to(con: &mut Connection, ch: ChannelId, password: &str) -> Result<(), Error> { let id = con.get_state()?.own_client; move_client(con, id, ch, password) }
fn move_client(con: &mut Connection, id: ClientId, ch: ChannelId, password: &str) -> Result<(), Error> {
    let pw = (!password.is_empty()).then(|| tsproto_types::crypto::encode_password(password.as_bytes()).into());
    if con.get_state()?.own_client == id { con.remember_channel_password(ch, password); }
    c2s::OutClientMoveMessage::new(&mut std::iter::once(c2s::OutClientMovePart { client_id: id, channel_id: ch, channel_password: pw })).send_with_result(con).map(|_| ())
}

/// Letters. More is refused, and then our microphone would be refused with it, over and over.
const AWAY_MAX: usize = 80;
/// How often the server may refuse before the user hears of it; we go on asking. A server that is asked too much at once refuses for a moment.
const MUTE_TRIES: u32 = 5;
/// Microphone, ears and away in one: with any of them wrong the server throws our voice away.
fn say_mutes(con: &mut Connection, sh: &Shared, away: &Option<String>) -> Result<tsclientlib::MessageHandle, Error> {
    let u = con.get_state()?.client_update().set_input_muted(sh.muted.load(Relaxed)).set_output_muted(sh.deaf.load(Relaxed)).set_away(away.as_deref()); u.send_with_result(con)
}
fn say(con: &mut Connection, target: &str, id: u16, text: &str) -> Result<tsclientlib::MessageHandle, Error> {
    let t = match target { "server" => MessageTarget::Server, "private" => MessageTarget::Client(ClientId(id)), _ => MessageTarget::Channel };
    let m = con.get_state()?.send_message(t, text); m.send_with_result(con)
}
/// The page still has the text and says that it did not get through.
fn unsaid(emit: &Emit, no: u32, code: &str, detail: &str) { emit("said", json!({ "no": no, "code": code, "detail": detail })); }
/// A change of ourselves that changes nothing.
fn blank() -> c2s::OutClientUpdatePart<'static> {
    c2s::OutClientUpdatePart { name: None, input_muted: None, output_muted: None, is_away: None, away_message: None, input_hardware_enabled: None, output_hardware_enabled: None, is_channel_commander: None, avatar_hash: None, phonetic_name: None, talk_power_request: None, talk_power_request_message: None, is_recording: None, badges: None, metadata: None }
}
fn commander(con: &mut Connection, on: bool) -> Result<tsclientlib::MessageHandle, Error> { c2s::OutClientUpdateMessage::new(&mut std::iter::once(c2s::OutClientUpdatePart { is_channel_commander: Some(on), ..blank() })).send_with_result(con) }
fn on_cmd(con: &mut Connection, c: NetCmd, sh: &Shared, emit: &Emit) -> Result<(), Error> {
    let s = con.get_state()?;
    match c {
        NetCmd::Now => {}
        NetCmd::Join { channel, password } => move_to(con, ChannelId(channel), &password)?,
        NetCmd::Say { target, id, text, .. } => { say(con, &target, id, &text)?; }
        NetCmd::Poke { id, text } => { s.send_message(MessageTarget::Poke(ClientId(id)), &text).send_with_result(con)?; }
        NetCmd::Icons { .. } | NetCmd::IconPut { .. } | NetCmd::File(..) | NetCmd::FileStop { .. } => {} // see `run`
        NetCmd::Mutes | NetCmd::Away { .. } => {} // see `say_mutes`
        NetCmd::Rename { name } => { let u = s.client_update().set_name(&name); u.send_with_result(con)?; }
        NetCmd::Volume { id, volume } => { sh.mix.lock().unwrap().volumes.insert(ClientId(id), crate::louder::lift(volume)); }
        NetCmd::Board { id, on } => { let b = &mut sh.mix.lock().unwrap().clean.board_off; if on { b.remove(&ClientId(id)); } else { b.insert(ClientId(id)); } }
        NetCmd::Undo { id, on } => sh.mix.lock().unwrap().clean.undo_echo(ClientId(id), on),
        NetCmd::Bright { id, on } => sh.mix.lock().unwrap().clean.brighten(ClientId(id), on),
        NetCmd::Clean { id, on } => { let p = &mut sh.mix.lock().unwrap().clean.pick; match on { Some(v) => { p.insert(ClientId(id), v); } None => { p.remove(&ClientId(id)); } } }
        NetCmd::Game => {
            let t = tag(sh);
            // Sent without waiting for an answer: a server that refuses it is not worth an error on screen.
            c2s::OutClientUpdateMessage::new(&mut std::iter::once(c2s::OutClientUpdatePart { metadata: Some(t.into()), ..blank() })).send(con)?;
        }
        NetCmd::Kick { id, server, text } => {
            let reason = if server { Reason::KickServer } else { Reason::KickChannel };
            c2s::OutClientKickMessage::new(&mut std::iter::once(c2s::OutClientKickPart { client_id: ClientId(id), reason, reason_message: (!text.is_empty()).then(|| text.into()) })).send_with_result(con)?;
        }
        NetCmd::Ban { id, secs, text } => {
            c2s::OutBanClientMessage::new(&mut std::iter::once(c2s::OutBanClientPart { client_id: ClientId(id), time: Some(time::Duration::seconds(secs.into())), ban_reason: (!text.is_empty()).then(|| text.into()) })).send_with_result(con)?;
        }
        NetCmd::Move { id, channel, password } => move_client(con, ClientId(id), ChannelId(channel), &password)?,
        NetCmd::Group { id, group, on } => if let Some(db) = s.clients.get(&ClientId(id)).map(|c| c.database_id) {
            let g = ServerGroupId(group);
            if on { c2s::OutServerGroupAddClientMessage::new(&mut std::iter::once(c2s::OutServerGroupAddClientPart { server_group_id: g, client_db_id: db })).send_with_result(con)?; }
            else { c2s::OutServerGroupDelClientMessage::new(&mut std::iter::once(c2s::OutServerGroupDelClientPart { server_group_id: g, client_db_id: db })).send_with_result(con)?; }
        },
        NetCmd::ChannelGroup { id, group } => if let Some((db, ch)) = s.clients.get(&ClientId(id)).map(|c| (c.database_id, c.channel)) {
            c2s::OutSetClientChannelGroupMessage::new(&mut std::iter::once(c2s::OutSetClientChannelGroupPart { channel_group: ChannelGroupId(group), channel_id: ch, client_db_id: db })).send_with_result(con)?;
        },
        NetCmd::Describe { id, text } => { c2s::OutClientEditMessage::new(&mut std::iter::once(c2s::OutClientEditPart { client_id: ClientId(id), description: Some(text.into()), talk_power_granted: None })).send_with_result(con)?; }
        NetCmd::Grant { id, on } => { c2s::OutClientEditMessage::new(&mut std::iter::once(c2s::OutClientEditPart { client_id: ClientId(id), description: None, talk_power_granted: Some(on) })).send_with_result(con)?; }
        NetCmd::Complain { id, text } => if let Some(db) = s.clients.get(&ClientId(id)).map(|c| c.database_id) {
            c2s::OutComplainAddMessage::new(&mut std::iter::once(c2s::OutComplainAddPart { target_client_db_id: db, message: text.into() })).send_with_result(con)?;
        },
        NetCmd::Info { id } => { c2s::OutClientConnectionInfoRequestMessage::new(&mut std::iter::once(c2s::OutClientConnectionInfoRequestPart { client_id: ClientId(id) })).send_with_result(con)?; }
        NetCmd::Key { token } => { c2s::OutTokenUseMessage::new(&mut std::iter::once(c2s::OutTokenUsePart { token: token.trim().into() })).send_with_result(con)?; }
        NetCmd::Beg { on, text } => {
            c2s::OutClientUpdateMessage::new(&mut std::iter::once(c2s::OutClientUpdatePart { talk_power_request: Some(on), talk_power_request_message: on.then(|| text.into()), ..blank() })).send_with_result(con)?;
        }
        NetCmd::Commander { on } => { commander(con, on)?; }
        NetCmd::Admin { .. } | NetCmd::Picture { .. } | NetCmd::Look { .. } | NetCmd::Face | NetCmd::Quit => {}
    }
    let _ = emit;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_group_that_was_deleted_goes() {
        let mut g = Groups::default(); g.put(0, vec![6, 7]); g.put(0, vec![8]); g.put(1, vec![7]); assert_eq!((&g.s[..], &g.c[..]), (&[6, 7, 8][..], &[7][..]));
        g.put(0, vec![6, 8]); g.put(0, vec![6]); g.put(0, vec![]); assert_eq!((&g.s[..], &g.c[..]), (&[6][..], &[7][..]));
        g.at[0] = std::time::Instant::now().checked_sub(Duration::from_secs(2)); g.put(0, vec![9]); assert_eq!(g.s, [9]);
    }
    #[test]
    fn only_real_pictures_reach_the_page() {
        let png = |side: u32| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &side.to_be_bytes(), &side.to_be_bytes()].concat();
        assert!(super::picture(&png(64)).unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));
        for b in [&b"<svg onload=x>"[..], b"<html>", b"", b"\x89PNG\r\n\x1a\nabc", &png(23000)] { assert!(super::picture(b).is_none()); }
    }
    #[test]
    fn the_icon_is_fetched_once_in_a_while() {
        let mut s = super::Sign::default(); assert!(s.due() && !s.due());
        s.at = std::time::Instant::now().checked_sub(super::ICON_REST); assert!(s.due());
    }
    /// Coming into view is not connecting, and leaving it is not leaving the server.
    #[test]
    fn people_in_rooms_we_cannot_see() {
        use super::*; use tsproto_packets::packets::{Direction, Flags, OutPacket, PacketType}; use std::sync::Mutex;
        let msg = |t: &str| InMessage::new(&OutPacket::new_with_dir(Direction::S2C, Flags::empty(), PacketType::Command).header(), t.as_bytes()).unwrap();
        let InMessage::InitServer(start) = msg(r"initserver virtualserver_name=TeamSpeak\s]I[\sServer virtualserver_welcomemessage=Hi virtualserver_platform=Linux virtualserver_version=3.11.0\s[Build:\s1578903157] virtualserver_maxclients=32 virtualserver_created=1571572631 virtualserver_codec_encryption_mode=2 virtualserver_hostmessage virtualserver_hostmessage_mode=0 virtualserver_default_server_group=8 virtualserver_default_channel_group=8 virtualserver_hostbanner_url virtualserver_hostbanner_gfx_url virtualserver_hostbanner_gfx_interval=0 virtualserver_priority_speaker_dimm_modificator=-18.0000 virtualserver_id=1 virtualserver_hostbutton_tooltip virtualserver_hostbutton_url virtualserver_hostbutton_gfx_url virtualserver_name_phonetic virtualserver_ip=0.0.0.0,\s:: virtualserver_ask_for_privilegekey=0 virtualserver_hostbanner_mode=0 virtualserver_channel_temp_delete_delay_default=0 virtualserver_nickname client_nickname=TeamSpeakUser client_version=3.?.?\s[Build:\s5680278000] client_platform=Windows client_input_muted=0 client_output_muted=0 client_outputonly_muted=0 client_input_hardware=1 client_output_hardware=1 client_default_channel client_default_channel_password client_server_password client_meta_data client_version_sign=DX5NIYLvfJEUjuIbCidnoeozxIDRRkpq3I9vVMBmE9L2qnekOoBzSenkzsg2lC9CMv8K5hkEzhr2TYUYSwUXCg== client_security_hash client_key_offset=354 client_away=0 client_away_message client_nickname_phonetic client_default_token client_badges client_myteamspeak_id client_integrations client_active_integrations_info client_myteamspeak_avatar client_signed_badges acn=TeamSpeakUser aclid=2 pv=7 client_talk_power=75 client_needed_serverquery_view_power=75 virtualserver_icon_id=0") else { panic!() };
        let mut book = data::Connection::new(super::identity("").0.key().to_pub(), &start); book.own_client = ClientId(1);
        let sh = Shared::new(Default::default()); let got = Arc::new(Mutex::new(vec![]));
        let emit: Emit = { let g = got.clone(); Arc::new(move |n, v| if n == "people" { let f = |k: &str| v[k].as_str().unwrap_or("-").to_string(); g.lock().unwrap().push(format!("{} {} {} {}", f("what"), f("from"), f("channel"), f("by"))) }) };
        let mut hear = |t: &str| { let evs = book.handle_command(&msg(t)).unwrap().0; let mut bye = None; for e in evs { on_event(&book, e, &sh, &emit, &mut bye, true); } assert!(bye.is_none()); std::mem::take(&mut *got.lock().unwrap()) };
        let come = |id: u16, from: u64, to: u64, why: &str| format!("notifycliententerview cfid={from} ctid={to} reasonid={why} clid={id} client_unique_identifier=abc client_nickname=you client_type=0 client_database_id=2 client_flag_avatar client_description client_icon_id=0 client_input_muted=0 client_output_muted=0 client_outputonly_muted=0 client_input_hardware=1 client_output_hardware=1 client_meta_data client_is_recording=0 client_channel_group_id=8 client_channel_group_inherited_channel_id=1 client_servergroups=8 client_away=0 client_away_message client_talk_power=0 client_talk_request=0 client_talk_request_msg client_is_talker=0 client_is_priority_speaker=0 client_unread_messages=0 client_nickname_phonetic client_needed_serverquery_view_power=0 client_is_channel_commander=0 client_country client_badges client_myteamspeak_id client_integrations");
        let pull = "1 invokerid=9 invokername=admin invokeruid=YQ==";
        assert_eq!(hear(&come(2, 0, 1, "0")), ["joined - 1 -"]);
        assert_eq!(hear(&come(3, 0, 1, "2")), [""; 0]);
        // Into a room we cannot see, and back; then pulled out of it by somebody.
        assert_eq!(hear("notifyclientleftview cfid=1 ctid=7 reasonid=0 clid=2"), ["moved 1 7 -"]);
        assert_eq!(hear(&come(2, 7, 1, "0")), ["moved 7 1 -"]);
        assert_eq!(hear("notifyclientleftview cfid=1 ctid=7 reasonid=0 clid=2"), ["moved 1 7 -"]);
        assert_eq!(hear(&come(2, 7, 1, pull)), ["moved 7 1 admin"]);
        assert_eq!(hear("notifyclientleftview cfid=1 ctid=0 reasonid=8 reasonmsg=bye clid=2"), ["left - 1 -"]);
        assert_eq!(hear("notifyclientleftview cfid=1 ctid=0 reasonid=5 reasonmsg clid=3 invokerid=9 invokername=admin invokeruid=YQ=="), ["left - 1 admin"]);
        // We step out of such a room ourselves: whoever is in there stays.
        hear("notifychannelcreated cid=7 cpid=0 channel_name=room channel_order=0 channel_flag_permanent=1 invokerid=9 invokername=admin invokeruid=YQ=="); hear(&come(4, 0, 7, "2")); hear(&come(1, 0, 7, "2"));
        assert_eq!(hear("notifychannelunsubscribed cid=7"), [""; 0]);
        assert!(!book.clients.contains_key(&ClientId(4)) && book.clients.contains_key(&ClientId(1)));
        // Why, and for how long.
        let mut told = |t: &str| { let (mut bye, out) = (None, Arc::new(Mutex::new(vec![]))); let o = out.clone(); let emit: Emit = Arc::new(move |_, v| o.lock().unwrap().push(v)); for e in book.handle_command(&msg(t)).unwrap().0 { on_event(&book, e, &sh, &emit, &mut bye, true); } let v = out.lock().unwrap().pop(); v.or(bye) };
        told(&come(5, 0, 1, "2"));
        told(&come(6, 0, 1, "0").replace("client_type=0", "client_type=1")); assert!(told("notifyclientleftview cfid=1 ctid=0 reasonid=8 reasonmsg clid=6").is_none());
        let v = told(r"notifyclientmoved ctid=1 reasonid=4 clid=5 invokerid=9 invokername=admin invokeruid=YQ== reasonmsg=too\sloud").unwrap(); assert_eq!((v["why"].as_str(), v["text"].as_str(), v["by"].as_str()), (Some("KickChannel"), Some("too loud"), Some("admin")));
        let v = told(r"notifyclientleftview cfid=1 ctid=0 reasonid=6 reasonmsg=cheating bantime=3600 clid=5 invokerid=9 invokername=admin invokeruid=YQ==").unwrap(); assert_eq!((v["why"].as_str(), v["text"].as_str(), v["secs"].as_i64()), (Some("KickServerBan"), Some("cheating"), Some(3600)));
        assert_eq!((dim(-18.0) * 1000.0).round(), 126.0); assert_eq!(dim(18.0), dim(-18.0)); assert_eq!((dim(0.0), dim(f32::NAN)), (1.0, 1.0));
        let v = told(r"notifyclientleftview cfid=1 ctid=0 reasonid=5 reasonmsg=bye clid=1 invokerid=9 invokername=admin invokeruid=YQ==").unwrap(); assert_eq!((v["state"].as_str(), v["code"].as_str(), v["text"].as_str()), (Some("off"), Some("KickServer"), Some("bye")));
    }
    /// The work of minutes must not be done again, whichever way the identity comes back.
    #[test]
    fn a_raised_identity_replaces_the_old_one() {
        let (mut i, old) = super::identity(""); let level = i.level(); i.upgrade_level(level + 2); super::raised(&i);
        let (now, save) = super::identity(&old); assert!(now.level() >= level + 2 && save != old && super::same(&now, &i));
        assert_eq!(super::identity(&save).1, save); let other = super::identity("").1; assert_eq!(super::identity(&other).1, other);
    }
    #[test]
    fn a_message_may_have_a_number() {
        use super::NetCmd; let read = |t| serde_json::from_str::<NetCmd>(t).unwrap();
        assert!(matches!(read(r#"{"op":"say","target":"channel","text":"x","no":7}"#), NetCmd::Say { no: Some(7), .. })); assert!(matches!(read(r#"{"op":"say","target":"private","id":3,"text":"x"}"#), NetCmd::Say { id: 3, no: None, .. }));
    }
    #[test]
    fn identity_survives_saving() {
        let (a, s) = super::identity("");
        let (b, s2) = super::identity(&s);
        assert_eq!(s, s2); assert_eq!(a.key().to_pub().get_uid(), b.key().to_pub().get_uid()); assert!(b.level() >= 8);
    }
    /// A line that dies in the middle of the answer must not keep a reconnect waiting for ever.
    #[test]
    fn a_silent_tsdns_server_is_given_up() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let at = l.local_addr().unwrap(); let held = std::thread::spawn(move || l.accept());
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async { assert!(tokio::time::timeout(Duration::from_secs(8), tsclientlib::resolver::resolve_tsdns(at, "a.example")).await.expect("gives up").is_err()); });
        drop(held.join());
    }
}
