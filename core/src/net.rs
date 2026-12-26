//! One server connection: state snapshots, chat, moving around, voice in and out.
use crate::{audio::Shared, Emit};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{atomic::Ordering::Relaxed, Arc};
use std::time::Duration;
use tokio::sync::mpsc;
use tsclientlib::messages::c2s;
use tsclientlib::{
    data, events::{Event, PropertyId, PropertyValue}, prelude::*, ChannelId, ClientId, ClientType, Connection, DisconnectOptions, Error,
    Identity, MessageTarget, OutCommandExt, StreamItem,
};
use tsproto_packets::packets::AudioData;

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
    #[serde(skip)] Mutes,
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
            "away": c.away_message, "rec": c.is_recording, "groups": groups, "power": c.talk_power, "granted": c.talk_power_granted })
    }).collect();
    clients.sort_by_key(|c| c["name"].as_str().unwrap_or("").to_lowercase());
    Some(json!({ "server": s.server.name, "me": s.own_client.0, "channels": channels, "clients": clients }))
}

pub async fn next(con: &mut Connection) -> Option<Result<StreamItem, Error>> { con.events().next().await }

pub async fn say_goodbye(con: &mut Connection) {
    if con.disconnect(DisconnectOptions::new()).is_ok() {
        let _ = tokio::time::timeout(Duration::from_secs(2), async { while con.events().next().await.is_some() {} }).await;
    }
}

pub async fn run(req: ConnectReq, id: Identity, sh: Arc<Shared>, emit: Emit, mut rx: mpsc::UnboundedReceiver<NetCmd>, me: Arc<std::sync::Mutex<Option<(u64, String)>>>, gen: u32) {
    emit("status", json!({ "state": "connecting" }));
    let mut con = match options(&req, id).input_muted(sh.muted.load(Relaxed)).output_muted(sh.deaf.load(Relaxed)).connect() {
        Ok(c) => c,
        Err(e) => { let (code, detail) = err_code(&e); emit("status", json!({ "state": "off", "code": code, "detail": detail })); return; }
    };
    let (atx, mut arx) = mpsc::channel(8);
    let mut up = false;
    let mut dirty = false;
    let mut bye: Option<Value> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(66));
    let mut stat = tokio::time::interval(Duration::from_secs(2));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut talking = false;
    loop {
        tokio::select! {
            ev = next(&mut con) => match ev {
                None => break,
                Some(Err(e)) => { let (code, detail) = err_code(&e); bye = Some(json!({ "state": "off", "code": code, "detail": detail })); break; }
                Some(Ok(StreamItem::Audio(p))) => {
                    let from = match p.data().data() { AudioData::S2C { from, .. } | AudioData::S2CWhisper { from, .. } => ClientId(*from), _ => continue };
                    let _ = sh.mix.lock().unwrap().handler.handle_packet(from, p);
                }
                Some(Ok(StreamItem::BookEvents(evs))) => {
                    dirty = true;
                    if !up {
                        up = true;
                        *sh.sink.lock().unwrap() = Some(atx.clone());
                        if let Ok(s) = con.get_state() {
                            let welcome = s.server.welcome_message.clone();
                            let sub = s.server.set_subscribed(true);
                            let _ = sub.send(&mut con);
                            if !welcome.trim().is_empty() { emit("chat", json!({ "kind": "server", "system": true, "text": welcome })); }
                        }
                        emit("status", json!({ "state": "on" }));
                    }
                    for e in evs { on_event(&con, e, &sh, &emit, &mut bye); }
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
            Some(p) = arx.recv() => { if con.can_send_audio() { let _ = con.send_audio(p); } }
            c = rx.recv() => match c {
                None | Some(NetCmd::Quit) => { if sh.gen.load(Relaxed) == gen { *sh.sink.lock().unwrap() = None; emit("status", json!({ "state": "off" })); } say_goodbye(&mut con).await; return; }
                Some(c) => { if let Err(e) = on_cmd(&mut con, c, &sh, &emit) { let (code, detail) = err_code(&e); emit("error", json!({ "code": code, "detail": detail })); } }
            },
            _ = tick.tick() => {
                if dirty && up { if let Some(s) = snapshot(&con) {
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
    if sh.gen.load(Relaxed) != gen { return; }
    *sh.sink.lock().unwrap() = None;
    *me.lock().unwrap() = None;
    { let mut m = sh.mix.lock().unwrap(); m.handler.reset(); m.volumes.clear(); m.levels.clear(); }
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
            m.volumes.remove(&id); m.levels.remove(&id); m.handler.get_mut_queues().remove(&id);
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
        NetCmd::Mutes => { let u = s.client_update().set_input_muted(sh.muted.load(Relaxed)).set_output_muted(sh.deaf.load(Relaxed)); u.send_with_result(con)?; }
        NetCmd::Quit => {}
    }
    let _ = emit;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn identity_survives_saving() {
        let (a, s) = super::identity("");
        let (b, s2) = super::identity(&s);
        assert_eq!(s, s2); assert_eq!(a.key().to_pub().get_uid(), b.key().to_pub().get_uid()); assert!(b.level() >= 8);
    }
}
