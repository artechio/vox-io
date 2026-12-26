//! One server connection: state snapshots, chat, moving around, voice in and out.
use crate::{audio::Shared, game, Emit};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{atomic::Ordering::Relaxed, Arc};
use std::time::Duration;
use tokio::{io::AsyncReadExt, sync::mpsc};
use tsclientlib::messages::c2s;
use tsclientlib::{
    audio::Error as AudioError, data, events::{Event, PropertyId, PropertyValue}, prelude::*, ChannelId, ClientId, ClientType, Connection, DisconnectOptions, Error,
    Identity, MessageTarget, OutCommandExt, StreamItem,
};
use tsproto_packets::packets::{AudioData, CodecType};

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct ConnectReq { pub address: String, pub nickname: String, pub password: String, pub channel: String, pub identity: String }

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum NetCmd {
    Join { channel: u64, #[serde(default)] password: String },
    Say { target: String, #[serde(default)] id: u16, text: String },
    Poke { id: u16, text: String },
    Away { on: bool, #[serde(default)] text: String },
    Rename { name: String },
    Volume { id: u16, volume: f32 },
    /// Noise removal for one person; none means the general setting.
    Clean { id: u16, on: Option<bool> },
    #[serde(skip)] Mutes,
    #[serde(skip)] Game,
    #[serde(skip)] Quit,
}

/// Loads a saved identity, or makes one. The second value is what should be saved.
pub fn identity(s: &str) -> (Identity, String) {
    if let Ok(i) = serde_json::from_str::<Identity>(s) { return (i, s.to_string()); }
    let i = Identity::create();
    let s = serde_json::to_string(&i).unwrap_or_default();
    (i, s)
}

pub fn err_code(e: &Error) -> (String, String) {
    let c = match e {
        Error::ConnectTs(t) => format!("{t:?}"),
        Error::CommandError(c) => format!("{:?}", c.error),
        Error::ConnectFailed { errors, .. } => {
            return errors.iter().map(err_code).find(|c| c.0 != "Timeout").unwrap_or(("Timeout".into(), e.to_string()));
        }
        Error::ResolveAddress(_) => "NotFound".into(),
        Error::Connect(_) | Error::ConnectionFailed(_) | Error::InitserverTimeout | Error::InitserverWait(_) => "Timeout".into(),
        Error::IdentityLevel(_) | Error::IdentityLevelIncreaseFailedThread => "IdentityLevel".into(),
        _ => "Other".into(),
    };
    (c, e.to_string())
}

pub fn options(r: &ConnectReq, id: Identity) -> tsclientlib::ConnectOptions {
    let mut o = Connection::build(r.address.trim().to_string()).name(r.nickname.trim().to_string()).identity(id);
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
/// A picture the page may show, or nothing. The type is read from the bytes, never taken from the server.
pub fn picture(b: &[u8]) -> Option<String> {
    use base64::Engine;
    let t = if b.starts_with(b"\x89PNG\r\n\x1a\n") { "png" } else if b.starts_with(b"\xff\xd8\xff") { "jpeg" } else if b.starts_with(b"GIF8") { "gif" } else { return None };
    Some(format!("data:image/{t};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

/// Vox I/O says so when it connects; other clients leave the field empty.
fn is_vox(c: &data::Client) -> bool { game::is_vox(&c.metadata) }

fn snapshot(con: &Connection) -> Option<Value> {
    let s = con.get_state().ok()?;
    let channels: Vec<Value> = ordered(&s.channels).into_iter().filter_map(|(id, depth)| {
        let c = s.channels.get(&id)?;
        Some(json!({ "id": id.0.to_string(), "name": c.name, "depth": depth, "topic": c.topic, "locked": c.has_password.unwrap_or(false),
            "talkPower": c.needed_talk_power.unwrap_or(0) }))
    }).collect();
    let mut clients: Vec<Value> = s.clients.values().filter(|c| matches!(c.client_type, ClientType::Normal)).map(|c| {
        let groups: Vec<&str> = c.server_groups.iter().filter_map(|g| s.server_groups.get(g)).filter(|g| g.name != "Guest" && g.name != "Normal").map(|g| g.name.as_str()).collect();
        json!({ "id": c.id.0, "name": c.name, "channel": c.channel.0.to_string(), "uid": c.uid.as_ref().map(|u| u.to_string()),
            "mic": !c.input_muted && c.input_hardware_enabled, "ears": !c.output_muted && c.output_hardware_enabled,
            "away": c.away_message, "rec": c.is_recording, "groups": groups, "power": c.talk_power, "granted": c.talk_power_granted, "vox": is_vox(c), "game": game::read(&c.metadata) })
    }).collect();
    clients.sort_by_key(|c| c["name"].as_str().unwrap_or("").to_lowercase());
    Some(json!({ "server": s.server.name, "me": s.own_client.0, "channels": channels, "clients": clients }))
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
            tracing::warn!("voice: {} sent, {} held back (muted or away), {} failed; {} received, {} unplayable; mic open {}, loudest {:.0} dB; speaker open {}",
                self.sent, self.held, self.failed, self.got, self.bad, sh.in_ok.load(Relaxed), self.peak, sh.out_ok.load(Relaxed));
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

pub async fn next(con: &mut Connection) -> Option<Result<StreamItem, Error>> { con.events().next().await }

pub async fn say_goodbye(con: &mut Connection) {
    if con.disconnect(DisconnectOptions::new()).is_ok() {
        let _ = tokio::time::timeout(Duration::from_secs(2), async { while con.events().next().await.is_some() {} }).await;
    }
}

pub async fn run(req: ConnectReq, id: Identity, sh: Arc<Shared>, emit: Emit, mut rx: mpsc::UnboundedReceiver<NetCmd>, me: Arc<std::sync::Mutex<Option<(u64, String)>>>, gen: u32) {
    // Whatever an old connection still has to say must not reach the screen of the next one.
    let emit: Emit = { let (e, s) = (emit, sh.clone()); Arc::new(move |n, v| if s.gen.load(Relaxed) == gen { e(n, v) }) };
    emit("status", json!({ "state": "connecting" }));
    let mutes = || (sh.muted.load(Relaxed), sh.deaf.load(Relaxed));
    // What the server last heard from us. The local copy of the server is not asked: it can be stale.
    let mut told = mutes();
    let mut away = false;
    let mut voice = Voice { peak: -100.0, ..Default::default() };
    let mut con = match options(&req, id).input_muted(told.0).output_muted(told.1).connect() {
        Ok(c) => c,
        Err(e) => { let (code, detail) = err_code(&e); emit("status", json!({ "state": "off", "code": code, "detail": detail })); return; }
    };
    let (atx, mut arx) = mpsc::channel(8);
    let mut up = false;
    let mut dirty = false;
    let mut bye: Option<Value> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(66));
    let mut stat = tokio::time::interval(Duration::from_secs(2));
    let mut log = tokio::time::interval_at(tokio::time::Instant::now() + Duration::from_secs(30), Duration::from_secs(30));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut talking = false;
    loop {
        tokio::select! {
            ev = next(&mut con) => match ev {
                None => break,
                Some(Err(e)) => { let (code, detail) = err_code(&e); bye = Some(json!({ "state": "off", "code": code, "detail": detail })); break; }
                Some(Ok(StreamItem::Audio(p))) => {
                    let from = match p.data().data() { AudioData::S2C { from, .. } | AudioData::S2CWhisper { from, .. } => ClientId(*from), _ => continue };
                    if voice.got == 0 { tracing::warn!("first voice packet received"); }
                    voice.got += 1;
                    let music = p.data().data().codec() == CodecType::OpusMusic;
                    let r = { let mut m = sh.mix.lock().unwrap(); if music { m.clean.music.insert(from); } else { m.clean.music.remove(&from); } m.handler.handle_packet(from, p) };
                    // Late or doubled packets are normal on a network; the rest would mean silence.
                    if let Err(e) = r { voice.bad += 1; if matches!(e, AudioError::UnsupportedCodec(_) | AudioError::CreateDecoder(_) | AudioError::GetPacketSample(_)) { voice.fail(e.to_string()); } }
                }
                Some(Ok(StreamItem::BookEvents(evs))) => {
                    dirty = true;
                    if !up {
                        up = true;
                        *sh.sink.lock().unwrap() = Some(atx.clone());
                        if let Ok(s) = con.get_state() {
                            let welcome = s.server.welcome_message.clone();
                            // Below 1000 are pictures that come with the official client, not files on the server.
                            let icon = s.server.icon.0;
                            let sub = s.server.set_subscribed(true);
                            let _ = sub.send(&mut con);
                            if icon >= 1000 { let _ = con.download_file(ChannelId(0), &format!("/icon_{icon}"), None, None); }
                            else { emit("icon", json!({ "address": req.address, "data": null })); }
                            if !welcome.trim().is_empty() { emit("chat", json!({ "kind": "server", "system": true, "text": welcome })); }
                        }
                        emit("status", json!({ "state": "on" }));
                        // The button may have been pressed while we were connecting.
                        if told != mutes() && on_cmd(&mut con, NetCmd::Mutes, &sh, &emit).is_ok() { told = mutes(); }
                        if !sh.game.lock().unwrap().is_empty() { let _ = on_cmd(&mut con, NetCmd::Game, &sh, &emit); }
                    }
                    for e in evs { on_event(&con, e, &sh, &emit, &mut bye); }
                }
                // The server's icon is the only file ever asked for.
                Some(Ok(StreamItem::FileDownload(_, f))) => {
                    let (emit, address) = (emit.clone(), req.address.clone());
                    tokio::spawn(async move {
                        let mut b = vec![];
                        let r = tokio::time::timeout(Duration::from_secs(15), f.stream.take(f.size.min(ICON_MAX)).read_to_end(&mut b)).await;
                        if let (Ok(Ok(_)), true, Some(p)) = (r, b.len() as u64 == f.size, picture(&b)) { emit("icon", json!({ "address": address, "data": p })); }
                    });
                }
                Some(Ok(StreamItem::MessageResult(_, Err(e)))) => emit("error", json!({ "code": format!("{:?}", e.error), "detail": e.to_string() })),
                Some(Ok(StreamItem::IdentityLevelIncreasing(l))) => emit("status", json!({ "state": "identity", "level": l })),
                Some(Ok(StreamItem::DisconnectedTemporarily(_))) => {
                    up = false;
                    *sh.sink.lock().unwrap() = None;
                    sh.mix.lock().unwrap().handler.reset();
                    emit("status", json!({ "state": "reconnecting" }));
                }
                Some(Ok(_)) => {}
            },
            // Talk power is for the server to judge. Refusing here on a stale copy made us silent for good.
            Some(p) = arx.recv() => if sh.muted.load(Relaxed) || away { voice.held += 1; } else {
                match con.send_audio(p) {
                    Ok(()) => { if voice.sent == 0 { tracing::warn!("first voice packet sent"); } voice.sent += 1; }
                    Err(e) => { voice.failed += 1; voice.fail(e.to_string()); }
                }
            },
            c = rx.recv() => match c {
                None | Some(NetCmd::Quit) => { if sh.gen.load(Relaxed) == gen { *sh.sink.lock().unwrap() = None; emit("status", json!({ "state": "off" })); } voice.report(&sh); say_goodbye(&mut con).await; return; }
                // Not connected yet: sent as soon as we are.
                Some(NetCmd::Mutes | NetCmd::Game) if !up => {}
                Some(c) => {
                    let gone = match &c { NetCmd::Away { on, .. } => *on, _ => away };
                    let now = if matches!(c, NetCmd::Mutes) { mutes() } else { told };
                    if let Err(e) = on_cmd(&mut con, c, &sh, &emit) { let (code, detail) = err_code(&e); emit("error", json!({ "code": code, "detail": detail })); } else { away = gone; told = now; }
                }
            },
            _ = log.tick() => voice.report(&sh),
            _ = tick.tick() => {
                voice.peak = voice.peak.max(f32::from_bits(sh.mic_db.load(Relaxed)));
                if dirty && up { voice.room(&con);
                    if let Ok(s) = con.get_state() { sh.mix.lock().unwrap().clean.vox = s.clients.values().filter(|c| is_vox(c)).map(|c| c.id).collect(); }
                    if let Some(s) = snapshot(&con) {
                    let own = s["me"].as_u64();
                    if let Some(c) = s["clients"].as_array().and_then(|a| a.iter().find(|c| c["id"].as_u64() == own)) {
                        *me.lock().unwrap() = c["channel"].as_str().and_then(|c| c.parse().ok()).map(|c| (c, s["server"].as_str().unwrap_or("").to_string()));
                    }
                    emit("state", s); dirty = false;
                } }
                let levels: HashMap<String, f32> = { let m = sh.mix.lock().unwrap();
                    m.handler.get_queues().keys().map(|k| (k.0.to_string(), m.levels.get(k).copied().unwrap_or(0.0).max(0.001))).collect() };
                if !levels.is_empty() || talking { talking = !levels.is_empty(); emit("talk", json!(levels)); }
            }
            _ = stat.tick() => if up { if let Ok(s) = con.get_network_stats() {
                emit("net", json!({ "ping": s.rtt.as_secs_f32() * 1000.0, "loss": s.get_packetloss() * 100.0 }));
            } }
        }
    }
    voice.report(&sh);
    if sh.gen.load(Relaxed) != gen { return; }
    *sh.sink.lock().unwrap() = None;
    *me.lock().unwrap() = None;
    { let mut m = sh.mix.lock().unwrap(); m.handler.reset(); m.volumes.clear(); m.levels.clear(); m.clean.clear(); }
    emit("status", bye.unwrap_or(json!({ "state": "off" })));
}

fn on_event(con: &Connection, e: Event, sh: &Shared, emit: &Emit, bye: &mut Option<Value>) {
    let Ok(s) = con.get_state() else { return };
    let me = s.own_client;
    match e {
        Event::Message { target, invoker, message } => {
            let (kind, peer) = match target {
                MessageTarget::Server => ("server", 0), MessageTarget::Channel => ("channel", 0),
                MessageTarget::Client(t) => ("private", if invoker.id == me { t.0 } else { invoker.id.0 }),
                MessageTarget::Poke(_) => ("poke", invoker.id.0),
            };
            emit("chat", json!({ "kind": kind, "peer": peer, "from": invoker.id.0, "name": invoker.name, "mine": invoker.id == me, "text": message }));
        }
        Event::PropertyAdded { id: PropertyId::Client(id), extra, .. } if id != me && extra.reason.is_none() => {
            if let Some(c) = s.clients.get(&id).filter(|c| matches!(c.client_type, ClientType::Normal)) { emit("people", json!({ "what": "joined", "id": id.0, "name": c.name, "channel": c.channel.0.to_string() })); }
        }
        Event::PropertyRemoved { id: PropertyId::Client(id), old, invoker, extra } => {
            let mut m = sh.mix.lock().unwrap();
            m.volumes.remove(&id); m.levels.remove(&id); m.clean.forget(&id); m.handler.get_mut_queues().remove(&id);
            if id == me {
                *bye = Some(json!({ "state": "off", "code": format!("{:?}", extra.reason), "by": invoker.map(|i| i.name) }));
            } else if let PropertyValue::Client(c) = old { emit("people", json!({ "what": "left", "why": extra.reason.map(|r| format!("{r:?}")), "id": id.0, "name": c.name, "by": invoker.map(|i| i.name), "channel": c.channel.0.to_string() })); }
        }
        Event::PropertyChanged { id: PropertyId::ClientChannel(id), old: PropertyValue::ChannelId(from), invoker, .. } => {
            if let Some(c) = s.clients.get(&id) { emit("people", json!({ "what": "moved", "id": id.0, "name": c.name, "from": from.0.to_string(), "channel": c.channel.0.to_string(), "by": invoker.map(|i| i.name) })); }
        }
        _ => {}
    }
}

pub fn move_to(con: &mut Connection, ch: ChannelId, password: &str) -> Result<(), Error> {
    let id = con.get_state()?.own_client;
    let pw = (!password.is_empty()).then(|| tsproto_types::crypto::encode_password(password.as_bytes()).into());
    c2s::OutClientMoveMessage::new(&mut std::iter::once(c2s::OutClientMovePart { client_id: id, channel_id: ch, channel_password: pw })).send_with_result(con).map(|_| ())
}

fn on_cmd(con: &mut Connection, c: NetCmd, sh: &Shared, emit: &Emit) -> Result<(), Error> {
    let s = con.get_state()?;
    match c {
        NetCmd::Join { channel, password } => move_to(con, ChannelId(channel), &password)?,
        NetCmd::Say { target, id, text } => {
            let t = match target.as_str() { "server" => MessageTarget::Server, "private" => MessageTarget::Client(ClientId(id)), _ => MessageTarget::Channel };
            s.send_message(t, &text).send_with_result(con)?;
        }
        NetCmd::Poke { id, text } => { s.send_message(MessageTarget::Poke(ClientId(id)), &text).send_with_result(con)?; }
        NetCmd::Away { on, text } => { let u = s.client_update().set_away(on.then_some(text.as_str())); u.send_with_result(con)?; }
        NetCmd::Rename { name } => { let u = s.client_update().set_name(&name); u.send_with_result(con)?; }
        NetCmd::Volume { id, volume } => { sh.mix.lock().unwrap().volumes.insert(ClientId(id), volume.clamp(0.0, 3.0)); }
        NetCmd::Clean { id, on } => { let p = &mut sh.mix.lock().unwrap().clean.pick; match on { Some(v) => { p.insert(ClientId(id), v); } None => { p.remove(&ClientId(id)); } } }
        NetCmd::Mutes => { let u = s.client_update().set_input_muted(sh.muted.load(Relaxed)).set_output_muted(sh.deaf.load(Relaxed)); u.send_with_result(con)?; }
        NetCmd::Game => {
            let t = game::tag(&sh.game.lock().unwrap());
            // Sent without waiting for an answer: a server that refuses it is not worth an error on screen.
            c2s::OutClientUpdateMessage::new(&mut std::iter::once(c2s::OutClientUpdatePart { metadata: Some(t.into()), name: None, input_muted: None, output_muted: None, is_away: None, away_message: None, input_hardware_enabled: None,
                output_hardware_enabled: None, is_channel_commander: None, avatar_hash: None, phonetic_name: None, talk_power_request: None, talk_power_request_message: None, is_recording: None, badges: None })).send(con)?;
        }
        NetCmd::Quit => {}
    }
    let _ = emit;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_real_pictures_reach_the_page() {
        assert!(super::picture(b"\x89PNG\r\n\x1a\nabc").unwrap().starts_with("data:image/png;base64,iVBORw0KGgph"));
        for b in [&b"<svg onload=x>"[..], b"<html>", b""] { assert!(super::picture(b).is_none()); }
    }
    #[test]
    fn identity_survives_saving() {
        let (a, s) = super::identity("");
        let (b, s2) = super::identity(&s);
        assert_eq!(s, s2); assert_eq!(a.key().to_pub().get_uid(), b.key().to_pub().get_uid()); assert!(b.level() >= 8);
    }
}
