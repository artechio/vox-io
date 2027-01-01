#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod mini;
mod overlay;
mod sys;
mod tray;
mod toast;

use voxio_core::{voicecmd::{Job, Voice}, audio::{self, AudioCfg}, music::MusicCmd, net::{ConnectReq, NetCmd}, update, find, game, ids::Ids, report, troubles, apps, Emit, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::Write, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use tauri::{Emitter, Manager, State, Window};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Deserialize, PartialEq)]
struct Key { action: String, vk: i32, #[serde(default)] ctrl: bool, #[serde(default)] alt: bool, #[serde(default)] shift: bool }

struct App { /** The run before. */ last: troubles::Run, eng: Arc<Engine>, lines: Lines, dir: PathBuf, keys: Arc<Mutex<Vec<Key>>>, show_game: Arc<AtomicBool>, ids: Mutex<Ids>, over: Arc<overlay::Overlay>, /** The close button hides the window. */ hide: AtomicBool, mini: mini::Mini, /** The invite link we were opened with, until the page takes it. */ invite: Mutex<String>, /** Settings are saved one after the other, in the order they came. */ turn: tauri::async_runtime::Mutex<()> }

/// Write beside, then swap, so a crash never leaves half a file. On the disk before the swap, or a power cut leaves an empty one.
fn swap(t: &Path, to: &Path, b: &[u8]) -> std::io::Result<()> { fs::File::create(t).and_then(|mut f| { f.write_all(b)?; f.sync_all() }).and_then(|_| fs::rename(t, to)) }
/// With a copy. It is written after the file with the same words, so a password that was forgotten is not kept there.
fn save(p: PathBuf, s: &str) -> Result<(), String> {
    let t = p.with_extension("tmp");
    let put = |to: &Path| swap(&t, to, s.as_bytes());
    put(&p).map_err(|e| e.to_string())?;
    // An old copy must not stay, it may hold what was just taken away.
    let b = p.with_extension("bak");
    if let Err(e) = put(&b) { tracing::warn!("copy of a file: {e}"); let _ = fs::remove_file(b); }
    Ok(())
}
/// Reads what `save` wrote. A file that is there but broken is put aside as `.bad`, never written over, and the copy takes its place.
fn load<T>(p: &Path, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    let open = |p: &Path| fs::read_to_string(p).ok().and_then(|s| read(&s));
    if let Some(v) = open(p) { return Some(v); }
    if !p.exists() { return None; }
    let _ = fs::rename(p, p.with_extension(format!("bad.{}", p.extension().unwrap_or_default().to_string_lossy())));
    let b = p.with_extension("bak"); let v = open(&b)?;
    let _ = fs::copy(b, p);
    Some(v)
}
fn load_prefs(dir: &Path) -> Option<Value> { load(&dir.join("prefs.json"), |s| serde_json::from_str::<Value>(s).ok().filter(Value::is_object)) }

/// The page may have been loaded anew. It knows of no connection then, nor that the microphone is muted, so nothing of that goes on behind it. At the first start this changes nothing.
fn afresh(eng: &Engine) {
    eng.disconnect();
    *eng.sh.sink.lock().unwrap() = None; // before the microphone opens again: the old line may still be saying goodbye
    eng.set_mutes(false, false); eng.whisper_to(vec![], vec![]);
    for x in [&eng.sh.latch, &eng.sh.monitor, &eng.sh.ptt, &eng.sh.whisper] { x.store(false, Relaxed); }
    *eng.sh.job.lock().unwrap() = Job::None;
    let mut c = eng.sh.cfg.lock().unwrap().clone(); if !c.morph.is_empty() { c.morph.clear(); eng.set_cfg(c); }
}
/// Not async on purpose, as `win_mini`: the page also takes the window for the big one.
#[tauri::command]
fn boot(a: State<App>, window: tauri::WebviewWindow) -> Value {
    afresh(&a.eng); a.over.forget(); if let Err(e) = a.mini.set(&window, false, false, None) { tracing::warn!("window: {e}"); }
    let prefs = load_prefs(&a.dir).unwrap_or(json!({}));
    json!({ "prefs": prefs, "version": env!("CARGO_PKG_VERSION"), "songs": a.eng.kept.songs(), "audio": *a.eng.sh.cfg.lock().unwrap() })
}
#[tauri::command]
async fn save_prefs(a: State<'_, App>, prefs: Value) -> Result<(), String> { voxio_core::web::follow(prefs["proxy"] != false); let _turn = a.turn.lock().await; save(a.dir.join("prefs.json"), &serde_json::to_string_pretty(&prefs).unwrap_or_default()) }
/// The proxy of Windows, for the settings.
#[tauri::command(async)]
fn proxy_now() -> String { voxio_core::web::now() }
/// Conversations, one file for each server, locked with the account of Windows. The name of the file does not tell the address.
fn chat_file(a: &App, address: &str) -> PathBuf { a.dir.join("chats").join(voxio_core::face::md5(address.trim().to_lowercase().as_bytes()) + ".dat") }
#[tauri::command(async)]
fn chats_load(a: State<App>, address: String) -> String { fs::read(chat_file(&a, &address)).ok().and_then(|b| sys::unlock(&b)).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default() }
#[tauri::command(async)]
fn chats_save(a: State<App>, address: String, text: String) -> Result<(), String> {
    let p = chat_file(&a, &address); let b = sys::lock(text.as_bytes()).ok_or("not locked")?;
    fs::create_dir_all(a.dir.join("chats")).and_then(|_| swap(&p.with_extension("tmp"), &p, &b)).map_err(|e| e.to_string())
}
/// All of them, for good.
#[tauri::command(async)]
fn chats_forget(a: State<App>) -> Result<(), String> { clear_out(&a.dir.join("chats")).map_err(|e| { tracing::warn!("chats not deleted: {e}"); e.to_string() }) }
/// Deletes what is in a folder. One file that another program holds does not save the others; the first failure is told.
fn clear_out(d: &Path) -> std::io::Result<()> {
    let l = match fs::read_dir(d) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()), l => l? };
    let mut r = Ok(()); for f in l { r = r.and(f.and_then(|f| fs::remove_file(f.path()))); } r
}
#[tauri::command(async)]
fn devices() -> Value { json!({ "input": audio::devices(true), "output": audio::devices(false) }) }
#[tauri::command(async)]
fn mic_quiet(a: State<App>, strict: bool) -> bool { a.eng.mic_quiet(strict) }
/// The last "mic" event, for a page that came too late to hear it.
#[tauri::command]
fn mic_state(a: State<App>) -> Option<Value> { a.eng.mic_state() }
#[tauri::command(async)]
fn mic_check(a: State<App>, first: bool) -> Value { a.eng.mic_check(first) }
#[tauri::command(async)]
fn mic_tune(a: State<App>) -> Option<voxio_core::tune::Choice> { a.eng.mic_tune() }
#[tauri::command(async)]
fn mic_play(a: State<App>, now: bool) -> bool { a.eng.mic_play(now) }
#[tauri::command(async)]
fn mic_fix(a: State<App>, id: String, state: String, peak: f32) -> bool { a.eng.mic_fix(id, state, peak) }
#[tauri::command(async)]
fn mic_undo(a: State<App>) -> bool { a.eng.mic_undo() }
#[tauri::command(async)]
fn mic_trace(a: State<App>) -> Value { a.eng.mic_trace() }
/// Where Windows lets programs use the microphone.
#[tauri::command]
fn mic_allow() { let _ = open::that_detached("ms-settings:privacy-microphone"); }
#[tauri::command]
fn mic_windows() { let _ = open::that_detached("ms-settings:sound"); }
#[tauri::command]
fn set_audio(a: State<App>, cfg: AudioCfg) { a.eng.set_cfg(cfg) }
#[tauri::command]
fn protect(text: String) -> String { sys::protect(&text) }
/// A saved password in plain words, for an invite link the user wants to have it in.
#[tauri::command(async)]
fn reveal(text: String) -> String { sys::unprotect(&text) }
#[tauri::command]
fn take_invite(a: State<App>) -> String { std::mem::take(&mut *a.invite.lock().unwrap()) }
#[tauri::command(async)]
fn connect(a: State<App>, mut req: ConnectReq, id: Option<String>) -> Result<(), String> {
    req.password = sys::unprotect(&req.password);
    req.identity = a.ids.lock().unwrap().get(id.as_deref()).map(|i| i.data.clone()).unwrap_or_default();
    a.eng.connect(req);
    Ok(())
}
/// Locked text that only this Windows account can read, and only if it really opens again.
fn seal(s: &str) -> Option<String> { Some(sys::protect(s)).filter(|l| !l.is_empty() && sys::unprotect(l) == s) }
/// Keys lie locked on the disk. If Windows refuses, they are written as they are, since a lost key is worse; the next start locks them.
fn save_key(p: PathBuf, s: &str) -> Result<(), String> {
    let l = seal(s);
    if l.is_none() && cfg!(windows) { tracing::warn!("Windows does not lock the keys, they stay readable for now"); }
    save(p, l.as_deref().unwrap_or(s))
}
/// Files that Windows did not open wait beside `p` as `.shut`, `.shut2` and so on, each with a number of its own. The oldest first.
fn shut(p: &Path) -> Vec<(u32, PathBuf)> {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy() + ".shut";
    let mut l: Vec<_> = p.parent().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().filter_map(|f| {
        let n = f.file_name().to_string_lossy().strip_prefix(&*stem)?.strip_suffix(".json")?.to_string();
        Some((if n.is_empty() { 1 } else { n.parse().ok()? }, f.path()))
    }).collect();
    l.sort(); l
}
/// What `save_key` wrote, now and earlier, and what waited and opens today.
fn load_key<T>(p: &Path, read: impl Fn(&str) -> Option<T>) -> (Option<T>, Vec<(PathBuf, T)>) {
    let read = |s: &str| Some(sys::unprotect(s)).filter(|s| !s.trim_matches(['\0', ' ', '\n']).is_empty()).and_then(|s| read(&s));
    let open = |p: &Path| fs::read_to_string(p).ok();
    let bad = p.with_extension("bad.json");
    // `load` has room for one `.bad` only: a locked one goes to those that wait, before the next takes its place. What opens and is no key stays.
    let aside = || if open(&bad).is_some_and(|s| sys::locked(&s) && (sys::unprotect(&s).is_empty() || read(&s).is_some())) {
        let n = shut(p).last().map_or(1, |l| l.0 + 1);
        if let Err(e) = fs::rename(&bad, p.with_extension(if n == 1 { "shut.json".into() } else { format!("shut{n}.json") })) { tracing::warn!("locked key not put aside: {e}"); }
    };
    aside();
    let now = load(p, read);
    // The copy with the very same words did open: nothing is missing.
    if now.is_some() && open(&bad).is_some_and(|s| sys::locked(&s) && open(&p.with_extension("bak")) == Some(s)) { let _ = fs::remove_file(&bad); }
    aside();
    (now, shut(p).into_iter().filter_map(|(_, f)| { let v = read(&open(&f)?)?; Some((f, v)) }).collect())
}
fn save_ids(dir: &Path, i: &Ids) -> Result<(), String> { save_key(dir.join("identities.json"), &serde_json::to_string(i).map_err(|e| e.to_string())?) }
fn read_ids(s: &str) -> Option<Ids> { serde_json::from_str::<Ids>(s).ok().filter(|i| !i.list.is_empty()) }
/// Whose key this is; None when it is no key.
fn uid(s: &str) -> Option<String> { if s.is_empty() { return None; } let (i, t) = voxio_core::net::identity(s); (t == s).then(|| i.key().to_pub().get_uid()) }
fn has(i: &Ids, key: &str) -> bool { i.list.iter().any(|o| o.data == key || uid(&o.data).is_some_and(|u| uid(key) == Some(u))) }
/// Up to 0.7 the app had another name, and this folder.
fn first_folder(dir: &Path) -> PathBuf { dir.with_file_name("com.artechio.hamseda") }
fn load_ids(dir: &Path) -> Ids {
    let (now, back) = load_key(&dir.join("identities.json"), read_ids);
    // The numbers and the default are those of the list that was missing first; what was made meanwhile is added.
    back.into_iter().map(|b| b.1).chain(now).reduce(|mut all, new| {
        for mut x in new.list {
            if has(&all, &x.data) { continue; }
            if all.list.iter().any(|o| o.id == x.id) { x.id = (all.list.iter().filter_map(|o| o.id.parse::<u32>().ok()).max().unwrap_or(0) + 1).to_string(); }
            all.list.push(x);
        }
        all
    // The single identity from before 0.10.
    }).unwrap_or_else(|| Ids::load("", &[dir, &first_folder(dir)].iter().find_map(|d| fs::read_to_string(d.join("identity.json")).ok().map(|s| sys::unprotect(&s)).filter(|s| uid(s).is_some())).unwrap_or_default()))
}
/// Files from earlier versions hold keys in plain words. One that is safely in the list goes; every other one is locked where it lies, so no key is lost.
fn lock_old(dir: &Path) {
    // The list as it is on the disk now, not as we remember it.
    let open = |p: &Path| fs::read_to_string(p).ok().filter(|s| sys::locked(s)).and_then(|s| read_ids(&sys::unprotect(&s)));
    let p = dir.join("identities.json"); let Some(i) = open(&p) else { return };
    let gone = |p: &Path| if let Err(e) = fs::remove_file(p) { tracing::warn!("old key not deleted: {e}"); };
    for (_, f) in shut(&p) { if open(&f).is_some_and(|o| o.list.iter().all(|x| has(&i, &x.data))) { gone(&f); } }
    for d in [dir, &first_folder(dir)] { for n in ["identity", "identities", "bot-identity"] {
        let _ = fs::remove_file(d.join(format!("{n}.tmp")));
        for e in ["json", "bak", "bad.json"] {
            let p = d.join(format!("{n}.{e}")); let Ok(b) = fs::read(&p) else { continue };
            let s = String::from_utf8_lossy(&b);
            if n == "identity" && Some(sys::unprotect(&s)).is_some_and(|s| uid(&s).is_some() && has(&i, &s)) { gone(&p); }
            else if !sys::locked(&s) { if let Some(l) = seal(&s) { if let Err(e) = swap(&d.join(format!("{n}.tmp")), &p, l.as_bytes()) { tracing::warn!("old key not locked: {e}"); } } }
        }
    } }
}
fn save_bot(dir: &Path, s: &str) -> Result<(), String> { save_key(dir.join("bot-identity.json"), s) }
fn load_bot(dir: &Path) -> String {
    let p = dir.join("bot-identity.json");
    let (now, back) = load_key(&p, |s| Some(s.to_string()));
    // The bot has one key only: the first one that was missing counts, those made while it was away go once it is safely back.
    let back: Vec<_> = back.into_iter().filter(|b| serde_json::from_str::<Value>(&b.1).is_ok()).collect();
    let Some(s) = back.first().map(|b| b.1.clone()) else { return now.unwrap_or_default() };
    if save_bot(dir, &s).is_ok() && fs::read_to_string(&p).is_ok_and(|t| sys::unprotect(&t) == s) { for (f, _) in back { let _ = fs::remove_file(f); } }
    s
}
/// A server wanted a higher level of an identity and it took minutes: what is on the disk gets it too, or the next start does the work again.
fn keep_raised(dir: &Path, ids: &mut Ids, better: impl Fn(&str) -> String) -> Result<(), String> {
    // Text that cannot be read gives a new identity, another one each time: that is not a raised one.
    let up = |s: &str| (!s.is_empty()).then(|| better(s)).filter(|d| d != s && *d == better(s));
    let mut new = false;
    for x in &mut ids.list { if let Some(d) = up(&x.data) { x.data = d; new = true; } }
    let one = if new { save_ids(dir, ids) } else { Ok(()) };
    one.and(up(&load_bot(dir)).map_or(Ok(()), |d| save_bot(dir, &d)))
}
/// act: "list" | "create" | "rename" | "default" | "remove"
#[tauri::command(async)]
fn identity(a: State<App>, act: String, id: String, name: String) -> Result<Value, String> {
    let mut i = a.ids.lock().unwrap();
    match act.as_str() { "create" => i.create(&name), "rename" => i.rename(&id, &name), "default" => i.set_default(&id), "remove" => i.remove(&id), _ => return Ok(i.view()) }
    save_ids(&a.dir, &i)?;
    Ok(i.view())
}
#[tauri::command(async)]
fn identity_import(a: State<App>, app: tauri::AppHandle, window: Window) -> Result<Value, String> {
    let f = app.dialog().file().set_parent(&window).add_filter("Identity", &["ini", "txt"]).blocking_pick_file().and_then(|f| f.into_path().ok());
    let mut i = a.ids.lock().unwrap();
    if let Some(p) = f {
        let b = fs::read(&p).map_err(|e| e.to_string())?;
        i.import(&String::from_utf8_lossy(&b[..b.len().min(1 << 16)]), &p.file_stem().unwrap_or_default().to_string_lossy())?;
        save_ids(&a.dir, &i)?;
    }
    Ok(i.view())
}
#[tauri::command(async)]
fn identity_export(a: State<App>, app: tauri::AppHandle, window: Window, id: String) -> Result<bool, String> {
    let Some(text) = a.ids.lock().unwrap().export(&id) else { return Ok(false) };
    let Some(p) = app.dialog().file().set_parent(&window).add_filter("Identity", &["ini"]).set_file_name("identity.ini").blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(false) };
    fs::write(p, text).map(|_| true).map_err(|e| e.to_string())
}
/// The log of this run without addresses and names, for a bug report.
#[tauri::command(async)]
fn read_log(a: State<App>, secrets: Vec<String>) -> String {
    let mut s = fs::read_to_string(a.dir.join("log.txt")).unwrap_or_default();
    // It fell, or the connection was gone and somebody opened the app anew: what matters stands in the log before.
    // The names of that day are not known any more, so it is cleaned as strictly as what goes by itself.
    let old = a.last.text(&secrets); let l: Vec<&str> = old.lines().collect();
    if !a.last.fell.trim().is_empty() { s = format!("{s}\n--- the run before, which fell ---\n{old}\n"); }
    else if !old.trim().is_empty() { s = format!("{s}\n--- the end of the run before ---\n{}\n", l[l.len().saturating_sub(60)..].join("\n")); }
    // Which settings the voice went through; no names of devices.
    let c = serde_json::to_value(&*a.eng.sh.cfg.lock().unwrap()).unwrap_or_default(); let c: Vec<String> = ["noise", "echo", "agc", "studio", "mode", "threshold", "mic_gain", "only_me"].iter().map(|k| format!("{k} {}", c[*k])).collect();
    report::clean(&format!("{s}\nsettings: {}\n", c.join(", ")), &secrets)
}
/// What went wrong in the run before and was not told yet: { what, text }, the text as it would be sent. Nothing leaves here.
#[tauri::command(async)]
fn trouble(a: State<App>, secrets: Vec<String>) -> Option<Value> { if troubles::RELAY.is_empty() { return None; } let w = troubles::fresh(&a.dir.join("reports"), &a.last, &secrets); if !w.is_empty() { troubles::hold(&a.dir.join("reports"), &a.last); } (!w.is_empty()).then(|| json!({ "what": w, "text": a.last.text(&secrets) })) }
/// The user agreed, now or before.
#[tauri::command(async)]
fn trouble_send(a: State<App>, secrets: Vec<String>) { let d = a.dir.join("reports"); let w = troubles::fresh(&d, &a.last, &secrets); if !w.is_empty() { troubles::auto(&d, &a.last, &w, &secrets); } troubles::answered(&d); troubles::flush(&d); }
#[tauri::command(async)]
fn trouble_off(a: State<App>) { let d = a.dir.join("reports"); troubles::forget(&d); troubles::answered(&d); }
/// By hand, as the user read and changed it. `false`: it waits until there is a way.
#[tauri::command(async)]
fn report_send(a: State<App>, what: String, text: String, voice: bool) -> bool { let d = a.dir.join("reports"); let x = a.eng.sample_take(); troubles::put(&d, "mine", env!("CARGO_PKG_VERSION"), &[what], &text, if voice { &x } else { &[] }); troubles::flush(&d) }
/// Eight seconds of the microphone for a report, only when the user presses the button.
#[tauri::command(async)]
fn sample(a: State<App>, strict: bool) -> Value { a.eng.sample(strict) }
#[tauri::command(async)]
fn sample_play(a: State<App>) { a.eng.sample_play() }
#[tauri::command]
fn sample_drop(a: State<App>) { a.eng.sample_take(); }
#[tauri::command]
fn page_error(text: String) { tracing::warn!("page: {}", text.chars().take(300).collect::<String>().replace(['\n', '\r'], " ")); }
#[tauri::command]
fn notify(a: State<App>, name: String, volume: f32) { a.eng.notify(&name, volume) }
/// Programs that can be heard right now: [{ pid, name }].
#[tauri::command(async)]
fn audio_apps() -> Vec<Value> {
    apps::list().into_iter().map(|(pid, name, on)| json!({ "pid": pid, "on": on, "name": name })).collect()
}
#[tauri::command]
fn disconnect(a: State<App>) { a.eng.disconnect() }
#[tauri::command]
fn net(a: State<App>, mut cmd: NetCmd) { if let NetCmd::Join { password, .. } | NetCmd::Move { password, .. } | NetCmd::Picture { password, .. } | NetCmd::Look { password, .. } = &mut cmd { *password = sys::unprotect(password); } if let NetCmd::Admin { ask, .. } = &mut cmd { if let Some(p) = ask.secret() { *p = sys::unprotect(p); } } a.eng.cmd(cmd) }
#[tauri::command]
fn mutes(a: State<App>, muted: bool, deaf: bool) { a.eng.set_mutes(muted, deaf) }
#[tauri::command]
fn monitor(a: State<App>, on: bool) { a.eng.sh.monitor.store(on, Relaxed) }
#[tauri::command(async)]
fn fx(a: State<App>, id: String, path: String, volume: f32) -> Result<bool, String> { a.eng.fx(&id, &path, volume) }
#[tauri::command(async)]
fn enter_sound(a: State<App>, path: String, volume: f32, test: bool) -> Result<(), String> { a.eng.enter(&path, volume, test) }
#[tauri::command]
fn fx_stop(a: State<App>) { a.eng.fx_stop() }
#[tauri::command]
fn fx_playing(a: State<App>) -> Vec<(String, f32)> { a.eng.fx_playing() }
#[tauri::command(async)]
fn fx_shape(a: State<App>, path: String) -> Result<String, String> { a.eng.fx_shape(&path) }
/// Sounds from the web: a page of them, one to listen to, one to keep, one that is not wanted any more.
#[tauri::command(async)]
fn sound_find(q: String, page: u32) -> Result<Vec<find::Found>, String> { find::search(&q, page.max(1)).map_err(|e| { tracing::warn!("sound search: {e}"); find::why(&e).into() }) }
#[tauri::command(async)]
fn sound_try(a: State<App>, url: String) -> Result<bool, String> { let no = a.eng.try_no(); let p = find::fetch(&url, &a.dir.join("sounds")).map_err(|e| { tracing::warn!("sound: {e}"); e.to_string() })?; a.eng.try_clip(no, &url, &p) }
#[tauri::command(async)]
fn sound_keep(a: State<App>, url: String) -> Result<String, String> { find::fetch(&url, &a.dir.join("sounds")).map(|p| p.to_string_lossy().into_owned()).map_err(|e| { tracing::warn!("sound: {e}"); e.to_string() }) }
#[tauri::command(async)]
fn sound_drop(a: State<App>, path: String) { find::drop(&path, &a.dir.join("sounds")); }
#[tauri::command(async)]
fn bot_start(a: State<App>, name: String, volume: f32, password: Option<String>) -> Result<(), String> {
    let _turn = a.ids.lock().unwrap(); // a raised one is written only after this one
    let old = load_bot(&a.dir);
    let id = a.eng.bot_start(name, old.clone(), volume, password.map(|p| sys::unprotect(&p)))?;
    if id != old { save_bot(&a.dir, &id)?; }
    Ok(())
}
#[tauri::command]
fn bot_stop(a: State<App>) { a.eng.bot_stop() }
#[tauri::command]
fn bot_forget(a: State<App>) { a.eng.kept.forget() }
#[tauri::command]
fn bot(a: State<App>, mut cmd: MusicCmd) { if let MusicCmd::Come { password, .. } = &mut cmd { *password = sys::unprotect(password); } a.eng.bot(cmd) }
#[tauri::command(async)]
fn pick(app: tauri::AppHandle, window: Window) -> Vec<String> {
    app.dialog().file().set_parent(&window).add_filter("Audio", &["mp3", "wav", "ogg", "flac", "m4a", "aac"]).blocking_pick_files()
        .unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect()
}
/// Where the bot looks for songs others ask for by name.
#[tauri::command(async)]
fn pick_folder(app: tauri::AppHandle, window: Window) -> Option<String> { app.dialog().file().set_parent(&window).blocking_pick_folder().and_then(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned()) }
/// Files of the user into a folder of a channel (`dir` ends with a slash), but not into one of another server that was entered while the window was open. What they are is chosen in the window of Windows, never by the page.
#[tauri::command(async)]
fn file_send(app: tauri::AppHandle, window: Window, a: State<App>, channel: u64, dir: String, password: String) {
    let at = a.eng.visit(); let l = app.dialog().file().set_parent(&window).blocking_pick_files().unwrap_or_default(); if a.eng.visit() != at { return; } let pass = sys::unprotect(&password);
    for p in l.into_iter().filter_map(|f| f.into_path().ok()) { let Some(n) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue }; a.eng.cmd(NetCmd::File(voxio_core::files::Job { no: a.eng.file_no(), up: true, channel, path: format!("{dir}{n}"), local: p, pass: pass.clone() })); }
}
/// One from there to the disk.
#[tauri::command(async)]
fn file_save(app: tauri::AppHandle, window: Window, a: State<App>, channel: u64, path: String, password: String) {
    let at = a.eng.visit(); let Some(local) = app.dialog().file().set_parent(&window).set_file_name(voxio_core::files::tidy(&path)).blocking_save_file().and_then(|f| f.into_path().ok()) else { return }; if a.eng.visit() != at { return; }
    a.eng.cmd(NetCmd::File(voxio_core::files::Job { no: a.eng.file_no(), up: false, channel, path, local, pass: sys::unprotect(&password) }));
}
/// The picture of the server, as a data URL. Asked for only when the user wants to see such pictures.
#[tauri::command(async)]
fn banner(url: String) -> Result<String, String> { voxio_core::web::banner(&url).inspect_err(|e| tracing::warn!("server banner: {e}")) }
/// Ready-made icons for an admin, from the repository of the project.
#[tauri::command]
async fn icon_sets() -> Result<Vec<voxio_core::packs::Set>, String> { from_web(voxio_core::packs::sets).await }
#[tauri::command]
async fn icon_pack(name: String) -> Result<voxio_core::packs::Pack, String> { from_web(move || voxio_core::packs::get(&name)).await }
#[tauri::command]
async fn plans() -> Result<Vec<voxio_core::plans::Plan>, String> { from_web(voxio_core::plans::all).await }
#[tauri::command]
async fn plan_from(code: String) -> Result<voxio_core::plans::Plan, String> { voxio_core::plans::from_code(&code).map_err(|e| e.to_string()) }
#[tauri::command]
async fn plan_code(plan: voxio_core::plans::Plan) -> Result<String, String> { voxio_core::plans::to_code(plan).map_err(|e| e.to_string()) }
/// Several of them wait at once, so not on the threads the other commands need.
async fn from_web<T: Send + 'static, E: std::fmt::Display + Send + 'static>(f: impl FnOnce() -> Result<T, E> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?.map_err(|e| { tracing::warn!("icons: {e}"); e.to_string() })
}
/// A picture of the chat, saved where the user wants it. Only what `shots::read` takes for a picture.
#[tauri::command(async)]
fn save_picture(app: tauri::AppHandle, window: Window, data: String, name: String) -> Result<bool, String> {
    let bytes = voxio_core::shots::read(&data)?; let end = if bytes.starts_with(b"\x89PNG") { "png" } else if bytes.starts_with(b"GIF8") { "gif" } else { "jpg" };
    let stem: String = std::path::Path::new(&name).file_stem().unwrap_or_default().to_string_lossy().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(80).collect();
    let Some(p) = app.dialog().file().set_parent(&window).add_filter("Picture", &[end]).set_file_name(format!("{}.{end}", if stem.is_empty() { "picture" } else { &stem })).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(false) };
    fs::write(p, bytes).map(|_| true).map_err(|e| e.to_string())
}
#[tauri::command]
fn set_keys(a: State<App>, keys: Vec<Key>) { *a.keys.lock().unwrap() = keys; a.eng.sh.ptt.store(false, Relaxed); a.eng.sh.whisper.store(false, Relaxed); }
/// What others said last, once more, for your ears only.
#[tauri::command]
fn again(a: State<App>) -> bool { a.eng.again() }
/// A clip of the talk: the last half minute put aside, a piece of it heard, kept as a file, and given up.
#[tauri::command(async)]
fn talk_take(a: State<App>) -> Value { a.eng.talk_take() }
#[tauri::command(async)]
fn talk_play(a: State<App>, id: u32, from: f32, to: f32) -> bool { a.eng.talk_play(id, from, to) }
#[tauri::command]
fn talk_hush(a: State<App>) { a.eng.talk_hush() }
#[tauri::command(async)]
fn talk_keep(a: State<App>, id: u32, from: f32, to: f32) -> Result<String, String> { a.eng.talk_keep(id, from, to, &a.dir.join("clips")) }
#[tauri::command]
fn talk_drop(a: State<App>, id: u32) { a.eng.talk_drop(id) }
#[tauri::command(async)]
fn talk_gone(a: State<App>, path: String) { voxio_core::reel::drop(&path, &a.dir.join("clips")); }
/// Who hears what is said while the key for whispering is down, as far as we may reach them.
#[tauri::command]
fn whisper_to(a: State<App>, ids: Vec<u16>, rooms: Vec<u64>) { a.eng.whisper_to(ids, rooms) }
/// Who is on a server, without connecting to it.
#[tauri::command]
async fn who_is_on(address: String) -> Result<Vec<Value>, String> { voxio_core::query::who(&address).await.map_err(Into::into) }
/// The user's picture, seen by everybody on the server.
#[tauri::command]
fn set_face(a: State<App>, data: String, gone: Vec<String>) -> Result<String, String> { a.eng.set_face(&data, gone) }
#[tauri::command]
fn show_game(a: State<App>, on: bool) { a.show_game.store(on, Relaxed); if !on { a.eng.set_game(None); } }
/// Where the overlay stands (None: nowhere) and what is in it. The page may ask again for the latter, since it opens later.
#[tauri::command(async)]
fn overlay_set(a: State<App>, app: tauri::AppHandle, place: Option<overlay::Place>, view: Value) { a.over.set(&app, place, view) }
#[tauri::command(async)]
fn overlay_view(a: State<App>) -> Value { a.over.view() }
/// The icon of the window in the colour of the theme: 32 and 64 points wide, RGBA.
#[tauri::command(async)]
fn set_icon(window: Window, small: Vec<u8>, big: Vec<u8>) {
    #[cfg(windows)]
    if let Ok(h) = window.hwnd() { sys::icon(h.0 as isize, &small, 32, false); sys::icon(h.0 as isize, &big, 64, true); }
    #[cfg(not(windows))]
    let _ = (window, small, big);
}
/// `chat` comes back to the page when the notification is clicked.
#[tauri::command(async)]
fn toast(window: Window, title: String, text: String, chat: Value) {
    let w = window.clone();
    if let Err(e) = toast::show(&title, &text, move || { wake(w.app_handle()); let _ = w.emit("toast", chat.clone()); }) { tracing::warn!("notification: {e}"); }
}
#[tauri::command]
fn open_link(url: String) { let low = url.get(..8).unwrap_or(&url).to_ascii_lowercase(); if low.starts_with("https://") || low.starts_with("http://") || game::steam_link(&url) { let _ = open::that_detached(url); } }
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

/// The small player and back. Not async on purpose: windows are moved on the main thread.
#[tauri::command]
fn win_mini(a: State<App>, window: tauri::WebviewWindow, on: bool, pin: bool, at: Option<(i32, i32)>) -> Result<Option<(i32, i32)>, String> { a.mini.set(&window, on, pin, at).map_err(|e| e.to_string()) }
/// `hide`: the close button leaves us next to the clock.
#[tauri::command(async)]
fn tray(a: State<App>, app: tauri::AppHandle, hide: bool, look: tray::Look) { a.hide.store(hide, Relaxed); if let Err(e) = tray::look(&app, look) { tracing::warn!("tray: {e}"); } }
/// Brings the window back from wherever it is, unless we are leaving.
fn wake(app: &tauri::AppHandle) { if LEAVING.load(Relaxed) { return; } if let Some(w) = app.get_webview_window("main") { let _ = w.show(); let _ = w.unminimize(); let _ = w.set_focus(); } }
/// We are on our way out; and somebody has started us again meanwhile.
static LEAVING: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
/// Windows starts us with the link as an argument (`voxio://join?…`). It is only handed to the page, which reads it with care and asks.
fn invited(args: impl IntoIterator<Item = String>) -> Option<String> { args.into_iter().skip(1).find(|a| a.len() <= 4096 && a.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("voxio:"))) }
/// The link of the run that follows this one; also when there is none, since a restart repeats our own arguments.
const NEXT: &str = "VOXIO_INVITE";
/// Whether a connection, voice or music, still has something to say to its server: each of them holds the engine's way to the page until it is done.
struct Lines { way: std::sync::Weak<dyn Fn(&str, Value) + Send + Sync>, /** Those that the engine itself holds. */ own: usize }
impl Lines {
    /// Right after the engine was made, from the `Emit` that only it got. Ours ends here, so it does not count.
    fn new(way: Emit) -> Self { Self { way: Arc::downgrade(&way), own: Arc::strong_count(&way) - 1 } }
    fn open(&self) -> bool { self.way.strong_count() > self.own }
    /// A login that is under way and the goodbye after it: on a slow line that takes some seconds, and who goes earlier leaves a ghost. The window is hidden by then.
    fn wait(&self) { let t = Instant::now(); while self.open() && t.elapsed() < Duration::from_secs(9) { std::thread::sleep(Duration::from_millis(50)); } }
}
/// Says goodbye properly, otherwise a ghost of us stays on the server for a while. Then `end`. The window is gone meanwhile.
fn part(app: &tauri::AppHandle, end: impl FnOnce(&tauri::AppHandle) + Send + 'static) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); }
    let h = app.clone();
    let _ = h.emit("leaving", ()); // on purpose, so no notification about it
    h.state::<App>().eng.disconnect();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); h.state::<App>().lines.wait(); toast::clear(); end(&h) });
}
fn leave(app: &tauri::AppHandle) {
    if LEAVING.swap(true, Relaxed) { return; }
    part(app, |h| if AGAIN.load(Relaxed) { h.request_restart() } else { h.exit(0) });
}

/// The version waiting to be installed, if any. A copy that was built by hand is left alone.
#[tauri::command(async)]
fn support() -> Option<voxio_core::support::Support> { voxio_core::support::get().map_err(|e| tracing::warn!("supporters: {e}")).ok() }
#[tauri::command(async)]
fn update_check() -> Result<Option<String>, String> {
    if cfg!(debug_assertions) { return Ok(None); }
    update::check(env!("CARGO_PKG_VERSION")).map(|u| u.map(|u| u.version)).map_err(|e| { tracing::warn!("update check: {e}"); e.to_string() })
}
/// Downloads and checks the installer, starts it and leaves. It waits for us to close, then opens the new version.
#[tauri::command(async)]
fn update_install(a: State<App>, app: tauri::AppHandle) -> Result<(), String> {
    // Our folders are open to every program of the user. Nothing from there is started with more rights than those have.
    if sys::raised() { tracing::warn!("update: not as administrator"); return Err("admin".into()); }
    let run = || -> Result<(), String> {
        let u = update::check(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?.ok_or("none")?;
        let to = a.dir.join("update.exe");
        update::download(&u, &to).map_err(|e| e.to_string())?;
        std::process::Command::new(&to).args(["/S", "/UPDATE"]).spawn().map_err(|e| e.to_string())?;
        Ok(())
    };
    run().map_err(|e| { tracing::warn!("update: {e}"); e })?;
    LEAVING.store(true, Relaxed); // a start from now on is for the installer, which opens the new version
    part(&app, |h| h.exit(0));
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
    json!({ "me": v.me.is_some(), "cmds": v.cmds.iter().filter(|(_, t)| t.len() >= 3).map(|(k, _)| k).collect::<Vec<_>>(), "clips": v.clips.keys().collect::<Vec<_>>() })
}
/// An empty action forgets the voice itself.
#[tauri::command]
fn voice_forget(a: State<App>, action: String) {
    { let mut v = a.eng.sh.voice.lock().unwrap(); if action.is_empty() { v.me = None; } else { v.cmds.remove(&action); v.clips.remove(&action); } }
    a.eng.sh.voice_ver.fetch_add(1, Relaxed);
}
#[tauri::command]
fn voice_play(a: State<App>, action: String) -> bool { a.eng.play_command(&action) }
#[tauri::command]
fn latch(a: State<App>, on: bool) { a.eng.sh.latch.store(on, Relaxed) }
#[tauri::command]
fn chirp(a: State<App>, up: bool) { a.eng.chirp(up) }

/// The voice profile is personal, so on disk only this Windows account can read it.
fn load_voice(dir: &PathBuf) -> Voice {
    load(&dir.join("voice.dat"), |s| serde_json::from_str(&sys::unprotect(s)).ok()).map(|mut v: Voice| { v.cmds.retain(|_, t| t.len() >= 3); v }).unwrap_or_default()
}

/// These count as long as they are down, whatever else is held: in a game Shift often is.
fn talks(action: &str) -> bool { action == "ptt" || action == "whisper" }
/// The actions of the keys that are down. With Shift+F9 only what is bound to that happens, not what F9 alone does.
/// `won` keeps what was decided when the key went down, or letting go of Shift first would set off F9.
fn pressed(keys: &[Key], won: &mut HashMap<i32, Vec<String>>, down: impl Fn(i32) -> bool) -> Vec<String> {
    let on: Vec<&Key> = keys.iter().filter(|k| down(k.vk) && (!k.ctrl || down(0x11)) && (!k.shift || down(0x10)) && (!k.alt || down(0x12))).collect();
    won.retain(|vk, _| down(*vk));
    let more = |k: &Key| k.ctrl as u8 + k.shift as u8 + k.alt as u8;
    let new: Vec<&&Key> = on.iter().filter(|k| !won.contains_key(&k.vk)).collect();
    for k in &new { if new.iter().all(|o| o.vk != k.vk || more(o) <= more(k)) { won.entry(k.vk).or_default().push(k.action.clone()); } }
    on.iter().map(|k| &k.action).filter(|a| talks(a)).chain(won.values().flatten().filter(|a| !talks(a))).cloned().collect()
}

/// Hotkeys are only watched, never swallowed, so the game still gets the key.
fn watch(eng: Arc<Engine>, keys: Arc<Mutex<Vec<Key>>>, emit: Emit, dir: PathBuf) {
    std::thread::spawn(move || {
        let (mut held, mut had): (Vec<String>, Vec<Key>) = (vec![], vec![]);
        let mut won = HashMap::new();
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
            if ks != had { won.clear(); }
            let now = pressed(&ks, &mut won, sys::down);
            eng.sh.ptt.store(now.iter().any(|a| a == "ptt"), Relaxed);
            eng.sh.whisper.store(now.iter().any(|a| a == "whisper"), Relaxed);
            // A key that was just picked in the settings is still down; that press was not meant for it.
            if ks != had { had = ks; held = now; continue; }
            // The page hears of the talk key, too: with the microphone switched off it says why nothing goes out.
            for a in &now { if !held.contains(a) { emit("hotkey", json!(a)); } }
            held = now;
        }
    });
}

/// Nothing touched for this long: nobody is at the computer. The page has the same number (`AWAY` in back.js).
const GONE: Duration = Duration::from_secs(300);
/// Is the program in front a game? Looks when another one comes to the front, and every five seconds. It counts until it is closed, also while you are in another window.
fn watch_game(eng: Arc<Engine>, show: Arc<AtomicBool>, emit: Emit, over: Arc<overlay::Overlay>, app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut cur: Option<(u32, String, game::Game)> = None;
        let (mut told, mut last, mut gone) = (None, 0, None);
        // Its window, as it was last in front.
        let mut win = 0;
        // Programs we were told of already, and since when the one in front is there.
        let (mut high, mut stays) = (std::collections::HashSet::new(), (0, 0u32));
        for n in 0u32.. {
            std::thread::sleep(Duration::from_millis(500));
            // Back after a while: the page sums up what happened since then.
            let idle = Duration::from_millis(sys::idle() as u64);
            if idle >= GONE { gone.get_or_insert_with(|| SystemTime::now() - idle); }
            let (top, pid) = sys::front();
            if cur.as_ref().is_some_and(|c| c.0 == pid) { win = top; }
            // A gamepad does not count as input, so with a game in front the page says it more quietly.
            if idle < GONE { if let Some(t) = gone.take() { emit("back", json!({ "from": t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64, "playing": cur.as_ref().is_some_and(|c| c.0 == pid) })); } }
            // Ten seconds, so a question of Windows or a look at the task manager does not count.
            stays = if stays.0 == pid { (pid, stays.1 + 1) } else { (pid, 0) };
            if stays.1 == 20 && pid != std::process::id() && !high.contains(&pid) && sys::above(pid) { high.insert(pid); tracing::warn!("the program in front runs as administrator: no keys"); emit("no_keys", json!({ "name": cur.as_ref().filter(|c| c.0 == pid).map(|c| c.2.name.clone()) })); }
            // Between two windows there is none for a moment.
            if pid != 0 { over.front(&app, overlay::Front { game: cur.is_some(), playing: cur.as_ref().is_some_and(|c| c.0 == pid), own: pid == std::process::id(), top, win, pid: cur.as_ref().map_or(0, |c| c.0) }); }
            if n % 10 != 0 && (pid == last || pid == 0) { continue; }
            last = pid;
            if cur.as_ref().map(|c| c.0) != Some(pid) { if let Some((p, g)) = sys::path(pid).and_then(|p| game::find(&p).map(|g| (p, g))) { cur = Some((pid, p, g)); win = top; } }
            if let Some((pid, p, _)) = &cur { if sys::path(*pid).as_ref() != Some(p) { cur = None; } }
            let g = cur.as_ref().map(|c| c.2.clone());
            // Our own page always knows, for invitations; the others only if that is switched on.
            if g != told { emit("game", json!(g)); told = g.clone(); }
            eng.set_game(g.filter(|_| show.load(Relaxed)));
        }
    });
}

/// The overlay only shows. All it asks for is what to show.
fn may(window: &str, cmd: &str) -> bool { window != overlay::NAME || cmd == "overlay_view" }
fn guard(all: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static { move |i| may(i.message.webview_ref().label(), i.message.command()) && all(i) }
/// The pages of the app, by the address Windows and the others give them. No window shows anything else; links open in the browser.
fn ours(u: &tauri::Url) -> bool { matches!((u.scheme(), u.host_str(), u.port()), ("http" | "https", Some("tauri.localhost"), None) | ("tauri", Some("localhost"), None)) || u.as_str() == "about:blank" }

fn main() {
    voxio_core::decode::only_there();
    let b = tauri::Builder::default().plugin(tauri::plugin::Builder::<tauri::Wry>::new("stay").on_navigation(|_, u| ours(u)).build());
    // Started again while we sit next to the clock: come forward instead of opening twice.
    #[cfg(windows)]
    let b = {
        if sys::runs_as_admin("com.artechio.voxio-sim") { return; }
        b.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let link = invited(args);
            if LEAVING.load(Relaxed) { std::env::set_var(NEXT, link.unwrap_or_default()); AGAIN.store(true, Relaxed); return; }
            wake(app);
            if let (Some(l), Some(a)) = (link, app.try_state::<App>()) { *a.invite.lock().unwrap() = l; let _ = app.emit("invite", ()); }
        }))
    };
    b.plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            // From the time of the other name: bring settings and learned voice along, once. Nothing old may lie over what has moved already.
            if let Some(old) = Some(first_folder(&dir)).filter(|o| o.is_dir() && !dir.join("prefs.json").exists() && !dir.join("identities.json").exists()) {
                let _ = std::fs::create_dir_all(&dir);
                for f in std::fs::read_dir(old).into_iter().flatten().flatten().filter(|f| f.path().is_file()) { let _ = std::fs::copy(f.path(), dir.join(f.file_name())); }
            }
            fs::create_dir_all(&dir)?;
            let _ = fs::remove_file(dir.join("update.exe")); // left by the update that just ran
            // Only with settings that can be read: broken ones must not cost the user the sounds.
            let prefs = load_prefs(&dir); voxio_core::web::follow(!prefs.as_ref().is_some_and(|p| p["proxy"] == false));
            if let Some(v) = &prefs { if let Some(l) = v["pads"].as_array() { find::sweep(&dir.join("sounds"), &l.iter().filter_map(|p| p["path"].as_str()).collect::<Vec<_>>()); } }
            // Warnings of this run only; it never holds passwords or chat. That of the run before is kept in memory.
            let end = dir.join("fell.txt"); let last = troubles::Run { log: fs::read_to_string(dir.join("log.txt")).unwrap_or_default(), fell: fs::read_to_string(&end).unwrap_or_default() };
            let last = troubles::held(&dir.join("reports"), last); let _ = fs::remove_file(&end); let _ = troubles::FELL.set(end); sys::catch_falls();
            { let d = dir.join("reports"); std::thread::spawn(move || loop { std::thread::sleep(Duration::from_secs(20)); troubles::flush(&d); std::thread::sleep(Duration::from_secs(3600)); }); }
            if let Ok(f) = fs::File::create(dir.join("log.txt")) {
                let _ = tracing_subscriber::fmt().with_ansi(false).with_max_level(tracing::Level::WARN).with_writer(Mutex::new(report::Short::new(f))).try_init();
                tracing::warn!("Vox I/O {} started", env!("CARGO_PKG_VERSION"));
            }
            toast::setup(&dir);
            std::thread::spawn(toast::clear);
            let mut cfg: AudioCfg = prefs
                .and_then(|v| serde_json::from_value(v["audio"].clone()).ok()).unwrap_or_default();
            cfg.morph.clear(); // nobody wants to find out from others that they still sound like a robot
            let h = app.handle().clone();
            let emit: Emit = Arc::new(move |n, v| { let _ = h.emit(n, v); });
            let way: Emit = { let e = emit.clone(); Arc::new(move |n, v| e(n, v)) };
            let eng = Engine::new(cfg, load_voice(&dir), voxio_core::keep::Keep::new(dir.join("music.json")), way.clone());
            let lines = Lines::new(way);
            let keys = Arc::new(Mutex::new(vec![]));
            watch(eng.clone(), keys.clone(), emit.clone(), dir.clone());
            let show_game = Arc::new(AtomicBool::new(false)); // the page switches it on when the settings are read
            let over = Arc::new(overlay::Overlay::default());
            watch_game(eng.clone(), show_game.clone(), emit, over.clone(), app.handle().clone());
            let ids = load_ids(&dir);
            let _ = voxio_core::icons::DIR.set(dir.join("icons"));
            let app_ = App { last, eng, lines, dir, keys, show_game, ids: Mutex::new(ids), over, hide: AtomicBool::new(false), mini: Default::default(), invite: Mutex::new(std::env::var(NEXT).ok().or_else(|| invited(std::env::args())).unwrap_or_default()), turn: Default::default() };
            std::env::remove_var(NEXT);
            { let i = app_.ids.lock().unwrap(); if let Err(e) = save_ids(&app_.dir, &i) { tracing::warn!("identities not saved: {e}"); } lock_old(&app_.dir); }
            app.manage(app_);
            let h = app.handle().clone();
            let _ = voxio_core::net::ON_RAISED.set(Box::new(move || { let a = h.state::<App>(); let mut i = a.ids.lock().unwrap(); if let Err(e) = keep_raised(&a.dir, &mut i, |s| voxio_core::net::identity(s).1) { tracing::warn!("identities not saved: {e}"); } }));
            if let Err(e) = tray::setup(app.handle()) { tracing::warn!("tray: {e}"); }
            Ok(())
        })
        .on_window_event(|w, e| if w.label() != "main" { } else if let tauri::WindowEvent::Focused(true) = e { std::thread::spawn(toast::clear); } else if let tauri::WindowEvent::Moved(at) = e {
            let (h, w) = (w.app_handle(), w.app_handle().get_webview_window("main"));
            if let (Some(a), Some(w)) = (h.try_state::<App>(), w) { if a.mini.moved(&w, *at) { let _ = h.emit("mini_at", (at.x, at.y)); } }
        } else if let tauri::WindowEvent::CloseRequested { api, .. } = e {
            api.prevent_close();
            let h = w.app_handle();
            if h.state::<App>().hide.load(Relaxed) && tray::there(h) { let _ = w.hide(); } else { leave(h); }
        })
        .invoke_handler(guard(tauri::generate_handler![boot, save_prefs, devices, mic_quiet, mic_state, mic_check, mic_tune, mic_play, mic_fix, mic_undo, mic_windows, mic_trace, mic_allow, set_audio, protect, connect, disconnect, net, mutes, monitor, reveal, take_invite, fx, enter_sound, fx_stop, proxy_now, fx_playing, fx_shape, sound_find, sound_try, sound_keep, sound_drop,
            chats_load, chats_save, chats_forget, bot_start, bot_stop, bot_forget, bot, pick, pick_folder, save_picture, file_send, file_save, banner, icon_sets, icon_pack, plans, plan_from, plan_code, set_keys, again, talk_take, talk_play, talk_hush, talk_keep, talk_drop, talk_gone, whisper_to, who_is_on, open_link, win,
            voice_job, voice_state, voice_forget, voice_play, latch, chirp, open_log, support, update_check, update_install, show_game, set_face, identity, identity_import, identity_export, read_log, trouble, trouble_send, trouble_off, report_send, sample, sample_play, sample_drop, page_error, notify, audio_apps, set_icon, toast, overlay_set, overlay_view, win_mini, tray]))
        .run(tauri::generate_context!())
        .expect("could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_broken_file_comes_back_from_its_copy() {
        let dir = std::env::temp_dir().join(format!("voxio-save-{}", std::process::id())); let _ = fs::remove_dir_all(&dir); fs::create_dir_all(&dir).unwrap();
        let p = dir.join("prefs.json");
        assert!(load_prefs(&dir).is_none());
        save(p.clone(), r#"{"a":1}"#).unwrap(); save(p.clone(), r#"{"a":2}"#).unwrap();
        assert!(!fs::read_to_string(dir.join("prefs.bak")).unwrap().contains('1'), "what was taken away is gone from the copy");
        for broken in ["", "\0\0\0\0", "{\"a\":"] {
            fs::write(&p, broken).unwrap();
            assert_eq!(load_prefs(&dir).unwrap()["a"], 2);
            assert_eq!(fs::read_to_string(dir.join("prefs.bad.json")).unwrap(), broken);
            assert_eq!(load_prefs(&dir).unwrap()["a"], 2, "and the next one who asks");
        }
        fs::write(&p, "x").unwrap(); fs::write(dir.join("prefs.bak"), "y").unwrap();
        assert!(load_prefs(&dir).is_none() && dir.join("prefs.bad.json").exists());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn one_key_does_one_thing() {
        let k = |action: &str, vk, shift| Key { action: action.into(), vk, ctrl: false, alt: false, shift };
        let keys = [k("overlay", 120, false), k("mic", 120, true), k("ptt", 86, false), k("deaf", 86, true)];
        let mut won = HashMap::new(); let mut hold = |d: &[i32]| { let mut v = pressed(&keys, &mut won, |vk| d.contains(&vk)); v.sort(); v };
        assert_eq!(hold(&[120]), ["overlay"]); assert!(hold(&[]).is_empty());
        assert_eq!(hold(&[0x10, 120]), ["mic"]);
        assert_eq!(hold(&[120]), ["mic"], "Shift was let go first");
        assert!(hold(&[]).is_empty()); assert_eq!(hold(&[120]), ["overlay"]); assert_eq!(hold(&[0x10, 120]), ["overlay"]);
        assert_eq!(hold(&[0x10, 86]), ["deaf", "ptt"], "talking works with Shift held");
        assert_eq!(hold(&[86]), ["deaf", "ptt"]);
    }
    #[test]
    fn nobody_waits_for_a_server_that_never_answered() {
        // It does not know us, so there is nobody to say goodbye to (`test/live.py rejoin` has the other case).
        let deaf = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let way: Emit = Arc::new(|_, _| ()); let keep = std::env::temp_dir().join(format!("voxio-lines-{}.json", std::process::id()));
        let eng = Engine::new(Default::default(), Default::default(), voxio_core::keep::Keep::new(keep), way.clone()); let lines = Lines::new(way);
        assert!(!lines.open());
        eng.connect(ConnectReq { address: deaf.local_addr().unwrap().to_string(), nickname: "x".into(), ..Default::default() }); assert!(lines.open());
        std::thread::sleep(Duration::from_millis(300)); eng.disconnect();
        let t = Instant::now(); lines.wait(); assert!(!lines.open() && t.elapsed() < Duration::from_secs(1));
    }
    #[test]
    fn a_page_loaded_anew_finds_nothing_going_on() {
        let deaf = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let keep = std::env::temp_dir().join(format!("voxio-afresh-{}.json", std::process::id()));
        let eng = Engine::new(super::AudioCfg { morph: "robot".into(), ..Default::default() }, Default::default(), voxio_core::keep::Keep::new(keep), Arc::new(|_, _| ()));
        eng.connect(ConnectReq { address: deaf.local_addr().unwrap().to_string(), nickname: "x".into(), ..Default::default() });
        eng.set_mutes(true, true); eng.sh.latch.store(true, Relaxed); eng.sh.monitor.store(true, Relaxed); *eng.sh.job.lock().unwrap() = super::Job::Enrol;
        super::afresh(&eng);
        for x in [&eng.sh.muted, &eng.sh.deaf, &eng.sh.latch, &eng.sh.monitor] { assert!(!x.load(Relaxed)); }
        assert!(matches!(*eng.sh.job.lock().unwrap(), super::Job::None));
        assert!(eng.sh.cfg.lock().unwrap().morph.is_empty());
    }
    #[test]
    fn one_file_that_stays_does_not_save_the_others() {
        let d = std::env::temp_dir().join(format!("voxio-chats-{}", std::process::id())); let _ = fs::remove_dir_all(&d);
        assert!(super::clear_out(&d).is_ok(), "nothing was ever kept");
        fs::create_dir_all(d.join("b.dat")).unwrap(); // a folder, which cannot be removed as a file
        for f in ["a.dat", "c.dat", "d.tmp"] { super::swap(&d.join("x.tmp"), &d.join(f), b"x").unwrap(); }
        assert!(super::clear_out(&d).is_err()); assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        fs::remove_dir(d.join("b.dat")).unwrap(); assert!(super::clear_out(&d).is_ok()); let _ = fs::remove_dir(d);
    }
    #[test]
    fn a_raised_identity_is_kept_on_the_disk() {
        let d = std::env::temp_dir().join(format!("voxio-raised-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap();
        let new = || voxio_core::net::identity("").1; let (old, high, bot, bot_high) = (new(), new(), new(), new());
        let mut i = Ids::load("", &old); i.create("other"); i.create("broken"); i.list[2].data = "?".into(); let other = i.list[1].data.clone();
        let better = |s: &str| if s == old { high.clone() } else if s == bot { bot_high.clone() } else { voxio_core::net::identity(s).1 };
        super::keep_raised(&d, &mut i, better).unwrap(); assert!(!d.join("bot-identity.json").exists(), "no bot is made up");
        let saved = super::load_ids(&d); assert_eq!(saved.list.iter().map(|x| x.data.as_str()).collect::<Vec<_>>(), [high.as_str(), &other, "?"]);
        save(d.join("bot-identity.json"), &bot).unwrap(); super::keep_raised(&d, &mut i, better).unwrap(); assert_eq!(super::load_bot(&d), bot_high);
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn the_windows_stay_with_our_pages() {
        let f = |s: &str| super::ours(&s.parse().unwrap());
        assert!(f("http://tauri.localhost/") && f("https://tauri.localhost/overlay.html") && f("tauri://localhost/index.html#x"));
        for s in ["https://example.com/", "http://tauri.localhost.example.com/", "http://tauri.localhost:8080/", "http://localhost/", "file:///C:/x.html", "data:text/html,x"] { assert!(!f(s), "{s}"); }
        assert!(super::may("overlay", "overlay_view") && super::may("main", "connect"));
        for c in ["connect", "reveal", "update_install", "identity_export"] { assert!(!super::may("overlay", c), "{c}"); }
        let c: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap(); let c = c["app"]["security"]["csp"].as_str().unwrap();
        for r in ["object-src 'none'", "base-uri 'none'", "form-action 'none'"] { assert!(c.contains(r), "{r}"); }
    }
    /// A folder of its own, with room for the first one beside it.
    #[cfg(not(windows))]
    fn home(n: &str) -> (PathBuf, PathBuf) {
        let r = std::env::temp_dir().join(format!("voxio-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&r);
        let (d, old) = (r.join("app"), super::first_folder(&r.join("app"))); for d in [&d, &old] { fs::create_dir_all(d).unwrap(); } (d, old)
    }
    /// One start of the app, as far as keys go.
    #[cfg(not(windows))]
    fn start(d: &Path) -> Ids { let i = super::load_ids(d); super::save_ids(d, &i).unwrap(); super::lock_old(d); i }
    #[cfg(not(windows))]
    fn plain(d: &Path) -> Vec<String> { fs::read_dir(d).unwrap().flatten().filter(|f| !fs::read_to_string(f.path()).unwrap().starts_with("dpapi:")).map(|f| f.file_name().to_string_lossy().into_owned()).collect() }
    #[cfg(not(windows))]
    #[test]
    fn no_key_stays_readable_and_none_is_lost() {
        let (d, old) = home("keys"); let new = || voxio_core::net::identity("").1; let (first, bot, other, broken) = (new(), new(), new(), "[{\"key\":\"half");
        for d in [&d, &old] { fs::write(d.join("identity.json"), &first).unwrap(); }
        fs::write(old.join("bot-identity.json"), &other).unwrap(); fs::write(d.join("identities.bad.json"), broken).unwrap(); fs::write(d.join("identity.ini"), "exported").unwrap();
        save(d.join("bot-identity.json"), &bot).unwrap();
        // Windows does not lock today: nothing goes away.
        sys::BROKEN.set(true); assert_eq!(start(&d).list[0].data, first); assert!(d.join("identity.json").exists() && old.join("identity.json").exists()); assert_eq!(super::load_bot(&d), bot);
        sys::BROKEN.set(false); assert_eq!(start(&d).list[0].data, first);
        assert!(!d.join("identity.json").exists() && !old.join("identity.json").exists());
        assert_eq!((plain(&d), plain(&old)), (vec!["identity.ini".to_string()], vec![])); assert!(d.join("identities.bak").exists() && d.join("bot-identity.bak").exists());
        assert_eq!((super::load_bot(&d), sys::unprotect(&fs::read_to_string(old.join("bot-identity.json")).unwrap()), sys::unprotect(&fs::read_to_string(d.join("identities.bad.json")).unwrap())), (bot, other.clone(), broken.into()));
        super::save_bot(&d, &other).unwrap(); assert_eq!(super::load_bot(&d), other); assert!(plain(&d).len() == 1);
        // An old key that is not in the list is locked, not deleted; the next start leaves it alone.
        fs::write(d.join("identity.json"), &other).unwrap(); start(&d); start(&d); assert_eq!(sys::unprotect(&fs::read_to_string(d.join("identity.json")).unwrap()), other);
        // The move stopped in the middle: the key is still in the first folder.
        for f in fs::read_dir(&d).unwrap().flatten() { let _ = fs::remove_file(f.path()); }
        fs::write(old.join("identity.json"), &other).unwrap(); assert_eq!(start(&d).list[0].data, other); assert!(!old.join("identity.json").exists());
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    #[cfg(not(windows))]
    #[test]
    fn a_locked_file_that_does_not_open_today_comes_back() {
        let (d, _) = home("shut"); let mut i = start(&d); i.create("admin"); i.set_default("2"); super::save_ids(&d, &i).unwrap();
        let bot = voxio_core::net::identity("").1; super::save_bot(&d, &bot).unwrap();
        sys::BROKEN.set(true);
        let new = start(&d); assert_eq!(new.list.len(), 1); assert_eq!(super::load_bot(&d), ""); super::save_bot(&d, &new.list[0].data).unwrap();
        assert_eq!(start(&d).list[0].data, new.list[0].data, "the same one until then");
        sys::BROKEN.set(false);
        let all = start(&d); assert_eq!((all.default.as_str(), all.list.len()), ("2", 3)); assert_eq!(all.list.iter().map(|x| (x.id.as_str(), &x.data)).collect::<Vec<_>>(), [("1", &i.list[0].data), ("2", &i.list[1].data), ("3", &new.list[0].data)]);
        assert_eq!(super::load_bot(&d), bot); assert!(!d.join("identities.shut.json").exists() && !d.join("bot-identity.shut.json").exists());
        assert_eq!(start(&d).list.len(), 3); assert_eq!(super::load_bot(&d), bot); assert!(plain(&d).is_empty());
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    #[cfg(not(windows))]
    #[test]
    fn many_locked_files_wait_beside_each_other() {
        let new = || voxio_core::net::identity("").1; let dead = "dpapi:00"; let keys = |i: &Ids| i.list.iter().map(|x| x.data.clone()).collect::<Vec<_>>();
        // One that never opens again is already there, and an earlier one was left as `.bad`.
        let (d, _) = home("shut-a"); let mut i = start(&d); i.create("admin"); i.set_default("2"); super::save_ids(&d, &i).unwrap(); let bot = new(); super::save_bot(&d, &bot).unwrap();
        let mut left = Ids::default(); left.create("left"); fs::write(d.join("identities.bad.json"), sys::protect(&serde_json::to_string(&left).unwrap())).unwrap();
        for n in ["identities", "bot-identity"] { fs::write(d.join(format!("{n}.shut.json")), dead).unwrap(); }
        sys::BROKEN.set(true); let one = start(&d); assert_eq!(super::load_bot(&d), ""); super::save_bot(&d, &new()).unwrap();
        sys::BROKEN.set(false); let all = keys(&start(&d));
        assert_eq!(all.len(), 4); for k in keys(&i).iter().chain(&keys(&one)).chain(&keys(&left)) { assert!(all.contains(k)); }
        assert_eq!((super::load_bot(&d), super::load_bot(&d)), (bot.clone(), bot));
        for n in ["identities", "bot-identity"] { assert_eq!(super::shut(&d.join(format!("{n}.json"))), [(1, d.join(format!("{n}.shut.json")))]); assert_eq!(fs::read_to_string(d.join(format!("{n}.shut.json"))).unwrap(), dead); }
        let _ = fs::remove_dir_all(d.parent().unwrap());
        // Windows comes back while the app runs, and refuses again at the next starts.
        let (d, _) = home("shut-b"); let mut i = start(&d); i.create("admin"); super::save_ids(&d, &i).unwrap(); let mut want = keys(&i);
        for _ in 0..3 {
            sys::BROKEN.set(true); let mut i = start(&d);
            sys::BROKEN.set(false); i.create("more"); super::save_ids(&d, &i).unwrap(); want.extend(keys(&i));
        }
        let i = start(&d); assert_eq!(keys(&i), want); assert!(i.list.iter().enumerate().all(|(n, x)| x.id == (n + 1).to_string()));
        assert!(super::shut(&d.join("identities.json")).is_empty()); assert_eq!(keys(&start(&d)), want);
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    #[cfg(not(windows))]
    #[test]
    fn a_copy_that_opens_brings_nothing_back_that_was_removed() {
        let (d, _) = home("same"); let mut i = start(&d); i.create("gone"); super::save_ids(&d, &i).unwrap();
        // The file did not open for a moment, its copy did.
        let first = std::cell::Cell::new(true); let p = d.join("identities.json");
        assert!(super::load_key(&p, |s| if first.replace(false) { None } else { super::read_ids(s) }).0.is_some()); assert!(super::shut(&p).is_empty() && !d.join("identities.bad.json").exists());
        i.remove("2"); super::save_ids(&d, &i).unwrap(); assert_eq!(start(&d).list.len(), 1);
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    #[test]
    fn only_our_links_come_in() {
        let f = |l: &[&str]| super::invited(l.iter().map(|s| s.to_string()));
        assert_eq!(f(&["VoxIO.exe", "voxio://join?a=x"]).as_deref(), Some("voxio://join?a=x"));
        assert_eq!(f(&["VoxIO.exe", "--flag", "VOXIO:join?a=x"]).as_deref(), Some("VOXIO:join?a=x"));
        assert!(f(&["voxio:exe"]).is_none() && f(&["x", "https://a"]).is_none() && f(&["x", "سلام"]).is_none() && f(&["x", &("voxio:".to_string() + &"a".repeat(5000))]).is_none());
    }
}
