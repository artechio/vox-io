//! The engine without a window, for `test/live.py`: a line of JSON in is a command of the page, a line out is an event of the app. It reads and writes files, so it is for tests only.
use serde_json::{json, Value};
use std::{io::{BufRead, Write}, path::PathBuf, sync::{atomic::Ordering::Relaxed, Arc}};
use voxio_core::{audio::AudioCfg, files::Job, net::NetCmd, Engine};
/// What was refused reaches the page as it does in the app: the promise fails.
fn told<T: serde::Serialize, E: std::fmt::Display>(r: Result<T, E>) -> Value { match r { Ok(v) => json!(v), Err(e) => json!({ "refused": e.to_string() }) } }
fn main() {
    tracing_subscriber::fmt().with_ansi(false).with_max_level(tracing::Level::WARN).with_writer(std::io::stderr).init();
    let say = |n: &str, v: Value| { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", json!([n, v])); let _ = o.flush(); };
    let e = Engine::new(AudioCfg::default(), Default::default(), Default::default(), Arc::new(say));
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(); let mut identity = String::new();
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue }; let a = &v["a"]; let s = |k: &str| a[k].as_str().unwrap_or_default().to_string();
        let r: Value = match v["c"].as_str().unwrap_or_default() {
            "connect" => { let mut q: voxio_core::net::ConnectReq = serde_json::from_value(a["req"].clone()).unwrap(); q.identity = identity.clone(); identity = e.connect(q); json!(null) }
            "disconnect" => { e.disconnect(); json!(null) }
            "net" => match serde_json::from_value::<NetCmd>(a["cmd"].clone()) { Ok(c) => { e.cmd(c); json!(null) } Err(x) => { say("broken", json!(format!("{x}: {}", a["cmd"]))); json!(null) } },
            "mutes" => { e.set_mutes(a["muted"] == true, a["deaf"] == true); json!(null) }
            "set_audio" => { if let Ok(c) = serde_json::from_value(a["cfg"].clone()) { e.set_cfg(c); } json!(null) }
            "set_face" => told(e.set_face(&s("data"), a["gone"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(Into::into)).collect())),
            "game" => { e.set_game(a["name"].as_str().map(|n| voxio_core::game::Game { name: n.into(), app: a["app"].as_u64().map(|x| x as u32) })); json!(null) }
            "whisper_to" => { e.whisper_to(serde_json::from_value(a["ids"].clone()).unwrap_or_default(), serde_json::from_value(a["rooms"].clone()).unwrap_or_default()); json!(null) }
            // A key held down, which is Windows' business otherwise.
            "key" => { let k = if a["whisper"] == true { &e.sh.whisper } else { &e.sh.ptt }; k.store(a["down"] == true, Relaxed); json!(null) }
            "fx" => told(e.fx(&s("id"), &s("path"), a["volume"].as_f64().unwrap_or(1.0) as f32)),
            "mic_trace" => e.mic_trace(),
            "mic_quiet" => json!(e.mic_quiet(a["strict"] != false)), "sample" => e.sample(a["strict"] != false),
            "fx_stop" => { e.fx_stop(); json!(null) }
            "again" => json!(e.again()),
            "talk_take" => e.talk_take(), "talk_hush" => { e.talk_hush(); json!(null) } "talk_drop" => { e.talk_drop(a["id"].as_u64().unwrap_or(0) as u32); json!(null) }
            "talk_play" | "talk_keep" => { let (id, f, t) = (a["id"].as_u64().unwrap_or(0) as u32, a["from"].as_f64().unwrap_or(0.0) as f32, a["to"].as_f64().unwrap_or(0.0) as f32); if v["c"] == "talk_play" { json!(e.talk_play(id, f, t)) } else { told(e.talk_keep(id, f, t, &std::env::temp_dir().join("voxio-clips"))) } }
            "bot_start" => told(e.bot_start(s("name"), s("identity"), 0.5, a["password"].as_str().map(Into::into))),
            "bot_stop" => { e.bot_stop(); json!(null) }
            "bot" => { match serde_json::from_value(a["cmd"].clone()) { Ok(c) => e.bot(c), Err(x) => say("broken", json!(x.to_string())) } json!(null) }
            "who_is_on" => told(rt.block_on(voxio_core::query::who(&s("address")))),
            // The windows of the system are answered by the test: `local` is the file.
            "file_send" | "file_save" => {
                let (up, local) = (v["c"] == "file_send", PathBuf::from(s("local"))); let path = if up { format!("{}{}", s("dir"), local.file_name().unwrap_or_default().to_string_lossy()) } else { s("path") };
                e.cmd(NetCmd::File(Job { no: e.file_no(), up, channel: a["channel"].as_u64().unwrap_or(0), path, local, pass: s("password") })); json!(null)
            }
            "quit" => break,
            c => { say("broken", json!(format!("unknown {c}"))); json!(null) }
        };
        if !v["no"].is_null() { say("answer", json!([v["no"], r])); }
    }
    e.disconnect(); std::thread::sleep(std::time::Duration::from_millis(600));
}
