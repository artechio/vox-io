//! What an admin does with the server: channels, bans, complaints, keys, the server itself. The page asks with a number and gets one answer
//! with that number: what the server said, and the rows of a list. Who may do what is up to the server.
use crate::Emit;
use serde::Deserialize;
use serde_json::{json, Value};
use time::Duration;
use tsclientlib::{messages::{c2s, s2c::InMessage}, ChannelGroupId, ChannelId, ClientDbId, Codec, Connection, Error, GroupType, HostMessageMode, MessageHandle, OutCommandExt, PermissionType, ServerGroupId, TokenType};
use tsproto_packets::packets::{Direction, Flags as Sent, OutCommand, PacketType};

/// Only what is given is changed.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Form { name: Option<String>, topic: Option<String>, text: Option<String>, password: Option<String>, /** temp, semi or perm. */ kind: Option<String>, /** Below zero: no limit. */ max: Option<i32>, power: Option<i32>, music: Option<bool>, quality: Option<u8>, first: Option<bool>, /** Kept where the server has room for how the name is spoken: what the app allows in this channel (`ui/allow.js`). */ rule: Option<String> }

/// Who may come in and what the server does by itself. Only what is given is changed; the groups are those people get without anybody doing anything.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Guard { level: Option<u8>, sgroup: Option<u64>, cgroup: Option<u64>, /** Whoever makes a channel gets this role in it. */ maker: Option<u64>, /** So many complaints are a ban, for so long, and are forgotten after so long. */ strikes: Option<u32>, out: Option<u32>, forget: Option<u32>, /** Every command costs points; so many are taken off again and again, and above these a command or the address is refused. */ calm: Option<u32>, block: Option<u32>, shut: Option<u32> }

/// Whose permissions: those of a server group, a channel group, a channel, one person on the whole server (by the number in the database), or that person in one channel.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Of { Server, Sgroup, Cgroup, Channel, Client, There }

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
    Server, ServerSet { name: Option<String>, welcome: Option<String>, slots: Option<u16>, password: Option<String>, /** The picture, where a click on it leads, and after how many seconds it is fetched anew. */ banner: Option<String>, link: Option<String>, every: Option<u32>, /** What everybody is told when they come in, and how: 0 not at all, 1 a line, 2 a window, 3 a window and out again. */ host: Option<String>, host_mode: Option<u8>, /** The button of the server: its words, where it leads, its picture. */ button: Option<String>, button_link: Option<String>, button_gfx: Option<String> },
    Guard { form: Guard },
    /// Everybody who was ever here, a page at a time, or those whose name (or unique id) is like this; and forgetting one of them.
    People { #[serde(default)] from: u32, #[serde(default)] find: String }, Forget { db: u64 },
    /// The log of the server, the newest first; `from`: where the last page ended.
    Log { #[serde(default)] from: Option<u64> },
    /// Passwords that end by themselves, with the channel they lead to.
    Passes, PassNew { password: String, #[serde(default)] text: String, secs: u32, #[serde(default)] channel: u64, #[serde(default)] room: String }, PassDrop { password: String },
    /// Every permission of one person in one channel, with where it comes from.
    Whence { db: u64, channel: u64 },
    /// The permissions there are, with what the server says about them.
    Names, Perms { of: Of, id: u64, /** Only for `There`. */ #[serde(default)] channel: u64 },
    /// By name, never by number: a list that is counted wrongly must not give somebody another right than the one on the screen.
    PermSet { of: Of, id: u64, perm: String, value: i32, #[serde(default)] skip: bool, #[serde(default)] neg: bool, #[serde(default)] channel: u64 }, PermDrop { of: Of, id: u64, perm: String, #[serde(default)] channel: u64 },
    /// A new group, empty or like another one.
    GroupNew { of: Of, name: String, #[serde(default)] like: Option<u64> }, GroupName { of: Of, id: u64, name: String }, GroupDrop { of: Of, id: u64 },
    /// Who is in a server group, and who has which role in a channel.
    Members { group: u64 }, MemberAdd { group: u64, db: u64 }, MemberDrop { group: u64, db: u64 },
    Roles { channel: u64 }, Role { channel: u64, db: u64, group: u64 },
    /// Somebody who may not be here, by the number in the database or by unique id.
    Known { db: u64 }, Number { uid: String },
    /// An icon that is on the server already; 0 takes it away.
    Icon { of: Of, id: u64, icon: u32 },
    /// Messages for people who are not here.
    Inbox, Letter { id: u32 }, LetterNew { uid: String, subject: String, text: String }, LetterDrop { id: u32 }, LetterSeen { id: u32, on: bool },
    Files { channel: u64, path: String, #[serde(default)] password: String }, FileName { channel: u64, path: String, to: String, #[serde(default)] password: String }, FileDir { channel: u64, path: String, #[serde(default)] password: String },
    /// A file in the storage of a channel.
    FileDrop { channel: u64, path: String, #[serde(default)] password: String },
}
struct Open { no: u32, msg: MessageHandle, what: What }
#[derive(Clone, Copy, PartialEq)]
enum What { Plain, About(u64), Bans, Complaints, Keys, KeyNew, Server, Names, Perms, Members, Roles, Known, Inbox, Letter, Files, People, Log, Passes, Whence }
impl What { /** An empty list is said as an error. */ fn list(self) -> bool { matches!(self, What::Bans | What::Complaints | What::Keys | What::Perms | What::Members | What::Roles | What::Inbox | What::Files | What::People | What::Log | What::Passes | What::Whence) } }
impl Ask {
    /// The password of a channel, which the page knows only locked.
    pub fn secret(&mut self) -> Option<&mut String> { match self { Ask::FileDrop { password, .. } | Ask::Files { password, .. } | Ask::FileName { password, .. } | Ask::FileDir { password, .. } | Ask::PassNew { room: password, .. } => Some(password), _ => None } }
}

#[derive(Default)]
pub struct Desk { late: Vec<(u32, u64, std::time::Instant)>, open: Vec<Open>, rows: Vec<(What, Value)>, /** The last number in the list of permissions. */ count: u32, /** Where the next page of the log begins. */ page: u64 }

fn some(s: &str) -> Option<std::borrow::Cow<'_, str>> { (!s.trim().is_empty()).then(|| s.trim().into()) }
fn secret(p: &Option<String>) -> (Option<bool>, Option<std::borrow::Cow<'static, str>>) { match p.as_deref() { None => (None, None), Some("") => (Some(false), Some("".into())), Some(p) => (Some(true), Some(tsproto_types::crypto::encode_password(p.as_bytes()).into())) } }
type Flags = (Option<bool>, Option<bool>);
fn stays(k: &Option<String>) -> Flags { match k.as_deref() { Some("perm") => (Some(true), Some(false)), Some("semi") => (Some(false), Some(true)), Some(_) => (Some(false), Some(false)), None => (None, None) } }
fn uid(s: &str) -> Option<tsproto_types::UidBuf> { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(s.trim().as_bytes()).ok().filter(|b| !b.is_empty()).map(tsproto_types::UidBuf) }
/// What the server is told when a group, a channel or a person cannot have this at all.
fn never() -> Error { Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, "makes no sense")) }
fn codec(m: Option<bool>) -> Option<Codec> { m.map(|m| if m { Codec::OpusMusic } else { Codec::OpusVoice }) }

fn send(con: &mut Connection, a: Ask) -> Result<(MessageHandle, What), Error> {
    macro_rules! out { ($msg:ident, $part:expr) => { c2s::$msg::new(&mut std::iter::once($part)).send_with_result(con)? } }
    Ok(match a {
        Ask::About { channel } => (out!(OutChannelDescriptionRequestMessage, c2s::OutChannelDescriptionRequestPart { channel_id: ChannelId(channel) }), What::About(channel)),
        Ask::Make { parent, after, form: f } => {
            let ((has, pass), (perm, semi)) = (secret(&f.password), stays(&f.kind));
            (out!(OutChannelCreateMessage, c2s::OutChannelCreatePart { parent_id: Some(ChannelId(parent)), name: f.name.unwrap_or_default().into(), topic: f.topic.map(Into::into), description: f.text.map(Into::into), has_password: has.filter(|h| *h), password: pass.filter(|p| !p.is_empty()), codec: codec(f.music), codec_quality: f.quality.map(|q| q.min(10)),
                max_clients: f.max.map(|m| m.max(-1)), max_family_clients: None, order: Some(ChannelId(after)), is_unencrypted: None, delete_delay: None, is_max_clients_unlimited: f.max.map(|m| m < 0), is_max_family_clients_unlimited: None, inherits_max_family_clients: None, phonetic_name: f.rule.map(Into::into), is_permanent: perm, is_semi_permanent: semi, is_default: None }), What::Plain)
        }
        Ask::Edit { channel, form: f } => {
            let ((has, pass), (perm, semi)) = (secret(&f.password), stays(&f.kind));
            (out!(OutChannelEditMessage, c2s::OutChannelEditPart { channel_id: ChannelId(channel), order: None, name: f.name.map(Into::into), topic: f.topic.map(Into::into), is_default: f.first.filter(|d| *d), has_password: has, password: pass, is_permanent: perm, is_semi_permanent: semi, codec: codec(f.music), codec_quality: f.quality.map(|q| q.min(10)), needed_talk_power: f.power,
                max_clients: f.max.map(|m| m.max(-1)), max_family_clients: None, codec_latency_factor: None, is_unencrypted: None, delete_delay: None, is_max_clients_unlimited: f.max.map(|m| m < 0), is_max_family_clients_unlimited: None, inherits_max_family_clients: None, phonetic_name: f.rule.map(Into::into), description: f.text.map(Into::into) }), What::Plain)
        }
        // Among its neighbours a channel is not moved but changed: a move to where it is already is refused (`ChannelAlreadyIn`), whatever the order.
        Ask::Place { channel, parent, after } if con.get_state().is_ok_and(|s| s.channels.get(&ChannelId(channel)).is_some_and(|c| c.parent.0 == parent)) => (out!(OutChannelEditMessage, c2s::OutChannelEditPart { order: Some(ChannelId(after)), ..same(channel) }), What::Plain),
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
        Ask::ServerSet { name, welcome, slots, password, banner, link, every, host, host_mode, button, button_link, button_gfx } => (out!(OutServerEditMessage, c2s::OutServerEditPart { hostbutton_tooltip: button.map(Into::into), hostbutton_url: button_link.map(Into::into), hostbutton_gfx_url: button_gfx.map(Into::into), hostmessage: host.map(Into::into), hostmessage_mode: host_mode.map(|m| match m { 1 => HostMessageMode::Log, 2 => HostMessageMode::Modal, 3 => HostMessageMode::Modalquit, _ => HostMessageMode::None }), hostbanner_gfx_url: banner.map(Into::into), hostbanner_url: link.map(Into::into), hostbanner_gfx_interval: every.map(|s| Duration::seconds(s.into())), name: name.map(Into::into), welcome_message: welcome.map(Into::into), max_clients: slots, password: secret(&password).1, ..nothing() }), What::Plain),
        Ask::Guard { form: g } => { let secs = |s: Option<u32>| s.map(|s| Duration::seconds(s.into())); (out!(OutServerEditMessage, c2s::OutServerEditPart { needed_identity_security_level: g.level, default_server_group: g.sgroup.map(ServerGroupId), default_channel_group: g.cgroup.map(ChannelGroupId), default_channel_admin_group: g.maker.map(ChannelGroupId), complain_autoban_count: g.strikes, complain_autoban_time: secs(g.out), complain_remove_time: secs(g.forget), antiflood_points_tick_reduce: g.calm, antiflood_points_to_command_block: g.block, antiflood_points_to_ip_block: g.shut, ..nothing() }), What::Plain) }
        Ask::People { from, find } if find.trim().is_empty() => (out!(OutClientDbListRequestMessage, c2s::OutClientDbListRequestPart { offset: Some(from), limit: Some(PAGE) }), What::People),
        Ask::People { find, .. } => (search(find.trim()).send_with_result(con)?, What::People),
        Ask::Forget { db } => (out!(OutClientDbDeleteMessage, c2s::OutClientDbDeletePart { client_db_id: ClientDbId(db) }), What::Plain),
        Ask::Log { from } => (out!(OutLogViewMessage, c2s::OutLogViewPart { lines: Some(100), reverse: Some(true), instance_log: Some(false), offset: from }), What::Log),
        Ask::Passes => (c2s::OutServerTempPasswordListRequestMessage::new().send_with_result(con)?, What::Passes),
        Ask::PassNew { password, text, secs, channel, room } => (out!(OutServerTempPasswordAddMessage, c2s::OutServerTempPasswordAddPart { password: password.into(), description: text.into(), duration: Duration::seconds(secs.into()), target_channel_id: ChannelId(channel), target_channel_password: room.into() }), What::Plain),
        Ask::PassDrop { password } => (out!(OutServerTempPasswordDelMessage, c2s::OutServerTempPasswordDelPart { password: password.into() }), What::Plain),
        Ask::Whence { db, channel } => (out!(OutPermOverviewRequestMessage, c2s::OutPermOverviewRequestPart { channel_id: ChannelId(channel), client_db_id: ClientDbId(db), permission_id: Some(tsclientlib::Permission(0)), permission_name_id: None }), What::Whence),
        Ask::FileDrop { channel, path, password } => (out!(OutDeleteFileMessage, c2s::OutDeleteFilePart { channel_id: ChannelId(channel), channel_password: pass(password), name: path.as_str().into() }), What::Plain),
        Ask::Names => (c2s::OutPermListRequestMessage::new().send_with_result(con)?, What::Names),
        Ask::Perms { of, id, channel } => (match of {
            Of::Sgroup => out!(OutServerGroupPermListRequestMessage, c2s::OutServerGroupPermListRequestPart { server_group_id: ServerGroupId(id) }),
            Of::Cgroup => out!(OutChannelGroupPermListRequestMessage, c2s::OutChannelGroupPermListRequestPart { channel_group: ChannelGroupId(id) }),
            Of::Channel => out!(OutChannelPermListRequestMessage, c2s::OutChannelPermListRequestPart { channel_id: ChannelId(id) }),
            Of::Client => out!(OutClientPermListRequestMessage, c2s::OutClientPermListRequestPart { client_db_id: ClientDbId(id) }),
            Of::There => out!(OutChannelClientPermListRequestMessage, c2s::OutChannelClientPermListRequestPart { channel_id: ChannelId(channel), client_db_id: ClientDbId(id) }),
            Of::Server => return Err(never()),
        }, What::Perms),
        Ask::PermSet { of, id, perm, value, skip, neg, channel } => (perm_set(con, of, (id, channel), &perm, value, skip, neg)?, What::Plain),
        Ask::PermDrop { of, id, perm, channel } => (perm_drop(con, of, (id, channel), &perm)?, What::Plain),
        Ask::GroupNew { of: Of::Sgroup, name, like: Some(g) } => (out!(OutServerGroupCopyMessage, c2s::OutServerGroupCopyPart { source_server_group_id: ServerGroupId(g), target_server_group_id: ServerGroupId(0), name: name.into(), group_type: GroupType::Regular }), What::Plain),
        Ask::GroupNew { of: Of::Sgroup, name, like: None } => (out!(OutServerGroupAddMessage, c2s::OutServerGroupAddPart { name: name.into(), group_type: Some(GroupType::Regular) }), What::Plain),
        Ask::GroupNew { of: Of::Cgroup, name, like: Some(g) } => (out!(OutChannelGroupCopyMessage, c2s::OutChannelGroupCopyPart { source_channel_group_id: ChannelGroupId(g), target_channel_group_id: ChannelGroupId(0), name: name.into(), group_type: GroupType::Regular }), What::Plain),
        Ask::GroupNew { of: Of::Cgroup, name, like: None } => (out!(OutChannelGroupAddMessage, c2s::OutChannelGroupAddPart { name: name.into(), group_type: Some(GroupType::Regular) }), What::Plain),
        Ask::GroupName { of: Of::Sgroup, id, name } => (out!(OutServerGroupRenameMessage, c2s::OutServerGroupRenamePart { server_group_id: ServerGroupId(id), name: name.into() }), What::Plain),
        Ask::GroupName { of: Of::Cgroup, id, name } => (out!(OutChannelGroupRenameMessage, c2s::OutChannelGroupRenamePart { channel_group: ChannelGroupId(id), name: name.into() }), What::Plain),
        Ask::GroupDrop { of: Of::Sgroup, id } => (out!(OutServerGroupDelMessage, c2s::OutServerGroupDelPart { server_group_id: ServerGroupId(id), force: true }), What::Plain),
        Ask::GroupDrop { of: Of::Cgroup, id } => (out!(OutChannelGroupDelMessage, c2s::OutChannelGroupDelPart { channel_group: ChannelGroupId(id), force: true }), What::Plain),
        Ask::GroupNew { .. } | Ask::GroupName { .. } | Ask::GroupDrop { .. } => return Err(never()),
        Ask::Members { group } => (out!(OutServerGroupClientListRequestMessage, c2s::OutServerGroupClientListRequestPart { server_group_id: ServerGroupId(group) }), What::Members),
        Ask::MemberAdd { group, db } => (out!(OutServerGroupAddClientMessage, c2s::OutServerGroupAddClientPart { server_group_id: ServerGroupId(group), client_db_id: ClientDbId(db) }), What::Plain),
        Ask::MemberDrop { group, db } => (out!(OutServerGroupDelClientMessage, c2s::OutServerGroupDelClientPart { server_group_id: ServerGroupId(group), client_db_id: ClientDbId(db) }), What::Plain),
        Ask::Roles { channel } => (out!(OutChannelGroupClientListRequestMessage, c2s::OutChannelGroupClientListRequestPart { channel_id: Some(ChannelId(channel)), client_db_id: None, channel_group: None }), What::Roles),
        Ask::Role { channel, db, group } => (out!(OutSetClientChannelGroupMessage, c2s::OutSetClientChannelGroupPart { channel_group: ChannelGroupId(group), channel_id: ChannelId(channel), client_db_id: ClientDbId(db) }), What::Plain),
        Ask::Known { db } => (out!(OutClientNameFromDbIdRequestMessage, c2s::OutClientNameFromDbIdRequestPart { client_db_id: ClientDbId(db) }), What::Known),
        Ask::Number { uid: u } => { let u = uid(&u).ok_or_else(never)?; (out!(OutClientDbIdFromUidRequestMessage, c2s::OutClientDbIdFromUidRequestPart { client_uid: std::borrow::Cow::Borrowed(u.as_ref()) }), What::Known) }
        Ask::Icon { of: Of::Server, icon, .. } => (out!(OutServerEditMessage, c2s::OutServerEditPart { icon: Some(tsclientlib::IconId(icon)), ..nothing() }), What::Plain),
        Ask::Icon { of, id, icon: 0 } => (perm_drop(con, of, (id, 0), ICON)?, What::Plain),
        Ask::Icon { of, id, icon } => (perm_set(con, of, (id, 0), ICON, icon as i32, false, false)?, What::Plain),
        Ask::Inbox => (c2s::OutOfflineMessageListRequestMessage::new().send_with_result(con)?, What::Inbox),
        Ask::Letter { id } => (out!(OutOfflineMessageGetMessage, c2s::OutOfflineMessageGetPart { message_id: id }), What::Letter),
        Ask::LetterNew { uid: u, subject, text } => { let u = uid(&u).ok_or_else(never)?; (out!(OutOfflineMessageAddMessage, c2s::OutOfflineMessageAddPart { client_uid: std::borrow::Cow::Borrowed(u.as_ref()), subject: subject.into(), message: text.into() }), What::Plain) }
        Ask::LetterDrop { id } => (out!(OutOfflineMessageDelMessage, c2s::OutOfflineMessageDelPart { message_id: id }), What::Plain),
        Ask::LetterSeen { id, on } => (out!(OutOfflineMessageUpdateFlagMessage, c2s::OutOfflineMessageUpdateFlagPart { message_id: id, is_read: on }), What::Plain),
        Ask::Files { channel, path, password } => (out!(OutFileListRequestMessage, c2s::OutFileListRequestPart { channel_id: ChannelId(channel), channel_password: pass(password), path: path.into() }), What::Files),
        Ask::FileName { channel, path, to, password } => (out!(OutRenameFileMessage, c2s::OutRenameFilePart { channel_id: ChannelId(channel), channel_password: pass(password), target_channel_id: None, target_channel_password: None, old_name: path.into(), new_name: to.into() }), What::Plain),
        Ask::FileDir { channel, path, password } => (out!(OutCreateDirectoryMessage, c2s::OutCreateDirectoryPart { channel_id: ChannelId(channel), channel_password: pass(password), directory_name: path.into() }), What::Plain),
    })
}
const PAGE: u32 = 100;
/// The generated question knows no options: `-details` brings more than the number, `-uid` looks for the unique id.
fn search(find: &str) -> OutCommand {
    let mut c = OutCommand::new(Direction::C2S, Sent::empty(), PacketType::Command, "clientdbfind");
    if uid(find).is_some_and(|u| u.0.len() == 20) { c.write_arg("pattern", &find); c.write_bin_arg("-uid", b""); }
    else { let plain: String = find.chars().flat_map(|c| matches!(c, '%' | '_' | '\\').then_some('\\').into_iter().chain([c])).collect(); c.write_arg("pattern", &format!("%{plain}%")); }
    c.write_bin_arg("-details", b""); c
}
fn same(channel: u64) -> c2s::OutChannelEditPart<'static> {
    c2s::OutChannelEditPart { channel_id: ChannelId(channel), order: None, name: None, topic: None, is_default: None, has_password: None, password: None, is_permanent: None, is_semi_permanent: None, codec: None, codec_quality: None, needed_talk_power: None, max_clients: None, max_family_clients: None, codec_latency_factor: None, is_unencrypted: None, delete_delay: None, is_max_clients_unlimited: None, is_max_family_clients_unlimited: None, inherits_max_family_clients: None, phonetic_name: None, description: None }
}
const ICON: &str = "i_icon_id";
fn pass(p: String) -> std::borrow::Cow<'static, str> { secret(&Some(p)).1.unwrap_or_default() }
/// Only server groups know "skip" and "negate" both; a person has "skip", and a channel or its groups neither.
fn perm_set(con: &mut Connection, of: Of, (id, channel): (u64, u64), perm: &str, value: i32, skip: bool, neg: bool) -> Result<MessageHandle, Error> {
    let name = || Some(perm.into());
    match of {
        Of::Sgroup => c2s::OutServerGroupAddPermMessage::new(&mut std::iter::once(c2s::OutServerGroupAddPermPart { server_group_id: ServerGroupId(id), permission_id: None, permission_name_id: name(), permission_value: value, permission_negated: neg, permission_skip: skip })).send_with_result(con),
        Of::Cgroup => c2s::OutChannelGroupAddPermMessage::new(&mut std::iter::once(c2s::OutChannelGroupAddPermPart { channel_group: ChannelGroupId(id), permission_id: None, permission_name_id: name(), permission_value: value })).send_with_result(con),
        Of::Channel => c2s::OutChannelAddPermMessage::new(&mut std::iter::once(c2s::OutChannelAddPermPart { channel_id: ChannelId(id), permission_id: None, permission_name_id: name(), permission_value: value })).send_with_result(con),
        Of::Client => c2s::OutClientAddPermMessage::new(&mut std::iter::once(c2s::OutClientAddPermPart { client_db_id: ClientDbId(id), permission_id: None, permission_name_id: name(), permission_value: value, permission_skip: skip })).send_with_result(con),
        Of::There => c2s::OutChannelClientAddPermMessage::new(&mut std::iter::once(c2s::OutChannelClientAddPermPart { channel_id: ChannelId(channel), client_db_id: ClientDbId(id), permission_id: None, permission_name_id: name(), permission_value: value })).send_with_result(con),
        Of::Server => Err(never()),
    }
}
fn perm_drop(con: &mut Connection, of: Of, (id, channel): (u64, u64), perm: &str) -> Result<MessageHandle, Error> {
    let name = || Some(perm.into());
    match of {
        Of::Sgroup => c2s::OutServerGroupDelPermMessage::new(&mut std::iter::once(c2s::OutServerGroupDelPermPart { server_group_id: ServerGroupId(id), permission_id: None, permission_name_id: name() })).send_with_result(con),
        Of::Cgroup => c2s::OutChannelGroupDelPermMessage::new(&mut std::iter::once(c2s::OutChannelGroupDelPermPart { channel_group: ChannelGroupId(id), permission_id: None, permission_name_id: name() })).send_with_result(con),
        Of::Channel => c2s::OutChannelDelPermMessage::new(&mut std::iter::once(c2s::OutChannelDelPermPart { channel_id: ChannelId(id), permission_id: None, permission_name_id: name() })).send_with_result(con),
        Of::Client => c2s::OutClientDelPermMessage::new(&mut std::iter::once(c2s::OutClientDelPermPart { client_db_id: ClientDbId(id), permission_id: None, permission_name_id: name() })).send_with_result(con),
        Of::There => c2s::OutChannelClientDelPermMessage::new(&mut std::iter::once(c2s::OutChannelClientDelPermPart { channel_id: ChannelId(channel), client_db_id: ClientDbId(id), permission_id: None, permission_name_id: name() })).send_with_result(con),
        Of::Server => Err(never()),
    }
}
/// The permissions the library knows, for a server that does not tell us its own: number, name, meaning.
fn names() -> Vec<Value> {
    include_str!("../../vendor/tsclientlib/utils/tsproto-structs/declarations/Permissions.csv").lines().skip(1).enumerate().skip(1).filter_map(|(i, l)| l.split_once(',').map(|(n, d)| json!({ "id": i, "name": n, "text": d.trim_matches('"') }))).collect()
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
    pub fn lost(&mut self, emit: &Emit) { for l in self.late.drain(..) { say(emit, l.0, Some("lost".into()), json!(null)); } for o in self.open.drain(..) { say(emit, o.no, Some("lost".into()), json!(null)); } self.rows.clear(); self.count = 0; }
    /// Rows come before the answer they belong to. Without an open question nobody wants them.
    pub fn hear(&mut self, m: &InMessage) {
        let mut put = |w: What, v: Value| if self.open.iter().any(|o| o.what == w) && self.rows.len() < 50_000 { self.rows.push((w, v)); };
        match m {
            InMessage::BanList(l) => for b in l.iter() { put(What::Bans, json!({ "id": b.ban_id, "ip": b.ip, "name": b.name, "uid": b.uid.to_string(), "last": b.last_nickname, "at": b.created.unix_timestamp(), "secs": b.duration.whole_seconds(), "by": b.invoker_name, "text": b.reason, "hits": b.enforcements })) },
            InMessage::ComplainList(l) => for c in l.iter() { put(What::Complaints, json!({ "target": c.target_client_db_id.0, "name": c.target_name, "from": c.from_client_db_id.0, "by": c.from_name, "text": c.message, "at": c.timestamp.unix_timestamp() })) },
            InMessage::TokenList(l) => for t in l.iter() { put(What::Keys, json!({ "key": t.token, "channel": if t.token_type == TokenType::ChannelGroup { t.token_id2.0.to_string() } else { String::new() }, "group": t.token_id1, "at": t.token_create_time.unix_timestamp(), "text": t.token_description })) },
            InMessage::TokenAdd(l) => for t in l.iter() { put(What::KeyNew, json!(t.token)) },
            // For a client the numbers are not said: the names stand in their order, from 1, behind the ends of the groups they belong to.
            InMessage::PermList(l) => for p in l.iter() { let Some(name) = p.permission_name.as_ref().filter(|n| !n.is_empty()) else { continue }; let id = p.permission_id.map_or(self.count + 1, |i| i.0); self.count = id; put(What::Names, json!({ "id": id, "name": name, "text": p.permission_description })) },
            InMessage::ServerGroupPermList(l) => for p in l.iter() { put(What::Perms, perm(p.permission_id, &p.permission_name_id, p.permission_value, p.permission_skip, p.permission_negated)) },
            InMessage::ChannelGroupPermList(l) => for p in l.iter() { put(What::Perms, perm(p.permission_id, &p.permission_name_id, p.permission_value, p.permission_skip, p.permission_negated)) },
            InMessage::ClientPermList(l) => for p in l.iter() { put(What::Perms, perm(p.permission_id, &p.permission_name_id, p.permission_value, p.permission_skip, p.permission_negated)) },
            InMessage::ChannelClientPermList(l) => for p in l.iter() { put(What::Perms, perm(p.permission_id, &p.permission_name_id, p.permission_value, p.permission_skip, p.permission_negated)) },
            InMessage::ChannelPermList(l) => for p in l.iter() { put(What::Perms, perm(Some(p.permission_id), &None, p.permission_value, p.permission_skip, p.permission_negated)) },
            InMessage::ServerGroupClientList(l) => for c in l.iter().filter(|c| c.client_db_id.0 > 0) { put(What::Members, json!({ "db": c.client_db_id.0, "name": c.name, "uid": c.uid.as_ref().map(|u| u.to_string()) })) },
            InMessage::ChannelGroupClientList(l) => for c in l.iter().filter(|c| c.client_db_id.0 > 0) { put(What::Roles, json!({ "db": c.client_db_id.0, "group": c.channel_group.0 })) },
            InMessage::ClientNameFromDbId(l) => for c in l.iter() { put(What::Known, json!({ "db": c.client_db_id.0, "name": c.name, "uid": c.client_uid.to_string() })) },
            InMessage::ClientDbIdFromUid(l) => for c in l.iter() { put(What::Known, json!({ "db": c.client_db_id.0, "uid": c.client_uid.to_string() })) },
            InMessage::OfflineMessageList(l) => for m in l.iter() { put(What::Inbox, json!({ "id": m.message_id, "uid": m.client_uid.to_string(), "subject": m.subject, "at": m.timestamp.unix_timestamp(), "seen": m.is_read })) },
            InMessage::OfflineMessage(l) => for m in l.iter() { put(What::Letter, json!({ "id": m.message_id, "uid": m.client_uid.to_string(), "subject": m.subject, "text": m.message, "at": m.timestamp.unix_timestamp() })) },
            InMessage::ClientDbList(l) => for c in l.iter().filter(|c| c.client_db_id.0 > 0) { put(What::People, json!({ "db": c.client_db_id.0, "uid": c.uid.to_string(), "name": c.name, "at": c.last_connected.unix_timestamp(), "since": c.created.unix_timestamp(), "times": c.connections_total, "text": c.description, "ip": c.last_ip })) },
            InMessage::ClientDbFind(l) => for c in l.iter().filter(|c| c.client_db_id.0 > 0) { put(What::People, json!({ "db": c.client_db_id.0, "uid": c.uid.to_string(), "name": c.name, "at": c.last_connected.unix_timestamp(), "times": c.connections_total })) },
            InMessage::ServerLog(l) => { for r in l.iter() { put(What::Log, json!(r.log)); } if let Some(r) = l.iter().next() { self.page = r.last_offset; } }
            InMessage::ServerTempPasswordList(l) => for p in l.iter().filter(|p| !p.password_clear.is_empty()) { put(What::Passes, json!({ "password": p.password_clear, "by": p.nickname, "text": p.description, "end": p.end.unix_timestamp(), "channel": p.target_channel_id.0.to_string() })) },
            InMessage::PermOverview(l) => for p in l.iter() { put(What::Whence, json!({ "of": match p.permission_type { PermissionType::ServerGroup => "sgroup", PermissionType::GlobalClient => "client", PermissionType::Channel => "channel", PermissionType::ChannelGroup => "cgroup", PermissionType::ChannelClient => "there" }, "a": p.id1, "b": p.id2, "id": p.permission_id.0, "value": p.permission_value, "neg": p.permission_negated, "skip": p.permission_skip })) },
            InMessage::FileList(l) => for f in l.iter().filter(|f| !f.name.is_empty()) { put(What::Files, json!({ "name": f.name, "size": f.size, "at": f.date_time.unix_timestamp(), "dir": !f.is_file })) },
            _ => {}
        }
    }
    /// True when the answer was for the page.
    pub fn answer(&mut self, con: &Connection, msg: MessageHandle, code: Option<String>, lack: Option<u32>, emit: &Emit) -> bool {
        let Some(i) = self.open.iter().position(|o| o.msg == msg) else { return false }; let o = self.open.remove(i);
        let mut rows = vec![]; self.rows.retain_mut(|r| if r.0 == o.what { rows.push(r.1.take()); false } else { true });
        // An empty list is said as an error.
        let code = code.filter(|c| !(c.ends_with("EmptyResult") && o.what.list()));
        let s = con.get_state().ok();
        if o.what == What::Names { self.count = 0; let guess = code.is_some() || rows.is_empty(); let all = if guess { names() } else { rows }; emit("admin", json!({ "no": o.no, "ok": true, "code": null, "data": all, "guess": guess })); return true; }
        let data = match o.what {
            What::About(ch) if code.is_none() => { self.late.push((o.no, ch, std::time::Instant::now())); self.look(con, emit); return true; }
            What::Server => s.map_or(json!(null), |s| { let v = &s.server; json!({ "name": v.name, "welcome": v.welcome_message, "slots": v.max_clients, "banner": v.hostbanner_gfx_url, "link": v.hostbanner_url, "button": v.hostbutton_tooltip, "button_link": v.hostbutton_url, "button_gfx": v.hostbutton_gfx_url, "host": v.hostmessage, "host_mode": how(v.hostmessage_mode), "every": v.hostbanner_gfx_interval.whole_seconds(), "locked": v.optional_data.as_ref().is_some_and(|o| o.has_password), "up": v.optional_data.as_ref().map(|o| o.uptime.whole_seconds()), "version": v.version.split_whitespace().next(), "os": v.platform,
                "guard": v.optional_data.as_ref().map(|o| json!({ "level": o.needed_identity_security_level, "sgroup": v.default_server_group.0, "cgroup": v.default_channel_group.0, "maker": o.default_channel_admin_group.0, "strikes": o.complain_autoban_count, "out": o.complain_autoban_time.whole_seconds(), "forget": o.complain_remove_time.whole_seconds(), "calm": o.antiflood_points_tick_reduce, "block": o.antiflood_points_to_command_block, "shut": o.antiflood_points_to_ip_block })) }) }),
            What::Log => json!({ "lines": rows, "next": std::mem::take(&mut self.page) }),
            _ => json!(rows),
        };
        if code.is_some() { emit("admin", json!({ "no": o.no, "ok": false, "code": code, "data": data, "lack": lack })); } else { say(emit, o.no, None, data); } true
    }
}
/// Above this bit stands how much power is needed to change the permission itself ("grant").
const GRANT: u32 = 0x8000;
fn perm(id: Option<tsclientlib::Permission>, name: &Option<String>, value: i32, skip: bool, neg: bool) -> Value {
    let id = id.map_or(0, |i| i.0); json!({ "id": id & !GRANT, "name": name, "grant": id & GRANT != 0, "value": value, "skip": skip, "neg": neg })
}
fn say(emit: &Emit, no: u32, code: Option<String>, data: Value) { emit("admin", json!({ "no": no, "ok": code.is_none(), "code": code, "data": data })); }

fn nothing() -> c2s::OutServerEditPart<'static> {
    c2s::OutServerEditPart { server_id: None, name: None, welcome_message: None, max_clients: None, password: None, hostmessage: None, hostmessage_mode: None, hostbanner_url: None, hostbanner_gfx_url: None, hostbanner_gfx_interval: None, hostbutton_tooltip: None, hostbutton_url: None, hostbutton_gfx_url: None, icon: None, reserved_slots: None, hostbanner_mode: None, nickname: None, max_download_bandwidth_total: None, max_upload_bandwidth_total: None, download_quota: None, upload_quota: None, antiflood_points_tick_reduce: None, antiflood_points_to_command_block: None, antiflood_points_to_ip_block: None, codec_encryption_mode: None, needed_identity_security_level: None, default_server_group: None, default_channel_group: None, default_channel_admin_group: None, complain_autoban_count: None, complain_autoban_time: None, complain_remove_time: None, min_clients_in_channel_before_forced_silence: None, priority_speaker_dimm_modificator: None, phonetic_name: None, temp_channel_default_delete_delay: None, weblist_enabled: None, log_client: None, log_query: None, log_channel: None, log_permissions: None, log_server: None, log_filetransfer: None }
}

/// How the message of the server is shown, as a number for the page.
pub fn how(m: HostMessageMode) -> u8 { match m { HostMessageMode::None => 0, HostMessageMode::Log => 1, HostMessageMode::Modal => 2, HostMessageMode::Modalquit => 3 } }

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
    }    /// The rows the page gets for what a server wrote, as if the question had been open.
    fn rows(what: What, lines: &[&[u8]]) -> Vec<Value> {
        let mut d = Desk { open: vec![Open { no: 1, msg: MessageHandle(1), what }], ..Default::default() }; let p = OutPacket::new_with_dir(Direction::S2C, Flags::NEWPROTOCOL, PacketType::Command);
        for l in lines { d.hear(&InMessage::new(&p.header(), l).unwrap()); } d.rows.into_iter().map(|r| r.1).collect()
    }
    #[test]
    fn permissions_are_told_apart() {
        // as a client gets them: no numbers, and in two pieces
        let n = rows(What::Names, &[b"notifypermissionlist group_id_end=0|group_id_end=2|permname=b_one permdesc=First|permname=i_two permdesc", b"notifypermissionlist permname=b_three permdesc=Third"]);
        assert_eq!(n.iter().map(|v| (v["id"].as_u64().unwrap(), v["name"].as_str().unwrap())).collect::<Vec<_>>(), [(1, "b_one"), (2, "i_two"), (3, "b_three")]);
        // and with them
        assert_eq!(rows(What::Names, &[b"notifypermissionlist permid=7 permname=b_x permdesc=y"])[0]["id"], 7);
        let p = rows(What::Perms, &[b"notifyservergrouppermlist sgid=6 permid=3 permvalue=75 permnegated=0 permskip=1|permid=32771 permvalue=100 permnegated=0 permskip=0"]);
        assert_eq!((&p[0]["id"], &p[0]["value"], &p[0]["skip"], &p[0]["grant"]), (&json!(3), &json!(75), &json!(true), &json!(false))); assert_eq!((&p[1]["id"], &p[1]["value"], &p[1]["grant"]), (&json!(3), &json!(100), &json!(true)));
        let c = rows(What::Perms, &[b"notifychannelpermlist cid=4 permid=5 permvalue=-1 permnegated=0 permskip=0"]); assert_eq!((&c[0]["id"], &c[0]["value"]), (&json!(5), &json!(-1)));
        let t = rows(What::Perms, &[b"notifychannelclientpermlist cid=1 cldbid=2 permid=183 permvalue=1 permnegated=0 permskip=0"]); assert_eq!((&t[0]["id"], &t[0]["value"]), (&json!(183), &json!(1))); assert!(matches!(serde_json::from_value(json!({ "do": "perms", "of": "there", "id": 2, "channel": 1 })).unwrap(), Ask::Perms { of: Of::There, id: 2, channel: 1 }));
        let all = names(); assert!(all.len() > 200 && all[0]["id"] == 1 && all.iter().any(|v| v["name"] == ICON));
    }
    #[test]
    fn files_and_letters_are_read() {
        let f = rows(What::Files, &[b"notifyfilelist cid=2 path=\\/ name=a\\sb.txt size=5000000000 datetime=5 type=1|name=maps size=0 datetime=6 type=0"]);
        assert_eq!((&f[0]["name"], &f[0]["size"], &f[0]["dir"]), (&json!("a b.txt"), &json!(5_000_000_000u64), &json!(false))); assert_eq!((&f[1]["name"], &f[1]["dir"]), (&json!("maps"), &json!(true)));
        let l = rows(What::Inbox, &[b"notifymessagelist msgid=4 cluid=YQ== subject=hi timestamp=9 flag_read=0"]); assert_eq!((&l[0]["id"], &l[0]["uid"], &l[0]["seen"]), (&json!(4), &json!("YQ=="), &json!(false)));
        let t = rows(What::Letter, &[b"notifymessage msgid=4 cluid=YQ== subject=hi message=there timestamp=9"]); assert_eq!(t[0]["text"], "there");
        // nobody asked: nothing is kept
        let mut d = Desk::default(); d.hear(&InMessage::new(&OutPacket::new_with_dir(Direction::S2C, Flags::NEWPROTOCOL, PacketType::Command).header(), b"notifymessagelist msgid=4 cluid=YQ== subject=hi timestamp=9 flag_read=0").unwrap()); assert!(d.rows.is_empty());
    }
    #[test]
    fn who_was_here_the_log_and_the_passwords() {
        let p = rows(What::People, &[b"notifyclientdblist cldbid=5 client_unique_identifier=YQ== client_nickname=A client_created=5 client_lastconnected=9 client_totalconnections=3 client_description client_lastip=::1|cldbid=6 client_unique_identifier=ServerQuery client_nickname=B client_created=5 client_lastconnected=8 client_totalconnections=0 client_description client_lastip"]);
        assert_eq!((p.len(), &p[0]["db"], &p[0]["at"], &p[0]["times"], &p[1]["name"]), (2, &json!(5), &json!(9), &json!(3), &json!("B")));
        assert_eq!(rows(What::People, &[b"notifyclientdbfind cldbid=5 client_unique_identifier=YQ== client_nickname=A client_lastconnected=9 client_totalconnections=3"])[0]["uid"], "YQ==");
        let l = rows(What::Log, &[br"notifyserverlog last_pos=7 file_size=90 l=a\pb|l=c"]); assert_eq!(l, [json!("a|b"), json!("c")]);
        let t = rows(What::Passes, &[br"notifyservertemppasswordlist nickname=S uid=YQ== desc=x pw_clear=a\sb start=1 end=61 tcid=4 tcpw"]); assert_eq!((&t[0]["password"], &t[0]["channel"], &t[0]["end"]), (&json!("a b"), &json!("4"), &json!(61)));
        let w = rows(What::Whence, &[b"notifypermoverview cldbid=5 cid=1 t=0 id1=6 id2=0 p=3 v=75 n=0 s=1|t=3 id1=1 id2=8 p=3 v=10 n=0 s=0"]); assert_eq!((&w[0]["of"], &w[0]["skip"], &w[1]["of"], &w[1]["b"], &w[1]["value"]), (&json!("sgroup"), &json!(true), &json!("cgroup"), &json!(8), &json!(10)));
    }
    /// A name is looked for as it is written, whatever it holds.
    #[test]
    fn a_search_is_no_pattern() {
        let t = |f: &str| String::from_utf8(search(f).into_packet().content().to_vec()).unwrap();
        assert_eq!(t("a b"), r"clientdbfind pattern=%a\sb% -details"); assert_eq!(t("50%_"), r"clientdbfind pattern=%50\\%\\_% -details");
        assert!(t("lknVNryNPbDTVPPaimAsaAOHQn8=").ends_with("= -uid -details") && !t("lknVNryNPbDTVPPaimAsaAOHQn8=").contains('%'));
    }
    #[test]
    fn what_makes_no_sense_is_not_asked() {
        for v in [json!({ "do": "perms", "of": "sgroup", "id": 6 }), json!({ "do": "permSet", "of": "client", "id": 3, "perm": "b_x", "value": 1 }), json!({ "do": "groupNew", "of": "cgroup", "name": "x", "like": 5 }), json!({ "do": "icon", "of": "server", "id": 0, "icon": 4000000000u32 }), json!({ "do": "files", "channel": 1, "path": "/" }), json!({ "do": "letterSeen", "id": 1, "on": true }), json!({ "do": "serverSet", "banner": "https://x/y.png" })] { serde_json::from_value::<Ask>(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}")); }
        assert!(serde_json::from_value::<Ask>(json!({ "do": "perms", "of": "world", "id": 6 })).is_err()); assert!(uid("").is_none() && uid("%%").is_none() && uid("YQ==").is_some());
    }
}
