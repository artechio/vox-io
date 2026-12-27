//! What an admin does with the server: channels, bans, complaints, keys, the server itself. The page asks with a number and gets one answer
//! with that number: what the server said, and the rows of a list. Who may do what is up to the server.
use crate::Emit;
use serde::Deserialize;
use serde_json::{json, Value};
use time::Duration;
use tsclientlib::{messages::{c2s, s2c::InMessage}, ChannelId, ClientDbId, Codec, Connection, Error, MessageHandle, OutCommandExt, TokenType};

/// Only what is given is changed.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Form { name: Option<String>, topic: Option<String>, text: Option<String>, password: Option<String>, /** temp, semi or perm. */ kind: Option<String>, /** Below zero: no limit. */ max: Option<i32>, power: Option<i32>, music: Option<bool>, quality: Option<u8>, first: Option<bool> }

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Ask {
    /// The description of a channel.
    About { channel: u64 },
    Make { parent: u64, after: u64, form: Form },
    Edit { channel: u64, form: Form },
    Place { channel: u64, parent: u64, after: u64 },
    Drop { channel: u64 },
    Bans, Unban { id: u32 },
    Ban { #[serde(default)] uid: String, #[serde(default)] ip: String, #[serde(default)] name: String, secs: u32, #[serde(default)] text: String },
    Complaints, Settle { target: u64, from: u64 },
    Keys, KeyNew { group: u64, #[serde(default)] channel: u64, #[serde(default)] text: String }, KeyDrop { key: String },
    Server, ServerSet { name: Option<String>, welcome: Option<String>, slots: Option<u16>, password: Option<String> },
    /// A file in the storage of a channel.
    FileDrop { channel: u64, path: String, #[serde(default)] password: String },
}
struct Open { no: u32, msg: MessageHandle, what: What }
#[derive(Clone, Copy, PartialEq)]
enum What { Plain, About(u64), Bans, Complaints, Keys, KeyNew, Server }

#[derive(Default)]
pub struct Desk { late: Vec<(u32, u64, std::time::Instant)>, open: Vec<Open>, rows: Vec<(What, Value)> }

fn some(s: &str) -> Option<std::borrow::Cow<'_, str>> { (!s.trim().is_empty()).then(|| s.trim().into()) }
fn secret(p: &Option<String>) -> (Option<bool>, Option<std::borrow::Cow<'static, str>>) { match p.as_deref() { None => (None, None), Some("") => (Some(false), Some("".into())), Some(p) => (Some(true), Some(tsproto_types::crypto::encode_password(p.as_bytes()).into())) } }
type Flags = (Option<bool>, Option<bool>);
fn stays(k: &Option<String>) -> Flags { match k.as_deref() { Some("perm") => (Some(true), Some(false)), Some("semi") => (Some(false), Some(true)), Some(_) => (Some(false), Some(false)), None => (None, None) } }
fn codec(m: Option<bool>) -> Option<Codec> { m.map(|m| if m { Codec::OpusMusic } else { Codec::OpusVoice }) }

fn send(con: &mut Connection, a: Ask) -> Result<(MessageHandle, What), Error> {
    macro_rules! out { ($msg:ident, $part:expr) => { c2s::$msg::new(&mut std::iter::once($part)).send_with_result(con)? } }
    Ok(match a {
        Ask::About { channel } => (out!(OutChannelDescriptionRequestMessage, c2s::OutChannelDescriptionRequestPart { channel_id: ChannelId(channel) }), What::About(channel)),
        Ask::Make { parent, after, form: f } => {
            let ((has, pass), (perm, semi)) = (secret(&f.password), stays(&f.kind));
            (out!(OutChannelCreateMessage, c2s::OutChannelCreatePart { parent_id: Some(ChannelId(parent)), name: f.name.unwrap_or_default().into(), topic: f.topic.map(Into::into), description: f.text.map(Into::into), has_password: has.filter(|h| *h), password: pass.filter(|p| !p.is_empty()), codec: codec(f.music), codec_quality: f.quality.map(|q| q.min(10)),
                max_clients: f.max.map(|m| m.max(-1)), max_family_clients: None, order: Some(ChannelId(after)), is_unencrypted: None, delete_delay: None, is_max_clients_unlimited: f.max.map(|m| m < 0), is_max_family_clients_unlimited: None, inherits_max_family_clients: None, phonetic_name: None, is_permanent: perm, is_semi_permanent: semi, is_default: None }), What::Plain)
        }
        Ask::Edit { channel, form: f } => {
            let ((has, pass), (perm, semi)) = (secret(&f.password), stays(&f.kind));
            (out!(OutChannelEditMessage, c2s::OutChannelEditPart { channel_id: ChannelId(channel), order: None, name: f.name.map(Into::into), topic: f.topic.map(Into::into), is_default: f.first.filter(|d| *d), has_password: has, password: pass, is_permanent: perm, is_semi_permanent: semi, codec: codec(f.music), codec_quality: f.quality.map(|q| q.min(10)), needed_talk_power: f.power,
                max_clients: f.max.map(|m| m.max(-1)), max_family_clients: None, codec_latency_factor: None, is_unencrypted: None, delete_delay: None, is_max_clients_unlimited: f.max.map(|m| m < 0), is_max_family_clients_unlimited: None, inherits_max_family_clients: None, phonetic_name: None, description: f.text.map(Into::into) }), What::Plain)
        }
        Ask::Place { channel, parent, after } => (out!(OutChannelMoveMessage, c2s::OutChannelMovePart { channel_id: ChannelId(channel), parent_id: ChannelId(parent), order: Some(ChannelId(after)) }), What::Plain),
        Ask::Drop { channel } => (out!(OutChannelDeleteMessage, c2s::OutChannelDeletePart { channel_id: ChannelId(channel), force: true }), What::Plain),
        Ask::Bans => (c2s::OutBanListRequestMessage::new().send_with_result(con)?, What::Bans),
        Ask::Unban { id } => (out!(OutBanDelMessage, c2s::OutBanDelPart { ban_id: id }), What::Plain),
        Ask::Ban { uid, ip, name, secs, text } => {
            // The server reads these as patterns; an address or a name is meant as it stands.
            let u: Option<tsproto_types::UidBuf> = some(&uid).and_then(|u| { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(u.as_bytes()).ok().map(tsproto_types::UidBuf) });
            (out!(OutBanAddMessage, c2s::OutBanAddPart { ip: some(&ip).map(|i| exact(&i).into()), name: some(&name).map(|n| exact(&n).into()), uid: u.as_ref().map(|u| std::borrow::Cow::Borrowed(u.as_ref())), time: Some(Duration::seconds(secs.into())), ban_reason: some(&text) }), What::Plain)
        }
        Ask::Complaints => (out!(OutComplainListRequestMessage, c2s::OutComplainListRequestPart { target_client_db_id: None }), What::Complaints),
        Ask::Settle { target, from } => (out!(OutComplainDelMessage, c2s::OutComplainDelPart { target_client_db_id: ClientDbId(target), from_client_db_id: ClientDbId(from) }), What::Plain),
        Ask::Keys => (c2s::OutTokenListRequestMessage::new().send_with_result(con)?, What::Keys),
        Ask::KeyNew { group, channel, text } => (out!(OutTokenAddRequestMessage, c2s::OutTokenAddRequestPart { token_type: if channel == 0 { TokenType::ServerGroup } else { TokenType::ChannelGroup }, token_id1: group, token_id2: ChannelId(channel), token_description: some(&text), token_custom_set: None }), What::KeyNew),
        Ask::KeyDrop { key } => (out!(OutTokenDeleteMessage, c2s::OutTokenDeletePart { token: key.as_str().into() }), What::Plain),
        Ask::Server => (c2s::OutServerVariablesRequestMessage::new().send_with_result(con)?, What::Server),
        Ask::ServerSet { name, welcome, slots, password } => (out!(OutServerEditMessage, c2s::OutServerEditPart { name: name.map(Into::into), welcome_message: welcome.map(Into::into), max_clients: slots, password: secret(&password).1, ..nothing() }), What::Plain),
        Ask::FileDrop { channel, path, password } => (out!(OutDeleteFileMessage, c2s::OutDeleteFilePart { channel_id: ChannelId(channel), channel_password: secret(&Some(password)).1.unwrap_or_default(), name: path.as_str().into() }), What::Plain),
    })
}
/// `a.b` as a pattern that means only itself.
fn exact(s: &str) -> String { s.chars().flat_map(|c| (!c.is_alphanumeric() && c.is_ascii() && !" -_:@#%&,;'\"=<>!~`/".contains(c)).then_some('\\').into_iter().chain([c])).collect() }

impl Desk {
    pub fn ask(&mut self, con: &mut Connection, no: u32, a: Ask, emit: &Emit) {
        match send(con, a) { Ok((msg, what)) => self.open.push(Open { no, msg, what }), Err(e) => { tracing::warn!("admin: {e}"); say(emit, no, Some("lost".into()), json!(null)); } }
    }
    /// The text of a channel comes by another road than the word that all is well, and may be later than that. Known or not, after two
    /// seconds the page hears what there is; nothing at all means that we do not know it.
    pub fn look(&mut self, con: &Connection, emit: &Emit) {
        let Ok(s) = con.get_state() else { return };
        self.late.retain(|(no, ch, at)| { let t = s.channels.get(&ChannelId(*ch)).and_then(|c| c.optional_data.as_ref()).map(|o| &o.description); let wait = t.is_none() && at.elapsed().as_secs() < 2; if !wait { say(emit, *no, None, json!(t)); } wait });
    }
    pub fn lost(&mut self, emit: &Emit) { for l in self.late.drain(..) { say(emit, l.0, Some("lost".into()), json!(null)); } for o in self.open.drain(..) { say(emit, o.no, Some("lost".into()), json!(null)); } self.rows.clear(); }
    /// Rows come before the answer they belong to. Without an open question nobody wants them.
    pub fn hear(&mut self, m: &InMessage) {
        let mut put = |w: What, v: Value| if self.open.iter().any(|o| o.what == w) && self.rows.len() < 5000 { self.rows.push((w, v)); };
        match m {
            InMessage::BanList(l) => for b in l.iter() { put(What::Bans, json!({ "id": b.ban_id, "ip": b.ip, "name": b.name, "uid": b.uid.to_string(), "last": b.last_nickname, "at": b.created.unix_timestamp(), "secs": b.duration.whole_seconds(), "by": b.invoker_name, "text": b.reason, "hits": b.enforcements })) },
            InMessage::ComplainList(l) => for c in l.iter() { put(What::Complaints, json!({ "target": c.target_client_db_id.0, "name": c.target_name, "from": c.from_client_db_id.0, "by": c.from_name, "text": c.message, "at": c.timestamp.unix_timestamp() })) },
            InMessage::TokenList(l) => for t in l.iter() { put(What::Keys, json!({ "key": t.token, "channel": if t.token_type == TokenType::ChannelGroup { t.token_id2.0.to_string() } else { String::new() }, "group": t.token_id1, "at": t.token_create_time.unix_timestamp(), "text": t.token_description })) },
            InMessage::TokenAdd(l) => for t in l.iter() { put(What::KeyNew, json!(t.token)) },
            _ => {}
        }
    }
    /// True when the answer was for the page.
    pub fn answer(&mut self, con: &Connection, msg: MessageHandle, code: Option<String>, emit: &Emit) -> bool {
        let Some(i) = self.open.iter().position(|o| o.msg == msg) else { return false }; let o = self.open.remove(i);
        let mut rows = vec![]; self.rows.retain_mut(|r| if r.0 == o.what { rows.push(r.1.take()); false } else { true });
        // An empty list is said as an error.
        let code = code.filter(|c| !(c.ends_with("EmptyResult") && matches!(o.what, What::Bans | What::Complaints | What::Keys)));
        let s = con.get_state().ok();
        let data = match o.what {
            What::About(ch) if code.is_none() => { self.late.push((o.no, ch, std::time::Instant::now())); self.look(con, emit); return true; }
            What::Server => s.map_or(json!(null), |s| { let v = &s.server; json!({ "name": v.name, "welcome": v.welcome_message, "slots": v.max_clients, "locked": v.optional_data.as_ref().is_some_and(|o| o.has_password), "up": v.optional_data.as_ref().map(|o| o.uptime.whole_seconds()), "version": v.version.split_whitespace().next(), "os": v.platform }) }),
            _ => json!(rows),
        };
        say(emit, o.no, code, data); true
    }
}
fn say(emit: &Emit, no: u32, code: Option<String>, data: Value) { emit("admin", json!({ "no": no, "ok": code.is_none(), "code": code, "data": data })); }

fn nothing() -> c2s::OutServerEditPart<'static> {
    c2s::OutServerEditPart { server_id: None, name: None, welcome_message: None, max_clients: None, password: None, hostmessage: None, hostmessage_mode: None, hostbanner_url: None, hostbanner_gfx_url: None, hostbanner_gfx_interval: None, hostbutton_tooltip: None, hostbutton_url: None, hostbutton_gfx_url: None, icon: None, reserved_slots: None, hostbanner_mode: None, nickname: None, max_download_bandwidth_total: None, max_upload_bandwidth_total: None, download_quota: None, upload_quota: None, antiflood_points_tick_reduce: None, antiflood_points_to_command_block: None, antiflood_points_to_ip_block: None, codec_encryption_mode: None, needed_identity_security_level: None, default_server_group: None, default_channel_group: None, default_channel_admin_group: None, complain_autoban_count: None, complain_autoban_time: None, complain_remove_time: None, min_clients_in_channel_before_forced_silence: None, priority_speaker_dimm_modificator: None, phonetic_name: None, temp_channel_default_delete_delay: None, weblist_enabled: None, log_client: None, log_query: None, log_channel: None, log_permissions: None, log_server: None, log_filetransfer: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tsproto_packets::packets::{Direction, Flags, OutPacket, PacketType};
    #[test]
    fn a_ban_means_only_what_it_says() { assert_eq!((exact("10.0.0.1"), exact("سجاد (x)")), ("10\\.0\\.0\\.1".into(), "سجاد \\(x\\)".into())); }
    #[test]
    fn the_page_and_the_server_are_understood() {
        let a: Ask = serde_json::from_value(json!({ "do": "make", "parent": 0, "after": 3, "form": { "name": "x", "kind": "temp", "max": -1 } })).unwrap(); assert!(matches!(a, Ask::Make { after: 3, form: Form { max: Some(-1), .. }, .. }));
        assert!(matches!(serde_json::from_value(json!({ "do": "keyNew", "group": 6 })).unwrap(), Ask::KeyNew { group: 6, channel: 0, .. }));
        let p = OutPacket::new_with_dir(Direction::S2C, Flags::NEWPROTOCOL, PacketType::Command);
        let m = InMessage::new(&p.header(), b"notifybanlist banid=1 ip=10\\\\.0\\\\.0\\\\.1 name uid lastnickname created=5 duration=60 invokercldbid=2 invokername=a invokeruid=YQ== reason=r enforcements=0|banid=2 ip name=bad uid lastnickname=Bad created=6 duration=0 invokercldbid=2 invokername=a invokeruid=YQ== reason enforcements=3").unwrap();
        let InMessage::BanList(l) = m else { panic!() }; let l: Vec<_> = l.iter().map(|b| (b.ban_id, b.ip.clone(), b.name.clone(), b.last_nickname.clone())).collect();
        assert_eq!(l, [(1, "10\\.0\\.0\\.1".into(), "".into(), "".into()), (2, "".into(), "bad".into(), "Bad".into())]);
    }
}
