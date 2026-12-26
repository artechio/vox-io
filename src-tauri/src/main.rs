#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod sys;

use voxio_core::{voicecmd::{Job, Voice}, audio::{self, AudioCfg}, music::MusicCmd, net::{ConnectReq, NetCmd}, update, game, Emit, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::Duration};
use tauri::{Emitter, Manager, State, Window};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Deserialize)]
struct Key { action: String, vk: i32, #[serde(default)] ctrl: bool, #[serde(default)] alt: bool, #[serde(default)] shift: bool }

struct App { eng: Arc<Engine>, dir: PathBuf, keys: Arc<Mutex<Vec<Key>>>, show_game: Arc<AtomicBool> }

/// Write beside, then swap, so a crash never leaves half a file.
fn save(p: PathBuf, s: &str) -> Result<(), String> {
    let t = p.with_extension("tmp");
    fs::write(&t, s).and_then(|_| fs::rename(&t, &p)).map_err(|e| e.to_string())
}

#[tauri::command]
fn boot(a: State<App>) -> Value {
    let prefs = fs::read_to_string(a.dir.join("prefs.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or(json!({}));
    json!({ "prefs": prefs, "audio": *a.eng.sh.cfg.lock().unwrap() })
}
#[tauri::command]
fn save_prefs(a: State<App>, prefs: Value) -> Result<(), String> { save(a.dir.join("prefs.json"), &serde_json::to_string_pretty(&prefs).unwrap_or_default()) }
#[tauri::command(async)]
fn devices() -> Value { json!({ "input": audio::devices(true), "output": audio::devices(false) }) }
#[tauri::command]
fn set_audio(a: State<App>, cfg: AudioCfg) { a.eng.set_cfg(cfg) }
#[tauri::command]
fn protect(text: String) -> String { sys::protect(&text) }
#[tauri::command(async)]
fn connect(a: State<App>, mut req: ConnectReq) -> Result<(), String> {
    req.password = sys::unprotect(&req.password);
    let p = a.dir.join("identity.json");
    let old = fs::read_to_string(&p).unwrap_or_default();
    req.identity = old.clone();
    let id = a.eng.connect(req);
    if id != old { save(p, &id)?; }
    Ok(())
}
#[tauri::command]
fn disconnect(a: State<App>) { a.eng.disconnect() }
#[tauri::command]
fn net(a: State<App>, cmd: NetCmd) { a.eng.cmd(cmd) }
#[tauri::command]
fn mutes(a: State<App>, muted: bool, deaf: bool) { a.eng.set_mutes(muted, deaf) }
#[tauri::command]
fn monitor(a: State<App>, on: bool) { a.eng.sh.monitor.store(on, Relaxed) }
#[tauri::command(async)]
fn fx(a: State<App>, id: String, path: String, volume: f32) -> Result<bool, String> { a.eng.fx(&id, &path, volume) }
#[tauri::command]
fn fx_stop(a: State<App>) { a.eng.fx_stop() }
#[tauri::command]
fn fx_playing(a: State<App>) -> Vec<String> { a.eng.fx_playing() }
#[tauri::command(async)]
fn bot_start(a: State<App>, name: String, volume: f32) -> Result<(), String> {
    let p = a.dir.join("bot-identity.json");
    let old = fs::read_to_string(&p).unwrap_or_default();
    let id = a.eng.bot_start(name, old.clone(), volume)?;
    if id != old { save(p, &id)?; }
    Ok(())
}
#[tauri::command]
fn bot_stop(a: State<App>) { a.eng.bot_stop() }
#[tauri::command]
fn bot(a: State<App>, cmd: MusicCmd) { a.eng.bot(cmd) }
#[tauri::command(async)]
fn pick(app: tauri::AppHandle, window: Window) -> Vec<String> {
    app.dialog().file().set_parent(&window).add_filter("Audio", &["mp3", "wav", "ogg", "flac", "m4a", "aac"]).blocking_pick_files()
        .unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect()
}
#[tauri::command]
fn set_keys(a: State<App>, keys: Vec<Key>) { *a.keys.lock().unwrap() = keys; a.eng.sh.ptt.store(false, Relaxed); }
#[tauri::command]
fn show_game(a: State<App>, on: bool) { a.show_game.store(on, Relaxed); if !on { a.eng.set_game(""); } }
#[tauri::command]
fn open_link(url: String) { if url.starts_with("https://") || url.starts_with("http://") { let _ = open::that_detached(url); } }
#[tauri::command]
fn open_log(a: State<App>) { let _ = open::that_detached(a.dir.join("log.txt")); }
#[tauri::command]
fn win(window: Window, act: String) {
    let _ = match act.as_str() {
        "min" => window.minimize(),
        "max" => if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() },
        _ => window.close(),
    };
}

/// The version waiting to be installed, if any. A copy that was built by hand is left alone.
#[tauri::command(async)]
fn update_check() -> Option<String> {
    if cfg!(debug_assertions) { return None; }
    update::check(env!("CARGO_PKG_VERSION")).map_err(|e| tracing::warn!("update check: {e}")).ok().flatten().map(|u| u.version)
}
/// Downloads and checks the installer, starts it and leaves. It waits for us to close, then opens the new version.
#[tauri::command(async)]
fn update_install(a: State<App>, app: tauri::AppHandle) -> Result<(), String> {
    let run = || -> Result<(), String> {
        let u = update::check(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?.ok_or("none")?;
        let to = a.dir.join("update.exe");
        update::download(&u, &to).map_err(|e| e.to_string())?;
        std::process::Command::new(&to).args(["/S", "/UPDATE"]).spawn().map_err(|e| e.to_string())?;
        Ok(())
    };
    run().map_err(|e| { tracing::warn!("update: {e}"); e })?;
    a.eng.disconnect();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); app.exit(0); });
    Ok(())
}

/// kind: "enrol" | "record" | "stop"
#[tauri::command]
fn voice_job(a: State<App>, kind: String, action: String) {
    // The number makes "record the same one again" a new job, so it starts from zero.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    *a.eng.sh.job.lock().unwrap() = match kind.as_str() { "enrol" => Job::Enrol, "record" => Job::Record(action, N.fetch_add(1, Relaxed)), _ => Job::None };
}
#[tauri::command]
fn voice_state(a: State<App>) -> Value {
    let v = a.eng.sh.voice.lock().unwrap();
    json!({ "me": v.me.is_some(), "cmds": v.cmds.iter().filter(|(_, t)| t.len() >= 3).map(|(k, _)| k).collect::<Vec<_>>() })
}
/// An empty action forgets the voice itself.
#[tauri::command]
fn voice_forget(a: State<App>, action: String) {
    { let mut v = a.eng.sh.voice.lock().unwrap(); if action.is_empty() { v.me = None; } else { v.cmds.remove(&action); } }
    a.eng.sh.voice_ver.fetch_add(1, Relaxed);
}
#[tauri::command]
fn latch(a: State<App>, on: bool) { a.eng.sh.latch.store(on, Relaxed) }
#[tauri::command]
fn chirp(a: State<App>, up: bool) { a.eng.chirp(up) }

/// The voice profile is personal, so on disk only this Windows account can read it.
fn load_voice(dir: &PathBuf) -> Voice {
    fs::read_to_string(dir.join("voice.dat")).ok().and_then(|s| serde_json::from_str(&sys::unprotect(&s)).ok()).map(|mut v: Voice| { v.cmds.retain(|_, t| t.len() >= 3); v }).unwrap_or_default()
}

/// Hotkeys are only watched, never swallowed, so the game still gets the key.
fn watch(eng: Arc<Engine>, keys: Arc<Mutex<Vec<Key>>>, emit: Emit, dir: PathBuf) {
    std::thread::spawn(move || {
        let mut held: Vec<String> = vec![];
        let mut ver = eng.sh.voice_ver.load(Relaxed);
        loop {
            let v = eng.sh.voice_ver.load(Relaxed);
            if v != ver {
                ver = v;
                let s = serde_json::to_string(&*eng.sh.voice.lock().unwrap()).unwrap_or_default();
                let s = sys::protect(&s);
                if !s.is_empty() { let _ = save(dir.join("voice.dat"), &s); }
            }
            std::thread::sleep(Duration::from_millis(10));
            let ks = keys.lock().unwrap().clone();
            let mut now = vec![];
            for k in &ks {
                let on = sys::down(k.vk) && (!k.ctrl || sys::down(0x11)) && (!k.shift || sys::down(0x10)) && (!k.alt || sys::down(0x12));
                if on { now.push(k.action.clone()); }
            }
            eng.sh.ptt.store(now.iter().any(|a| a == "ptt"), Relaxed);
            for a in &now { if a != "ptt" && !held.contains(a) { emit("hotkey", json!(a)); } }
            held = now;
        }
    });
}

/// Every five seconds: is the program in front a game? It counts until it is closed, also while you are in another window.
fn watch_game(eng: Arc<Engine>, show: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut cur: Option<(u32, String)> = None;
        loop {
            std::thread::sleep(Duration::from_secs(5));
            if !show.load(Relaxed) { cur = None; eng.set_game(""); continue; }
            let pid = sys::front();
            if cur.as_ref().map(|c| c.0) != Some(pid) { if let Some(n) = sys::path(pid).and_then(|p| game::name(&p)) { cur = Some((pid, n)); } }
            if let Some((p, n)) = &cur { if sys::path(*p).and_then(|p| game::name(&p)).as_ref() != Some(n) { cur = None; } }
            eng.set_game(cur.as_ref().map_or("", |c| &c.1));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            // Up to 0.7 the app had another name: bring its settings and learned voice along, once.
            if let Some(old) = dir.parent().map(|p| p.join("com.artechio.hamseda")).filter(|o| o.is_dir() && !dir.join("prefs.json").exists()) {
                let _ = std::fs::create_dir_all(&dir);
                for f in std::fs::read_dir(old).into_iter().flatten().flatten().filter(|f| f.path().is_file()) { let _ = std::fs::copy(f.path(), dir.join(f.file_name())); }
            }
            fs::create_dir_all(&dir)?;
            let _ = fs::remove_file(dir.join("update.exe")); // left by the update that just ran
            // Warnings of this run only; it never holds passwords or chat.
            if let Ok(f) = fs::File::create(dir.join("log.txt")) {
                let _ = tracing_subscriber::fmt().with_ansi(false).with_max_level(tracing::Level::WARN).with_writer(Mutex::new(f)).try_init();
                tracing::warn!("Vox I/O {} started", env!("CARGO_PKG_VERSION"));
            }
            let cfg = fs::read_to_string(dir.join("prefs.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| serde_json::from_value(v["audio"].clone()).ok()).unwrap_or_default();
            let h = app.handle().clone();
            let emit: Emit = Arc::new(move |n, v| { let _ = h.emit(n, v); });
            let eng = Engine::new(cfg, load_voice(&dir), emit.clone());
            let keys = Arc::new(Mutex::new(vec![]));
            watch(eng.clone(), keys.clone(), emit, dir.clone());
            let show_game = Arc::new(AtomicBool::new(false)); // the page switches it on when the settings are read
            watch_game(eng.clone(), show_game.clone());
            app.manage(App { eng, dir, keys, show_game });
            Ok(())
        })
        .on_window_event(|w, e| if let tauri::WindowEvent::CloseRequested { api, .. } = e {
            // Say goodbye properly, otherwise a ghost of us stays on the server for a while.
            api.prevent_close();
            let _ = w.hide();
            let h = w.app_handle().clone();
            h.state::<App>().eng.disconnect();
            std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); h.exit(0); });
        })
        .invoke_handler(tauri::generate_handler![boot, save_prefs, devices, set_audio, protect, connect, disconnect, net, mutes, monitor, fx, fx_stop, fx_playing,
            bot_start, bot_stop, bot, pick, set_keys, open_link, win,
            voice_job, voice_state, voice_forget, latch, chirp, open_log, update_check, update_install, show_game])
        .run(tauri::generate_context!())
        .expect("could not start");
}
