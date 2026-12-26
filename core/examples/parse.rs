//! Feeds raw server lines through the same parser the connection uses.
use tsclientlib::messages::s2c::InMessage;
use tsproto_packets::packets::{Direction, Flags, OutPacket, PacketType};
fn main() {
    let base = |id: u32, name: &str, order: u32, extra: &str| format!("cid={id} cpid=0 channel_name={name} channel_topic channel_codec=4 channel_codec_quality=6 channel_maxclients=-1 channel_maxfamilyclients=-1 channel_order={order} channel_flag_permanent=1 channel_flag_semi_permanent=0 channel_flag_default=0 channel_flag_password=0 channel_codec_latency_factor=1 channel_codec_is_unencrypted=1 channel_delete_delay=0 channel_flag_maxclients_unlimited=1 channel_flag_maxfamilyclients_unlimited=0 channel_flag_maxfamilyclients_inherited=1 channel_needed_talk_power=0 channel_forced_silence=0 channel_name_phonetic channel_icon_id=0{extra}");
    let new = " channel_unique_identifier=0a1b channel_banner_gfx_url channel_banner_mode=0 channel_flag_private=0 channel_storage_quota";
    let cases = vec![
        ("plain", base(1, "a", 0, "")), ("new fields", base(1, "a", 0, new)), ("two", format!("{}|{}", base(1, "a", 0, new), base(2, "b", 1, new))),
        ("emoji", base(1, "games\\s🎮\\s⬇️", 0, new)), ("quota", base(1, "a", 0, " channel_storage_quota=18446744073709551615")), ("quota-1", base(1, "a", 0, " channel_storage_quota=-1")),
        ("icon neg", base(1, "a", 0, new).replace("icon_id=0", "icon_id=-1234567890")), ("icon big", base(1, "a", 0, new).replace("icon_id=0", "icon_id=3456789012")), ("icon empty", base(1, "a", 0, new).replace("icon_id=0", "icon_id")),
        ("delay big", base(1, "a", 0, new).replace("delete_delay=0", "delete_delay=4294967295")), ("codec5", base(1, "a", 0, new).replace("codec=4", "codec=5")), ("perm", base(1, "a", 0, new).replace("talk_power=0", "talk_power=2147483647")), ("private empty", base(1, "a", 0, " channel_flag_private")), ("banner", base(1, "a", 0, " channel_banner_mode=2")),
    ];
    let strip = |f: &str| { let b = base(3, "x", 0, new); b.split(' ').filter(|a| !a.starts_with(f)).collect::<Vec<_>>().join(" ") };
    let mut cases: Vec<(String, String)> = cases.into_iter().map(|(a, b)| (a.to_string(), b)).collect();
    for f in ["channel_codec_latency_factor", "channel_needed_talk_power", "channel_name_phonetic", "channel_icon_id", "channel_topic", "channel_codec_is_unencrypted", "channel_delete_delay", "channel_maxclients", "cpid", "channel_order", "cid=", "channel_name="] { cases.push((format!("without {f}"), strip(f))); }
    cases.push(("one bad of three".into(), format!("{}|{}|{}", base(1, "a", 0, new), strip("channel_name=").replace("cid=3", "cid=zz"), base(4, "d", 1, new))));
    for (n, c) in cases {
        let p = OutPacket::new_with_dir(Direction::S2C, Flags::NEWPROTOCOL, PacketType::Command);
        
        println!("{n}: {}", match InMessage::new(&p.header(), format!("channellist {c}").as_bytes()) { Ok(InMessage::ChannelList(l)) => format!("ok {:?}", l.iter().map(|c| (c.channel_id.0, c.name.clone(), c.storage_quota)).collect::<Vec<_>>()), Ok(_) => "other".into(), Err(e) => e.to_string() });
    }
}
