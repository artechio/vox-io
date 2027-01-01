pub mod again;
pub mod reel;
pub mod back;
pub mod blame;
pub mod board;
pub mod apps;
pub mod audio;
pub mod decode;
pub mod desk;
pub mod dsp;
pub mod echo;
pub mod even;
pub mod files;
pub mod find;
pub mod face;
pub mod game;
pub mod icons;
pub mod ids;
pub mod morph;
pub mod keep;
pub mod music;
pub mod net;
pub mod packs;
pub mod plans;
pub mod query;
pub mod report; pub mod troubles;
pub mod seats;
pub mod louder;
pub mod shots;
pub mod sounds;
pub mod support;
pub mod update;
pub mod clear;
pub mod studio;
pub mod machine;
pub mod mic;
pub mod tune;
pub mod web;
pub mod why;
pub mod voicecmd;
pub mod voiceid;

use audio::{AudioCfg, Fx, Shared};
use net::{ConnectReq, NetCmd};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::{atomic::Ordering::Relaxed, Arc, Mutex}};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub struct Engine {
    pub sh: Arc<Shared>,
    emit: Emit,
    net: Mutex<Option<UnboundedSender<NetCmd>>>,
    bot: Arc<Mutex<Option<UnboundedSender<music::MusicCmd>>>>,
    /// What the bot plays, for the next time.
    pub kept: Arc<keep::Keep>,
    last: Mutex<ConnectReq>,
    /// The address of the newest line, and word of its end.
    line: Mutex<Option<(String, tokio::sync::oneshot::Receiver<()>)>>,
    here: Arc<Mutex<Option<(u64, String)>>>,
    clips: Mutex<Clips>,
    /// Pads that were pressed and are still being read.
    loading: Mutex<HashSet<String>>,
    /// The last "mic" event.
    mic: Arc<Mutex<Option<Value>>>,
    tries: std::sync::atomic::AtomicU32,
    /// The microphone as it was in Windows before it was put right.
    before: Mutex<Vec<mic::Before>>,
    /// How the voice sounded before the settings were found, and with which ones.
    first: Mutex<(tune::Take, AudioCfg)>, sample: Mutex<Vec<f32>>,
    /// Talks that wait to be cut, the newest last.
    talks: Mutex<Vec<(u32, Vec<i16>)>>,
}

fn on_thread<F: std::future::Future<Output = ()>>(name: &str, f: impl FnOnce() -> F + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() { rt.block_on(f()); }
    });
}

fn hear(sh: &Shared, c: &AudioCfg) { let mut x = sh.mix.lock().unwrap(); x.seats.on = c.place; let m = &mut x.clean; m.on = c.clean_in; m.even = c.even_in; if !m.even { m.level.clear(); } m.undo = c.undo_in; m.no_music = !c.hear_music; m.no_fx = !c.hear_fx; m.duck = c.duck; }
/// Whoever is not on a server any more: no pad goes on for the next one, and nothing others said is heard again.
fn hush(sh: &Shared) { sh.mix.lock().unwrap().fx.retain(|f| f.id.starts_with('~') && f.id != audio::AGAIN); }
/// A pad from its file, as loud as all the others.
fn read(path: &str) -> Result<Vec<f32>, String> {
    Ok(match path.strip_prefix("builtin:") {
        Some(n) => { let mut x = sounds::builtin(n).ok_or("missing")?; even::calm(&mut x); x }
        None if find::ours(path) => find::clip(path.as_ref()).map_err(|e| e.to_string())?,
        None => { let mut x = decode::load_clip(path, 60).map_err(|e| e.to_string())?; even::even(&mut x); x }
    })
}
/// Clips ready to be played, the one used last at the end. A minute of sound takes 23 MB, so the oldest go; what is playing holds its own.
#[derive(Default)]
struct Clips(Vec<(String, Arc<Vec<f32>>)>);
impl Clips {
    /// In samples: 48 MB.
    const MAX: usize = 12 << 20;
    fn get(&mut self, path: &str) -> Option<Arc<Vec<f32>>> { let i = self.0.iter().position(|c| c.0 == path)?; let c = self.0.remove(i); let d = c.1.clone(); self.0.push(c); Some(d) }
    fn put(&mut self, path: &str, d: Arc<Vec<f32>>) {
        self.0.retain(|c| c.0 != path); if d.len() > Self::MAX { return; }
        self.0.push((path.into(), d)); let mut n: usize = self.0.iter().map(|c| c.1.len()).sum(); while n > Self::MAX { n -= self.0.remove(0).1.len(); }
    }
}
/// Two seconds of 48 kHz stereo, faded out if there was more.
fn first(x: &[f32]) -> Vec<f32> {
    const MAX: usize = 48000 * 2 * 2; const FADE: usize = 48000 * 2 / 4;
    let mut y = x[..x.len().min(MAX)].to_vec(); if x.len() > MAX { for (i, v) in y[MAX - FADE..].iter_mut().enumerate() { *v *= 1.0 - (i / 2 * 2) as f32 / FADE as f32; } } y
}
impl Engine {
    pub fn new(cfg: AudioCfg, voice: voicecmd::Voice, kept: keep::Keep, emit: Emit) -> Arc<Self> {
        decode::only_there(); let sh = Shared::new(cfg);
        let _ = sh.emit.set(emit.clone());
        *sh.voice.lock().unwrap() = voice;
        { let c = sh.cfg.lock().unwrap().clone(); hear(&sh, &c); }
        let (tx, rx) = std::sync::mpsc::sync_channel(64);
        { let s = sh.clone(); std::thread::spawn(move || audio::mic_worker(s, rx)); }
        { let s = sh.clone(); std::thread::spawn(move || audio::device_thread(s, tx)); }
        let mic = Arc::new(Mutex::new(None));
        { // microphone meter
            let (s, e, m) = (sh.clone(), emit.clone(), mic.clone());
            std::thread::spawn(move || {
                let mut last = (0i32, false, false, false, 3, false, false);
                // Samples at the very top, over five seconds: the level in Windows is too high, and nothing can repair that later.
                let (mut clip, mut hot, mut n) = (0, 0u32, 0u32);
                loop {
                    std::thread::sleep(Duration::from_millis(66));
                    let now = (f32::from_bits(s.mic_db.load(Relaxed)) as i32, s.tx.load(Relaxed), s.in_ok.load(Relaxed), s.out_ok.load(Relaxed), s.who.load(Relaxed), hot > 0, s.whisper.load(Relaxed));
                    n += 1; hot = hot.saturating_sub(1);
                    if n % 75 == 0 { let c = s.clip.load(Relaxed); if c.wrapping_sub(clip) > 240 { hot = 300; } clip = c; }
                    if now != last { last = now; let v = json!({ "db": now.0, "tx": now.1, "inOk": now.2, "outOk": now.3, "who": now.4, "hot": now.5, "whisper": now.6, "latch": s.latch.load(Relaxed) }); *m.lock().unwrap() = Some(v.clone()); e("mic", v); }
                }
            });
        }
        Arc::new(Self { sh, emit, net: Mutex::new(None), bot: Default::default(), kept: Arc::new(kept), last: Default::default(), line: Default::default(), here: Default::default(), clips: Default::default(), talks: Default::default(), loading: Default::default(), mic, tries: Default::default(), before: Default::default(), first: Default::default(), sample: Default::default() })
    }

    /// The last "mic" event, for a page that came too late to hear it, and in `device` the last one of that name.
    pub fn mic_state(&self) -> Option<Value> { let mut v = self.mic.lock().unwrap().clone()?; v["device"] = self.sh.device(); Some(v) }

    pub fn set_cfg(&self, c: AudioCfg) {
        hear(&self.sh, &c); let raw = c.noise == "off";
        let was = { let mut o = self.sh.cfg.lock().unwrap(); std::mem::replace(&mut *o, c).noise == "off" }; self.sh.cfg_ver.fetch_add(1, Relaxed);
        if raw != was { self.cmd(NetCmd::Game); } // the others then remove it, or stop doing so
    }

    /// Returns the identity to save.
    pub fn connect(&self, mut req: ConnectReq) -> String {
        // First the number, then goodbye: the old connection falls silent at once.
        let gen = self.sh.gen.fetch_add(1, Relaxed) + 1;
        self.disconnect();
        *self.sh.sink.lock().unwrap() = None;
        let (id, saved) = net::identity(&req.identity);
        req.identity = saved.clone();
        let (done, gone) = tokio::sync::oneshot::channel(); let old = self.line.lock().unwrap().replace((req.address.clone(), gone)).filter(|o| o.0 == req.address).map(|o| o.1);
        *self.last.lock().unwrap() = req.clone();
        *self.here.lock().unwrap() = None;
        { let mut m = self.sh.mix.lock().unwrap(); m.leave(); m.past = Default::default(); } self.whisper_to(vec![], vec![]); self.sh.near(Some(Default::default()));
        let (tx, rx) = unbounded_channel();
        *self.net.lock().unwrap() = Some(tx);
        let (sh, e, here) = (self.sh.clone(), self.emit.clone(), self.here.clone());
        let bot = self.bot.clone();
        on_thread("voice", move || async move {
            net::run(req, id, sh.clone(), e, rx, here, gen, old).await; drop(done);
            // Thrown out or given up: the bot has a line of its own and would go on alone, with nobody left to stop it.
            let mut b = bot.lock().unwrap(); if sh.gen.load(Relaxed) != gen { return; } hush(&sh); if let Some(b) = b.take() { let _ = b.send(music::MusicCmd::Quit); }
        });
        saved
    }
    pub fn disconnect(&self) {
        self.bot_stop(); self.loading.lock().unwrap().clear(); hush(&self.sh);
        if let Some(n) = self.net.lock().unwrap().take() { let _ = n.send(NetCmd::Quit); }
        *self.here.lock().unwrap() = None;
    }
    pub fn cmd(&self, c: NetCmd) {
        let left = match &*self.net.lock().unwrap() { Some(n) => n.send(c).err().map(|e| e.0), None => Some(c) };
        // Something the user wrote must not vanish without a word.
        match left {
            Some(NetCmd::Say { no: Some(no), .. }) => (self.emit)("said", json!({ "no": no, "code": "offline", "detail": "" })),
            Some(NetCmd::File(j)) => files::tell(&j, "lost", 0, 0, &self.emit),
            _ => {}
        }
    }

    /// Another number means another server, or the same one entered again.
    pub fn visit(&self) -> u64 { self.sh.gen.load(Relaxed) as u64 }
    pub fn set_mutes(&self, muted: bool, deaf: bool) {
        self.sh.muted.store(muted, Relaxed);
        self.sh.deaf.store(deaf, Relaxed);
        self.cmd(NetCmd::Mutes);
    }

    /// The picture others see beside your name: a data URL, or empty. `gone` are the sums of those taken away. Gives back the sum of this one.
    pub fn set_face(&self, url: &str, gone: Vec<String>) -> Result<String, String> {
        let f = face::Mine { face: face::read(url)?, gone }; let sum = if f.face.is_empty() { String::new() } else { face::md5(&f.face) };
        *self.sh.face.lock().unwrap() = f;
        self.cmd(NetCmd::Face); Ok(sum) // the same one again too: it may not have arrived
    }
    /// The game others see beside your name.
    pub fn set_game(&self, g: Option<game::Game>) {
        { let mut o = self.sh.game.lock().unwrap(); if *o == g { return; } *o = g; }
        self.cmd(NetCmd::Game);
    }

    /// A short sound only you hear, so a spoken command is confirmed without looking.
    pub fn chirp(&self, up: bool) {
        let d: Vec<f32> = (0..7200).flat_map(|i| { let t = i as f32 / 48000.0; let f = if (t < 0.07) == up { 660.0 } else { 990.0 }; let u = t % 0.07; let v = (t * f * std::f32::consts::TAU).sin() * 0.22 * (u / 0.004).min(1.0) * (1.0 - u / 0.08); [v, v] }).collect();
        let n = d.len();
        self.sh.mix.lock().unwrap().fx.push(Fx { id: "~".into(), data: Arc::new(d), local: 0, mic: n, vol: 0.6 });
    }
    /// What was recorded for a command, for your ears only.
    pub fn play_command(&self, action: &str) -> bool {
        let x = { let v = self.sh.voice.lock().unwrap(); v.clips.get(action).map(|s| voicecmd::unpack(s)).unwrap_or_default() };
        let mut y = vec![]; dsp::Resampler::new(16000, 48000, 1).push(&x, &mut y);
        let top = y.iter().fold(0f32, |a, v| a.max(v.abs())); if top < 1e-4 { return false; }
        self.replay(&y, 0.5 / top); true
    }
    /// 48 kHz mono, for your ears only.
    fn replay(&self, y: &[f32], g: f32) {
        let d: Vec<f32> = y.iter().flat_map(|v| [v * g; 2]).collect(); let n = d.len();
        self.sh.replay.store(y.len() as u32 / 480 + 100, Relaxed); // it must not hear itself and act on it
        let mut m = self.sh.mix.lock().unwrap(); m.fx.retain(|f| f.id != "~v"); m.fx.push(Fx { id: "~v".into(), data: Arc::new(d), local: 0, mic: n, vol: 1.0 });
    }
    /// What others said last, once more; again while it plays stops it. False when there is nothing.
    pub fn again(&self) -> bool {
        let g = louder::lift(self.sh.cfg.lock().unwrap().out_gain); let mut m = self.sh.mix.lock().unwrap(); let n = m.fx.len(); m.fx.retain(|f| f.id != audio::AGAIN); if m.fx.len() != n { return true; }
        let y = m.past.take(); if y.is_empty() { return false; } let d: Vec<f32> = y.iter().flat_map(|v| [v * g; 2]).collect(); let n = d.len();
        m.fx.push(Fx { id: audio::AGAIN.into(), data: Arc::new(d), local: 0, mic: n, vol: 1.0 }); true
    }
    /// Puts the last half minute of the channel aside, to cut a clip out of it. Nothing when nobody has talked.
    pub fn talk_take(&self) -> Value {
        let x = self.sh.mix.lock().unwrap().reel.take(); if x.len() < 24000 { return Value::Null; }
        let (id, v) = (self.file_no(), json!({ "secs": reel::secs(&x), "bars": reel::bars(&x) })); let mut l = self.talks.lock().unwrap(); l.push((id, x)); if l.len() > 8 { l.remove(0); } /* the page keeps five and says which one goes */ let mut v = v; v["id"] = json!(id); v
    }
    fn talk_cut(&self, id: u32, from: f32, to: f32) -> Vec<f32> { self.talks.lock().unwrap().iter().find(|t| t.0 == id).map(|t| reel::cut(&t.1, from, to)).unwrap_or_default() }
    /// For your ears only, as loud as it will be on the board.
    pub fn talk_play(&self, id: u32, from: f32, to: f32) -> bool {
        let mut d: Vec<f32> = self.talk_cut(id, from, to).iter().flat_map(|v| [*v; 2]).collect(); even::even(&mut d); let n = d.len();
        // Given up while it was made ready: then it must not begin any more.
        let l = self.talks.lock().unwrap(); let mut m = self.sh.mix.lock().unwrap(); m.fx.retain(|f| !f.id.starts_with("~c")); if n == 0 || !l.iter().any(|t| t.0 == id) { return false; }
        m.fx.push(Fx { id: format!("~c{id}"), data: Arc::new(d), local: 0, mic: n, vol: 0.6 }); true
    }
    pub fn talk_hush(&self) { self.sh.mix.lock().unwrap().fx.retain(|f| !f.id.starts_with("~c")); }
    pub fn talk_keep(&self, id: u32, from: f32, to: f32, dir: &std::path::Path) -> Result<String, String> {
        let y = self.talk_cut(id, from, to); if y.is_empty() { return Err("gone".into()); }
        reel::keep(&y, dir).map(|p| p.to_string_lossy().into_owned()).map_err(|e| { tracing::warn!("clip: {e}"); e.to_string() })
    }
    pub fn talk_drop(&self, id: u32) { self.talks.lock().unwrap().retain(|t| t.0 != id); let id = format!("~c{id}"); self.sh.mix.lock().unwrap().fx.retain(|f| f.id != id); }
    pub fn whisper_to(&self, ids: Vec<u16>, rooms: Vec<u64>) { self.sh.wish(ids, rooms); }
    /// Every transfer of a file has its own number, also over several connections.
    pub fn file_no(&self) -> u32 { static NO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1); NO.fetch_add(1, Relaxed) }
    pub fn try_no(&self) -> u32 { self.tries.fetch_add(1, Relaxed) + 1 }
    /// Records a sample for a report, three seconds of silence and five of talking. `state`: talked (too early, nothing is kept), none (nothing came from the microphone) or ok,
    /// with `db` for its loudest moment. It stays in memory until it is sent or dropped.
    pub fn sample(&self, strict: bool) -> Value { let Some(x) = mic::sample(&self.sh, 3, 5, strict) else { return json!({ "state": "talked" }) }; let p = x.iter().fold(0f32, |m, v| m.max(v.abs())); let ok = p > 1e-4; *self.sample.lock().unwrap() = if ok { x } else { vec![] }; if ok { json!({ "state": "ok", "db": 20.0 * p.log10() }) } else { json!({ "state": "none" }) } }
    pub fn sample_play(&self) { let x = self.sample.lock().unwrap().clone(); self.replay(&x, 1.0); }
    pub fn sample_take(&self) -> Vec<f32> { std::mem::take(&mut *self.sample.lock().unwrap()) }
    pub fn mic_trace(&self) -> Value { mic::trace(&self.sh, 5) }
    /// Three seconds of silence; false as soon as somebody talks in it.
    pub fn mic_quiet(&self, strict: bool) -> bool { mic::quiet(&self.sh, 3, strict) }
    /// `first`: how it sounds now is kept, to be compared later.
    pub fn mic_check(&self, first: bool) -> serde_json::Value { let c = self.sh.cfg.lock().unwrap().clone(); let r = mic::check(&self.sh, 7); if first { *self.first.lock().unwrap() = (self.sh.take.lock().unwrap().clone(), c); } r }
    /// The best settings for what was just recorded.
    pub fn mic_tune(&self) -> Option<tune::Choice> { let (t, c) = (self.sh.take.lock().unwrap().clone(), self.sh.cfg.lock().unwrap().clone()); let r = tune::choose(&t, &c); tracing::warn!("mic tune: {r:?}, before noise {}, mode {}, threshold {}", c.noise, c.mode, c.threshold); r }
    /// What was recorded as the others would hear it, before and with the settings of now.
    pub fn mic_play(&self, now: bool) -> bool {
        let (t, c) = if now { (self.sh.take.lock().unwrap().clone(), self.sh.cfg.lock().unwrap().clone()) } else { self.first.lock().unwrap().clone() };
        let y = tune::render(&t, &c); if y.iter().all(|v| v.abs() < 1e-4) { return false; } self.replay(&y, 1.0); true
    }
    pub fn mic_fix(&self, id: String, state: String, peak: f32) -> bool { let Some(b) = mic::fix(id, state, peak) else { return false }; self.sh.relevel(); b.keep(&mut self.before.lock().unwrap()); true }
    pub fn mic_undo(&self) -> bool { let mut o = self.before.lock().unwrap(); let any = !o.is_empty(); o.retain(|b| !mic::undo(b)); if any { self.sh.relevel(); } any && o.is_empty() }
    /// A clip that is not on the board yet, for your ears only; the same one again stops it.
    /// `no` is from `try_no`, taken before the clip was fetched: a slow one must not cut off what was pressed later.
    pub fn try_clip(&self, no: u32, id: &str, path: &std::path::Path) -> Result<bool, String> {
        if self.tries.load(Relaxed) != no { return Ok(false); }
        let id = format!("~t{id}"); let was = { let mut m = self.sh.mix.lock().unwrap(); let was = m.fx.iter().any(|f| f.id == id); m.fx.retain(|f| !f.id.starts_with("~t")); was };
        if was { return Ok(false); }
        let d = find::clip(path).map_err(|e| e.to_string())?; let n = d.len();
        let mut m = self.sh.mix.lock().unwrap(); if self.tries.load(Relaxed) != no { return Ok(false); } m.fx.retain(|f| !f.id.starts_with("~t")); m.fx.push(Fx { id, data: Arc::new(d), local: 0, mic: n, vol: 0.6 }); Ok(true)
    }
    /// A sound for something that happened. Only you hear it, also with the others switched off.
    pub fn notify(&self, name: &str, vol: f32) {
        let Some(d) = sounds::note(name) else { return };
        let n = d.len();
        let mut m = self.sh.mix.lock().unwrap();
        m.fx.retain(|f| f.id != "~n"); // the newest wins, they never pile up
        m.fx.push(Fx { id: "~n".into(), data: Arc::new(d), local: 0, mic: n, vol: vol.clamp(0.0, 1.0) });
    }
    /// Plays a pad to the channel and to yourself; pressing a playing pad stops it. Pressed again while it is still being read, it plays once.
    pub fn fx(&self, id: &str, path: &str, vol: f32) -> Result<bool, String> {
        {
            let mut l = self.loading.lock().unwrap(); if l.contains(id) { return Ok(true); }
            let mut m = self.sh.mix.lock().unwrap();
            let n = m.fx.len();
            m.fx.retain(|f| f.id != id);
            if m.fx.len() != n { return Ok(false); }
            l.insert(id.into());
        }
        let data = self.clip(path); let mut l = self.loading.lock().unwrap(); let wanted = l.remove(id); let data = data?;
        if !wanted { return Ok(false); } // everything was stopped meanwhile
        self.sh.mix.lock().unwrap().fx.push(Fx { id: id.into(), data, local: 0, mic: 0, vol });
        Ok(true)
    }
    /// What a pad draws: see `even::shape`. Not kept in memory: a whole soundboard would push out what is used.
    pub fn fx_shape(&self, path: &str) -> Result<String, String> { let had = self.clips.lock().unwrap().get(path); Ok(match had { Some(d) => even::shape(&d), None => even::shape(&read(path)?) }) }
    fn clip(&self, path: &str) -> Result<Arc<Vec<f32>>, String> {
        let cached = self.clips.lock().unwrap().get(path);
        Ok(match cached {
            Some(d) => d,
            None => {
                let d = Arc::new(read(path)?);
                self.clips.lock().unwrap().put(path, d.clone());
                d
            }
        })
    }
    /// The user's own sound for coming into a channel: the first two seconds of a pad, sent like the soundboard, so everybody hears it
    /// whatever client they have, and those who switched soundboards off do not. `test`: for the user's ears only.
    pub fn enter(&self, path: &str, vol: f32, test: bool) -> Result<(), String> {
        let d = Arc::new(first(&self.clip(path)?)); let (id, mic) = if test { ("~e", d.len()) } else { ("enter", 0) };
        let mut m = self.sh.mix.lock().unwrap(); m.fx.retain(|f| f.id != id); m.fx.push(Fx { id: id.into(), data: d, local: 0, mic, vol: vol.clamp(0.0, 1.0) }); Ok(())
    }
    pub fn fx_stop(&self) { self.loading.lock().unwrap().clear(); self.sh.mix.lock().unwrap().fx.clear(); }
    /// What plays, and how far it is, from 0 to 1.
    pub fn fx_playing(&self) -> Vec<(String, f32)> { self.sh.mix.lock().unwrap().fx.iter().map(|f| (f.id.clone(), (if f.local > 0 { f.local } else { f.mic } as f32 / f.data.len().max(1) as f32).min(1.0))).collect() }

    /// `password`: that of the channel, in plain words.
    pub fn bot_start(&self, name: String, identity: String, volume: f32, password: Option<String>) -> Result<String, String> {
        let Some((ch, _)) = self.here.lock().unwrap().clone() else { return Err("offline".into()) };
        self.bot_stop();
        let mut req = self.last.lock().unwrap().clone();
        req.nickname = name;
        req.channel = String::new();
        let (id, saved) = net::identity(&identity);
        let (tx, rx) = unbounded_channel();
        *self.bot.lock().unwrap() = Some(tx);
        let (e, k) = (self.emit.clone(), self.kept.clone());
        on_thread("music", move || music::run(req, id, Some(ch), volume, k, e, rx, password));
        Ok(saved)
    }
    pub fn bot_stop(&self) { if let Some(b) = self.bot.lock().unwrap().take() { let _ = b.send(music::MusicCmd::Quit); } }
    pub fn bot(&self, c: music::MusicCmd) { if let Some(b) = &*self.bot.lock().unwrap() { let _ = b.send(c); } }
    pub fn here(&self) -> Option<u64> { self.here.lock().unwrap().as_ref().map(|h| h.0) }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use std::sync::{Arc, Mutex};
    type Told = Arc<Mutex<Vec<(String, Value)>>>;
    fn engine(n: &str) -> (Arc<super::Engine>, Told) {
        let got: Told = Default::default(); let g = got.clone(); let keep = std::env::temp_dir().join(format!("voxio-{n}-{}.json", std::process::id()));
        (super::Engine::new(Default::default(), Default::default(), super::keep::Keep::new(keep), Arc::new(move |n, v| g.lock().unwrap().push((n.into(), v)))), got)
    }
    #[test]
    fn a_page_that_comes_late_can_ask() {
        let (e, got) = engine("late"); std::thread::sleep(std::time::Duration::from_millis(400));
        let v = e.mic_state().unwrap(); let last = got.lock().unwrap().iter().rev().find(|x| x.0 == "mic").unwrap().1.clone();
        assert_eq!(v["inOk"], last["inOk"]); assert!(v["inOk"].is_boolean() && v["device"].is_object());
    }
    #[test]
    fn a_message_that_cannot_go_comes_back() {
        let (e, got) = engine("said"); let say = |no: Value| e.cmd(serde_json::from_value(json!({ "op": "say", "target": "channel", "text": "x", "no": no })).unwrap());
        say(Value::Null); say(json!(7)); let v: Vec<_> = got.lock().unwrap().iter().filter(|x| x.0 == "said").map(|x| x.1.clone()).collect(); assert_eq!(v, [json!({ "no": 7, "code": "offline", "detail": "" })]);
    }
    #[test]
    fn a_pad_pressed_twice_plays_once() {
        let (e, _) = engine("pad"); let p = std::env::temp_dir().join(format!("voxio-pad-{}.wav", std::process::id())); super::decode::write_wav(&p, &vec![0.1; 96000 * 20], 2).unwrap(); let p = p.to_str().unwrap();
        std::thread::scope(|s| { for _ in 0..2 { s.spawn(|| e.fx("a", p, 1.0).unwrap()); } }); assert_eq!(e.fx_playing(), [("a".to_string(), 0.0)]);
        assert_eq!(e.fx("a", p, 1.0), Ok(false)); assert!(e.fx("b", "/nope.wav", 1.0).is_err() && e.fx("b", "/nope.wav", 1.0).is_err()); let _ = std::fs::remove_file(p);
    }
    #[test]
    fn clips_do_not_pile_up() {
        let mut c = super::Clips::default(); let d = std::sync::Arc::new(vec![0f32; super::Clips::MAX / 3]);
        for p in ["a", "b", "c"] { c.put(p, d.clone()); } assert!(c.get("a").is_some()); c.put("d", d.clone()); assert!(c.get("b").is_none() && c.get("a").is_some() && c.0.len() == 3);
        c.put("a", d.clone()); assert_eq!(c.0.len(), 3); c.put("big", std::sync::Arc::new(vec![0.0; super::Clips::MAX + 1])); assert!(c.get("big").is_none() && c.0.len() == 3);
    }
    #[test]
    fn coming_in_is_short() {
        let y = super::first(&vec![0.5; 48000 * 2 * 9]); assert_eq!(y.len(), 48000 * 2 * 2); assert!(y[y.len() - 1].abs() < 0.001 && y[48000] == 0.5);
        assert_eq!(super::first(&[0.5; 960]), vec![0.5; 960]);
    }
}
