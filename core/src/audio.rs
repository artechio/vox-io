//! Microphone pipeline (echo cancel, denoise, level, gate, opus) and playback mixer.
use crate::clear::Clear;
use crate::back::{Back, Own};
use crate::dsp::{rms_db, soft_clip, Resampler};
use crate::echo::EchoWatch;
use crate::morph::Morph;
use crate::voicecmd::{louder, matches, pack, Enrol, Gate, Held, Job, Spotter, Takes, Voice, Who};
use serde_json::json;
use anyhow::{anyhow, Result};
use audiopus::{coder::Encoder, Application, Bitrate, Channels, SampleRate};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use nnnoiseless::DenoiseState;
use serde::{Deserialize, Serialize};
use sonora::{config as sc, AudioProcessing, Config, StreamConfig};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tsclientlib::{audio::AudioHandler, ClientId};
use tsproto_packets::packets::{AudioData, CodecType, OutAudio, OutPacket};

pub const FRAME: usize = 480;
/// Kept from before the gate opened: 160 ms.
const PRE: usize = 48 * 160;
/// The last words of others, heard once more.
pub const AGAIN: &str = "~g";
/// Music under a voice: 11 dB less.
const DUCK: f32 = 0.28;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioCfg {
    pub input: Option<String>,
    pub output: Option<String>,
    /// "off" | "normal" | "strong"
    pub noise: String,
    pub echo: bool,
    pub agc: bool,
    /// "voice" | "ptt" | "open"
    pub mode: String,
    /// Gate threshold in dBFS.
    pub threshold: f32,
    pub mic_gain: f32,
    pub out_gain: f32,
    /// How loud the soundboard is in your own ears.
    pub fx_local: f32,
    /// Let only the enrolled voice through.
    pub only_me: bool,
    /// Listen for spoken commands.
    pub commands: bool,
    /// Remove noise from people whose client did not do it.
    pub clean_in: bool,
    /// Everybody equally loud, for these ears only.
    pub even_in: bool,
    /// Remove the echo of people from whom one comes back.
    pub undo_in: bool,
    /// Music bots and the soundboards of others, for these ears only.
    pub hear_music: bool,
    pub hear_fx: bool,
    /// Music bots are quieter while somebody talks.
    pub duck: bool,
    /// The own voice as from a studio.
    pub studio: bool,
    /// Everybody from a direction of their own.
    pub place: bool,
    /// One of `morph::KINDS`, or empty.
    pub morph: String,
}
impl Default for AudioCfg {
    fn default() -> Self {
        Self { input: None, output: None, noise: "strong".into(), echo: true, agc: true, mode: "voice".into(), threshold: -48.0, mic_gain: 1.0, out_gain: 1.0, fx_local: 0.6, only_me: false, commands: false, clean_in: true, even_in: true, undo_in: true, hear_music: true, hear_fx: true, duck: true, studio: false, morph: String::new(), place: false }
    }
}

pub struct Fx { pub id: String, pub data: Arc<Vec<f32>>, pub local: usize, pub mic: usize, pub vol: f32 }

#[derive(Default)]
pub struct Mix {
    pub handler: AudioHandler<ClientId>,
    pub volumes: HashMap<ClientId, f32>,
    pub levels: HashMap<ClientId, f32>,
    pub fx: Vec<Fx>,
    pub monitor: VecDeque<f32>,
    pub clean: Clean,
    pub seats: crate::seats::Seats,
    pub past: crate::again::Past,
    /// The talk of this channel, for a clip; and who whispers to us just now, which is never part of it.
    pub reel: crate::reel::Reel,
    pub soft: HashSet<ClientId>,
    /// How far everybody is turned down while that is heard once more.
    turn: f32,
    roof: crate::louder::Roof,
}

impl Mix {
    /// Everybody may come back under another number.
    pub fn leave(&mut self) { self.handler.reset(); self.volumes.clear(); self.levels.clear(); self.clean.clear(); self.seats.clear(); self.reel.room(None); self.soft.clear(); }
}

/// Some go down while somebody else talks.
#[derive(Default)]
struct Dip {
    /// Pieces in which somebody was heard, for how many the others stay down, and how far down they are.
    said: u32,
    hush: u32,
    low: (f32, f32),
}
impl Dip {
    /// From and to for the next 10 ms: down within 0.15 s, held for a second between two sentences, slowly back.
    fn step(&mut self, on: bool, talk: bool) {
        self.said = if talk { (self.said + 1).min(6) } else { self.said.saturating_sub(1) };
        self.hush = if on && self.said >= 4 { 100 } else if on { self.hush.saturating_sub(1) } else { 0 };
        let was = self.low.1; self.low = (was, if self.hush > 0 { (was + 1.0 / 15.0).min(1.0) } else { (was - 1.0 / 90.0).max(0.0) });
    }
    /// The same as loudness, when the lowest is `to`.
    fn gain(&self, to: f32) -> (f32, f32) { (1.0 - (1.0 - to) * self.low.0, 1.0 - (1.0 - to) * self.low.1) }
}
fn slide(x: &mut [f32], (a, b): (f32, f32)) { if a == 1.0 && b == 1.0 { return; } let n = x.len().max(1) as f32; for (i, v) in x.iter_mut().enumerate() { *v *= a + (b - a) * i as f32 / n; } }

/// Noise removal for what others send. Music would be destroyed by it, and Vox I/O has cleaned its own voice already.
#[derive(Default)]
pub struct Clean {
    pub on: bool,
    pub no_music: bool,
    pub duck: bool,
    music_dip: Dip,
    /// Priority speakers: while one of them talks everybody else goes down to `dim`, as the server wants it.
    pub first: HashSet<ClientId>,
    pub dim: f32,
    first_dip: Dip,
    pub no_fx: bool,
    /// People whose soundboard is off here.
    pub board_off: HashSet<ClientId>,
    /// What the user picked for one person.
    pub pick: HashMap<ClientId, bool>,
    pub vox: HashSet<ClientId>,
    /// Those of them who leave their noise in.
    pub raw: HashSet<ClientId>,
    /// Find the echo of anybody without being asked.
    pub undo: bool,
    /// What the user picked for one person's echo.
    pub undo_pick: HashMap<ClientId, bool>,
    pub music: HashSet<ClientId>,
    /// Whoever was heard as a bot; kept between two songs.
    pub bots: HashSet<ClientId>,
    /// The bots of this app, which say so themselves.
    pub ours: HashSet<ClientId>,
    /// When music last came from somebody. What is still waiting to be played keeps its mark for a moment.
    heard: HashMap<ClientId, Instant>,
    /// People in a channel set to music quality: other clients send plain speech as music there.
    pub plain: HashSet<ClientId>,
    den: HashMap<ClientId, Box<DenoiseState<'static>>>,
    /// Who may send the user's own voice back, for how many pieces they said nothing, and that voice.
    back: HashMap<ClientId, (Back, u32)>,
    own: Own,
    /// Dull voices the user wants clear.
    bright: HashMap<ClientId, Clear>,
    /// How loud everybody is, to make them equal.
    pub even: bool,
    pub level: HashMap<ClientId, crate::louder::Level>,
    roof: HashMap<ClientId, crate::louder::Roof>,
}
impl Clean {
    /// Music from a bot stays as it was sent, whatever is switched on: no noise or echo removal, nothing cleared up.
    fn robot(&self, id: &ClientId) -> bool { self.ours.contains(id) || self.bots.contains(id) }
    pub fn wants(&self, id: &ClientId) -> bool { !self.robot(id) && !self.music.contains(id) && self.pick.get(id).copied().unwrap_or(self.on && (!self.vox.contains(id) || self.raw.contains(id))) }
    /// Vox I/O marks its voice as music while a soundboard plays into it. Anybody else who sends music is a bot.
    fn hushed(&self, id: &ClientId) -> bool { self.music.contains(id) && if self.vox.contains(id) { self.no_fx || self.board_off.contains(id) } else { self.no_music } }
    /// A music bot, and not a soundboard.
    fn is_bot(&self, id: &ClientId) -> bool { self.music.contains(id) && !self.vox.contains(id) }
    /// Every packet that comes in, before it is queued.
    pub fn packet(&mut self, id: ClientId, music: bool, empty: bool) {
        if empty { return; }
        if music && !self.vox.contains(&id) && !self.plain.contains(&id) { self.bots.insert(id); } else if !music { self.bots.remove(&id); }
        if music && (self.vox.contains(&id) || !self.plain.contains(&id)) { self.music.insert(id); self.heard.insert(id, Instant::now()); }
        else if !music && self.heard.get(&id).is_none_or(|t| t.elapsed() > Duration::from_millis(200)) || music { self.music.remove(&id); self.heard.remove(&id); }
    }
    /// Speech in a channel of music quality may have come in before that was known.
    pub fn sure(&mut self) { let (p, v) = (&self.plain, &self.vox); self.bots.retain(|i| !p.contains(i) && !v.contains(i)); }
    pub fn forget(&mut self, id: &ClientId) { self.bots.remove(id); self.ours.remove(id); self.heard.remove(id); self.plain.remove(id); self.board_off.remove(id); self.pick.remove(id); self.vox.remove(id); self.raw.remove(id); self.first.remove(id); self.undo_pick.remove(id); self.music.remove(id); self.den.remove(id); self.back.remove(id); self.bright.remove(id); self.level.remove(id); self.roof.remove(id); }
    pub fn brighten(&mut self, id: ClientId, on: bool) { if on { self.bright.entry(id).or_default(); } else { self.bright.remove(&id); } }
    pub fn undo_echo(&mut self, id: ClientId, on: Option<bool>) { match on { Some(v) => { self.undo_pick.insert(id, v); } None => { self.undo_pick.remove(&id); } } self.back.remove(&id); }
    /// Is anybody's echo looked for at all?
    fn listens(&self) -> bool { self.undo || self.undo_pick.values().any(|v| *v) }
    /// Bots play what nobody here said. For a soundboard the word of the user counts.
    fn undoes(&self, id: &ClientId) -> bool { !self.robot(id) && self.undo_pick.get(id).copied().unwrap_or(self.undo && !self.music.contains(id)) }
    /// People from whom an echo comes, and whether it was heard just now.
    pub fn echoes(&self) -> Vec<(ClientId, bool)> { let mut v: Vec<_> = self.back.iter().filter(|(_, b)| b.1 < 6000 && b.0.found()).map(|(k, b)| (*k, b.0.fresh(&self.own))).collect(); v.sort_by_key(|k| k.0.0); v }
    pub fn clear(&mut self) { *self = Self { on: self.on, even: self.even, no_music: self.no_music, no_fx: self.no_fx, undo: self.undo, duck: self.duck, ..Default::default() }; }
    fn ducks(&mut self, talk: bool) { self.music_dip.step(self.duck, talk); }
    /// 10 ms of 48 kHz stereo, in place.
    fn run(&mut self, id: &ClientId, x: &mut [f32]) {
        if x.len() != FRAME * 2 || !self.wants(id) { return; }
        let d = self.den.entry(*id).or_insert_with(DenoiseState::new);
        let (mut i, mut o) = ([0f32; FRAME], [0f32; FRAME]);
        for (m, s) in i.iter_mut().zip(x.chunks_exact(2)) { *m = (s[0] + s[1]) * 0.5 * 32768.0; }
        d.process_frame(&mut o, &i);
        for (s, o) in x.chunks_exact_mut(2).zip(&o) { let v = o / 32768.0; s[0] = v; s[1] = v; }
    }
}

pub struct Shared {
    pub cfg: Mutex<AudioCfg>,
    pub cfg_ver: AtomicU32,
    /// Bumped per connection, so a closing one never tears down its successor.
    pub gen: AtomicU32,
    pub muted: AtomicBool,
    pub deaf: AtomicBool,
    pub ptt: AtomicBool,
    /// For the log: how long the key was down, in 10 ms, and for how much of it nothing went out.
    pub keyed: AtomicU32,
    pub dumb: AtomicU32,
    /// For "nobody hears me", only ever going up: 10 ms with the talk key down, 10 ms let through by the gate, packets that left the computer.
    pub trail: [AtomicU32; 3],
    /// Talk key held by voice instead of by hand.
    pub latch: AtomicBool,
    /// The key for whispering is down, and who hears it.
    pub whisper: AtomicBool, pub to: Mutex<Whom>,
    /// Whom the user chose, people and whole channels, and whom they may reach (`near`): only what is both gets into `to`. A whisper of anybody into another channel would let two teams cheat.
    pub ears: Mutex<((Vec<u16>, Vec<u64>), Option<HashSet<u16>>)>,
    pub voice: Mutex<Voice>,
    pub voice_ver: AtomicU32,
    /// The id of the open microphone. The number goes up when it is opened or its level in Windows is changed.
    pub mic: Mutex<(u32, String)>,
    /// Names of the microphone and the speaker that stand in for the chosen ones.
    pub stand: Mutex<[Option<String>; 2]>,
    pub job: Mutex<Job>,
    /// A recorded command is being played back; these 10 ms pieces are not listened to.
    pub replay: AtomicU32,
    /// 0 unsure, 1 me, 2 somebody else, 3 not in use.
    pub who: AtomicU32,
    pub emit: std::sync::OnceLock<crate::Emit>,
    pub monitor: AtomicBool,
    pub tx: AtomicBool,
    pub out_ok: AtomicBool,
    pub in_ok: AtomicBool,
    pub mic_db: AtomicU32,
    /// As the device delivers it: highest sample since the last look, samples at the top, and times sound got lost.
    pub raw_peak: AtomicU32,
    /// The same for the microphone check.
    pub top: AtomicU32,
    /// What the microphone gives, untouched, while the settings are being found. It is kept in memory only.
    pub take: Mutex<crate::tune::Take>, pub taking: AtomicBool,
    /// Frames of 10 ms that sounded like speech.
    pub talk: AtomicU32,
    pub clip: AtomicU32,
    pub lost: AtomicU32,
    /// Goes up whenever a device is opened or replaced; odd with headphones.
    pub route: AtomicU32,
    /// Echo against the voice in dB, and whether the canceller is in use.
    pub echo_db: AtomicU32,
    pub echo_on: AtomicBool,
    /// Somebody else's client says that an echo comes from here.
    pub echo_told: AtomicBool,
    /// Packets the network part was too busy to take.
    pub full: AtomicU32,
    pub mix: Mutex<Mix>,
    pub far: Mutex<VecDeque<f32>>,
    pub game: Mutex<Option<crate::game::Game>>,
    pub face: Mutex<crate::face::Mine>,
    pub sink: Mutex<Option<mpsc::Sender<OutPacket>>>,
}
impl Shared {
    /// Whom the user wants to whisper to, wherever they are now.
    pub fn wish(&self, ids: Vec<u16>, rooms: Vec<u64>) { self.ears.lock().unwrap().0 = (ids, rooms); self.aim(); }
    /// Who may hear a whisper of ours: these. None: whoever is on the server, and whole channels; that is for admins.
    pub fn near(&self, ids: Option<HashSet<u16>>) { { let mut e = self.ears.lock().unwrap(); if e.1 == ids { return; } e.1 = ids; } self.aim(); }
    fn aim(&self) { let e = self.ears.lock().unwrap(); let (ids, rooms) = &e.0; *self.to.lock().unwrap() = match &e.1 { None => Whom::new(ids.clone(), rooms.clone()), Some(n) => Whom::new(ids.iter().copied().filter(|i| n.contains(i)).collect(), vec![]) }; }
    fn tell(&self, n: &str, v: serde_json::Value) { if let Some(e) = self.emit.get() { e(n, v) } }
    pub fn device(&self) -> serde_json::Value { let s = self.stand.lock().unwrap(); json!({ "input": s[0], "output": s[1] }) }
    /// The page hears of it only when it changes.
    fn stands(&self, now: [Option<String>; 2]) { if std::mem::replace(&mut *self.stand.lock().unwrap(), now.clone()) != now { self.tell("device", self.device()); } }
    /// The level of the microphone in Windows was changed: how loud the user is with it has to be found anew, also after the next start.
    pub fn relevel(&self) { if let Some(m) = &mut self.voice.lock().unwrap().me { m.dev.clear(); } self.voice_ver.fetch_add(1, Relaxed); self.mic.lock().unwrap().0 += 1; }
    pub fn new(cfg: AudioCfg) -> Arc<Self> {
        Arc::new(Self {
            cfg: Mutex::new(cfg), cfg_ver: AtomicU32::new(1), gen: AtomicU32::new(0), muted: false.into(), deaf: false.into(), ptt: false.into(), keyed: 0.into(), dumb: 0.into(), trail: Default::default(), latch: false.into(), whisper: false.into(), to: Default::default(), ears: Mutex::new((Default::default(), Some(HashSet::new()))), voice: Default::default(), voice_ver: AtomicU32::new(1), mic: Default::default(), stand: Default::default(), job: Default::default(), replay: AtomicU32::new(0), who: AtomicU32::new(3), emit: Default::default(),
            monitor: false.into(), tx: false.into(), out_ok: false.into(), in_ok: false.into(), mic_db: AtomicU32::new((-100f32).to_bits()), raw_peak: AtomicU32::new(0), top: AtomicU32::new(0), talk: AtomicU32::new(0), take: Default::default(), taking: false.into(), clip: AtomicU32::new(0), lost: AtomicU32::new(0), route: AtomicU32::new(0), echo_db: AtomicU32::new(0), echo_on: false.into(), echo_told: false.into(), full: AtomicU32::new(0),
            mix: Default::default(), far: Default::default(), game: Default::default(), face: Default::default(), sink: Mutex::new(None),
        })
    }
}

/// Everything that happens to 10 ms of microphone audio.
pub struct Cleaner { front: AudioProcessing, /** The same without the canceller, for when there is no echo. */ dry: Option<(AudioProcessing, VecDeque<f32>)>, watch: EchoWatch, wet: f32, agc: AudioProcessing, rnn: Box<DenoiseState<'static>>, strong: bool, use_agc: bool, /** Cleaned, before auto gain. */ pub clean: [f32; FRAME] }

/// The canceller answers 8 ms later than the plain path.
const LATE: usize = 384;
impl Cleaner {
    /// For measuring: the canceller all the time.
    pub fn always(&mut self) { self.dry = None; }
    pub fn echo(&self) -> bool { self.wet > 0.0 }
    pub fn told(&mut self) { self.watch.told(); }
    pub fn echo_level(&self) -> f32 { self.watch.level() }
    /// Another microphone or speaker: what was known about the echo is worth nothing.
    pub fn moved(&mut self, headphones: bool) { self.watch = EchoWatch::new(); if headphones { self.watch.headphones(); } }
    /// Other settings while talking: only what changed starts anew, or the voice would jump.
    pub fn again(&mut self, old: &AudioCfg, cfg: &AudioCfg) {
        (self.strong, self.use_agc) = (cfg.noise == "strong", cfg.agc);
        if old.echo != cfg.echo || (old.noise == "normal") != (cfg.noise == "normal") { let n = Self::new(cfg); (self.front, self.dry, self.wet) = (n.front, n.dry, n.wet); }
    }
    pub fn new(cfg: &AudioCfg) -> Self {
        let mono = StreamConfig::new(48000, 1);
        let front = |echo: bool| AudioProcessing::builder().config(Config {
            echo_canceller: echo.then(Default::default),
            high_pass_filter: Some(Default::default()),
            noise_suppression: (cfg.noise == "normal").then(|| sc::NoiseSuppression { level: sc::NoiseSuppressionLevel::High, ..Default::default() }),
            ..Default::default()
        }).capture_config(mono).render_config(mono).build();
        let agc = AudioProcessing::builder().config(Config {
            gain_controller2: Some(sc::GainController2 {
                adaptive_digital: Some(sc::AdaptiveDigital { max_gain_db: 24.0, initial_gain_db: 6.0, ..Default::default() }),
                ..Default::default()
            }),
            ..Default::default()
        }).capture_config(mono).render_config(mono).build();
        Self { front: front(cfg.echo), dry: cfg.echo.then(|| (front(false), VecDeque::from(vec![0.0; LATE]))), watch: EchoWatch::new(), wet: if cfg.echo { 1.0 } else { 0.0 }, agc, rnn: DenoiseState::new(), strong: cfg.noise == "strong", use_agc: cfg.agc, clean: [0.0; FRAME] }
    }
    pub fn far(&mut self, x: &[f32]) {
        let mut o = [0f32; FRAME];
        let _ = self.front.process_render_f32(&[x], &mut [&mut o]);
        if self.dry.is_some() { self.watch.far(x); }
    }
    /// Returns (level in dBFS before auto gain, speech probability).
    pub fn near(&mut self, x: &mut [f32; FRAME]) -> (f32, f32) {
        let mut a = *x;
        let _ = self.front.process_capture_f32(&[&x[..]], &mut [&mut a]);
        if let Some((dry, late)) = &mut self.dry {
            let mut d = *x;
            let _ = dry.process_capture_f32(&[&x[..]], &mut [&mut d]);
            late.extend(d);
            let (from, to) = (self.wet, if self.watch.near(x) { (self.wet + 0.5).min(1.0) } else { (self.wet - 0.5).max(0.0) });
            for (i, v) in a.iter_mut().enumerate() { let t = from + (to - from) * i as f32 / FRAME as f32; *v = *v * t + late.pop_front().unwrap_or(0.0) * (1.0 - t); }
            self.wet = to;
        }
        let mut inp = [0f32; FRAME];
        let mut out = [0f32; FRAME];
        for i in 0..FRAME { inp[i] = a[i] * 32768.0; }
        let vad = self.rnn.process_frame(&mut out, &inp);
        if self.strong { for i in 0..FRAME { a[i] = out[i] / 32768.0; } }
        let db = rms_db(&a);
        self.clean = a;
        if self.use_agc {
            let _ = self.agc.process_capture_f32(&[&a], &mut [&mut x[..]]);
        } else { *x = a; }
        (db, vad)
    }
}

pub fn opus(ch: Channels, app: Application, bps: i32) -> Encoder {
    let mut e = Encoder::new(SampleRate::Hz48000, ch, app).expect("opus");
    let _ = e.set_bitrate(Bitrate::BitsPerSecond(bps));
    let _ = e.set_inband_fec(true);
    let _ = e.set_packet_loss_perc(10);
    e
}

/// Whether a voice gets out just now. Once open, quieter speech keeps it open, so the end of a sentence is not lost.
pub fn heard(hold: &mut u32, threshold: f32, db: f32, vad: f32) -> bool {
    if (db > threshold && vad > 0.45) || (*hold > 0 && db > threshold - 12.0 && vad > 0.3) { *hold = 45; } else { *hold = hold.saturating_sub(1); }
    *hold > 0
}
/// Runs until the capture channel closes.
pub fn mic_worker(sh: Arc<Shared>, rx: Receiver<Vec<f32>>) {
    let mut cfg = sh.cfg.lock().unwrap().clone();
    let mut ver = sh.cfg_ver.load(Relaxed);
    let mut under = Under::default(); let mut studio = crate::studio::Studio::default(); let mut cl = Cleaner::new(&cfg);
    let mut enc = opus(Channels::Mono, Application::Voip, 72_000);
    let _ = enc.set_packet_loss_perc(5);
    let mut fifo: Vec<f32> = Vec::new();
    let mut pcm: Vec<f32> = Vec::with_capacity(960);
    let mut hold = 0u32;
    // The gate needs a moment to recognise speech; this is what was said meanwhile.
    let mut pre: VecDeque<f32> = VecDeque::with_capacity(PRE + FRAME);
    let mut pre_lv: VecDeque<(f32, f32)> = VecDeque::new();
    let mut flow = false;
    let mut was = false;
    let mut route = 0;
    let mut sending = false;
    let mut board = false;
    let mut clock = Instant::now();
    let mut buf = [0u8; 480];
    let (mut voice, mut vver) = (Voice::default(), 0);
    let (mut gate, mut held, mut passing, mut spot, mut enrol, mut beat) = (Gate::new(), Held::default(), false, Spotter::new(), None::<Enrol>, 0u32);
    let mut mic = u32::MAX;
    let mut job = Job::None;
    let mut takes = Takes::default();
    let mut change = Morph::default();
    // Who hears it when it is whispered, and how long the channel hears nothing afterwards: the end of the last word is not for it.
    let (mut secret, mut calm): (Option<Whom>, u32) = (None, 0);
    loop {
        match rx.recv_timeout(Duration::from_millis(10)) {
            Ok(v) => { fifo.extend(v); clock = Instant::now(); }
            // Without a working microphone the soundboard still needs a clock.
            Err(RecvTimeoutError::Timeout) => {
                // One that is only late still delivers everything; silence put in between would stay in the voice.
                let wait = Duration::from_millis(if sh.in_ok.load(Relaxed) { 500 } else { 60 });
                fill(&mut fifo, &mut clock, wait);
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Never let latency pile up after a stall.
        if fifo.len() > 48000 / 5 { let d = fifo.len() - 48000 / 25; fifo.drain(..d); }
        let v = sh.cfg_ver.load(Relaxed);
        if v != ver {
            ver = v;
            let n = sh.cfg.lock().unwrap().clone();
            if (n.noise != cfg.noise) || n.echo != cfg.echo || n.agc != cfg.agc { cl.again(&cfg, &n); }
            if n.mic_gain != cfg.mic_gain { gate.louder(louder(cfg.mic_gain, n.mic_gain)); under = Under::default(); studio = Default::default(); }
            cfg = n;
        }
        let r = sh.route.load(Relaxed); if r != route { route = r; under = Under::default(); studio = Default::default(); cl.moved(r & 1 == 1); }
        if sh.echo_told.swap(false, Relaxed) { cl.told(); }
        let mut n = 0;
        while fifo.len() - n >= FRAME {
            let mut f = [0f32; FRAME];
            if sh.taking.load(Relaxed) { let mut t = sh.take.lock().unwrap(); if t.x.len() < t.max { t.x.extend(&fifo[n..n + FRAME]); } }
            for (d, s) in f.iter_mut().zip(&fifo[n..n + FRAME]) { *d = s * cfg.mic_gain; }
            under.run(&mut f);
            n += FRAME;
            loop {
                let far: Vec<f32> = { let mut q = sh.far.lock().unwrap(); if q.len() < FRAME { break; } q.drain(..FRAME).collect() };
                cl.far(&far);
            }
            let muted = sh.muted.load(Relaxed);
            let (db, vad) = cl.near(&mut f); if vad > 0.6 { sh.talk.fetch_add(1, Relaxed); }
            if cfg.studio { studio.run(&mut f, !muted && vad > 0.6); }
            sh.mic_db.store(db.to_bits(), Relaxed);
            sh.echo_on.store(cl.echo(), Relaxed); sh.echo_db.store(cl.echo_level().to_bits(), Relaxed);
            let now = sh.mic.lock().unwrap().0;
            let vv = sh.voice_ver.load(Relaxed);
            if vv != vver { vver = vv; voice = sh.voice.lock().unwrap().clone(); }
            if now != mic { mic = now; let id = sh.mic.lock().unwrap().1.clone(); gate.moved(voice.me.as_ref().and_then(|m| m.level(&id, cfg.mic_gain))); }
            { let j = sh.job.lock().unwrap(); if *j != job { job = j.clone(); spot = Spotter::new(); enrol = None; takes = Takes::default(); } }
            beat = beat.wrapping_add(1);
            match &job {
                Job::Enrol => {
                    let e = enrol.get_or_insert_with(Enrol::default);
                    if let Some(mut me) = e.push(&cl.clean, db, vad) {
                        (me.dev, me.gain) = (sh.mic.lock().unwrap().1.clone(), cfg.mic_gain); gate = Gate::new(); gate.moved(Some(me.db));
                        sh.voice.lock().unwrap().me = Some(me); sh.voice_ver.fetch_add(1, Relaxed); *sh.job.lock().unwrap() = Job::None;
                        sh.tell("voice", json!({ "what": "learned" }));
                    } else if beat % 10 == 0 { sh.tell("voice", json!({ "what": "learning", "p": e.progress() })); }
                }
                Job::Record(a, _) => if let Some(t) = spot.push(&cl.clean, db, vad) {
                    let r = takes.add(&mut sh.voice.lock().unwrap(), a, t);
                    match r {
                        Ok(n) => { sh.tell("voice", json!({ "what": "take", "action": a, "n": n })); if n >= 3 { sh.voice.lock().unwrap().clips.insert(a.clone(), pack(&spot.clip)); sh.voice_ver.fetch_add(1, Relaxed); *sh.job.lock().unwrap() = Job::None; } }
                        Err(why) => sh.tell("voice", json!({ "what": why, "action": a })),
                    }
                },
                Job::None if sh.replay.load(Relaxed) > 0 => if sh.replay.fetch_sub(1, Relaxed) == 1 { spot = Spotter::new(); },
                Job::None => if cfg.commands && !voice.cmds.is_empty() {
                    if let Some(t) = spot.push(&cl.clean, db, vad) {
                        if !(cfg.only_me && voice.me.is_some() && gate.who == Who::Other) { match matches(&voice.cmds, &t) { Some(a) => sh.tell("command", json!(a)), None => sh.tell("voice", json!({ "what": "missed" })) } }
                    }
                },
            }
            let whisper = sh.whisper.load(Relaxed);
            // Somebody of a group came or went while the key is held: the others go on hearing what they hear.
            if let Some(old) = secret.as_mut().filter(|_| whisper) { let new = sh.to.lock().unwrap().clone(); if *old != new && old.meets(&new) {
                let gone = old.without(&new); if sending && !gone.nobody() { send(&sh, &[], CodecType::OpusVoice, &Some(gone)); } *old = new;
            } }
            // All of them can change, too: numbers are given anew after a reconnect.
            if match &secret { None => whisper, Some(to) => !whisper || *to != *sh.to.lock().unwrap() } {
                // Nothing of the one may end up in the other: what is still waiting goes, and a sound that plays is heard here only.
                for s in sh.mix.lock().unwrap().fx.iter_mut() { s.mic = s.data.len(); }
                if sending { send(&sh, &[], CodecType::OpusVoice, &secret); sending = false; }
                pcm.clear(); board = false; held.clear(); pre.clear(); pre_lv.clear(); change.hush(); (hold, flow, was, passing) = (0, false, false, false);
                secret = whisper.then(|| sh.to.lock().unwrap().clone()); calm = if whisper { 0 } else { 30 };
            }
            if calm > 0 { calm = if calm <= 15 && cfg.mode == "ptt" && sh.ptt.load(Relaxed) { 0 } else { calm - 1 }; }
            let key = cfg.mode == "ptt" && sh.ptt.load(Relaxed);
            let mut open = job == Job::None && !muted && match cfg.mode.as_str() {
                _ if whisper => true,
                _ if calm > 0 => false,
                "ptt" => sh.ptt.load(Relaxed) || sh.latch.load(Relaxed),
                "open" => true,
                _ => heard(&mut hold, cfg.threshold, db, vad),
            };
            let auto = !whisper && !matches!(cfg.mode.as_str(), "ptt" | "open");
            if muted || calm > 0 || job != Job::None { pre.clear(); pre_lv.clear(); }
            // Never with a key: nothing said before the press may go out.
            if open && !flow && auto {
                // From where it stopped being silent, so the voice stays no later than it has to.
                let quiet = pre_lv.iter().take_while(|(d, v)| *d < cfg.threshold - 17.0 && *v < 0.2).count().saturating_sub(3).min(pre_lv.len().saturating_sub(8));
                pre.drain(..(quiet * FRAME).min(pre.len()));
                let (a, b) = pre.as_slices(); held.push(a); held.push(b); }
            if open { pre.clear(); pre_lv.clear(); } else if auto && !muted && job == Job::None { pre.extend(&f); pre_lv.push_back((db, vad)); while pre.len() > PRE { pre.pop_front(); } while pre_lv.len() > PRE / FRAME { pre_lv.pop_front(); } }
            flow = open;
            match voice.me.as_ref().filter(|_| cfg.only_me && !whisper) {
                Some(me) => {
                    let who = gate.push(me, &cl.clean, db, vad);
                    sh.who.store(match who { _ if key => 1, Who::Unsure => 0, Who::Mine => 1, Who::Other => 2 }, Relaxed);
                    let ok = who == Who::Mine || gate.trusted();
                    // Whoever holds the key down wants to be heard; that says more than the sound of the voice.
                    if open && key { held.clear(); passing = false; }
                    else if muted || who == Who::Other { held.clear(); passing = false; open = false; }
                    else if open {
                        held.push(&f);
                        passing = ok || who == Who::Unsure && passing && held.len() > FRAME * 6;
                        if passing { held.pull(&mut f, true); } else { held.keep(48000 * 7 / 10); open = false; }
                    } else if held.len() > 0 {
                        // Key released or speech ended: let the rest out if it was mine.
                        passing = passing || ok || gate.short_ok();
                        if passing { held.pull(&mut f, true); open = true; } else { held.clear(); }
                    } else { passing = false; }
                }
                None => {
                    sh.who.store(3, Relaxed);
                    if muted { held.clear(); }
                    else if open && auto { held.push(&f); held.pull(&mut f, false); }
                    else if held.len() > 0 { held.pull(&mut f, false); open = true; }
                }
            }
            // With a key the sound starts and stops anywhere; 5 ms of slope instead of a click.
            if !auto && open != was && !muted { for i in 0..FRAME { let t = (i as f32 / 240.0).min(1.0); f[i] *= if open { t } else { 1.0 - t }; } }
            else if !open { f = [0.0; FRAME]; }
            was = open;
            if muted || job != Job::None { change.hush(); }
            open = change.run(&cfg.morph, &mut f, open);
            let fx = {
                let mut m = sh.mix.lock().unwrap();
                if sh.monitor.load(Relaxed) { m.monitor.extend(f.iter()); }
                let mut any = false;
                for s in m.fx.iter_mut() {
                    if s.mic >= s.data.len() { continue; }
                    any = true;
                    for d in f.iter_mut() {
                        if s.mic + 1 >= s.data.len() { s.mic = s.data.len(); break; }
                        *d += (s.data[s.mic] + s.data[s.mic + 1]) * 0.5 * s.vol;
                        s.mic += 2;
                    }
                }
                if m.clean.listens() { if !whisper && (open || (any && !muted)) { m.clean.own.say(&f); } else { m.clean.own.say(&[0.0; FRAME]); } }
                m.reel.say((!whisper && (open || (any && !muted))).then_some(&f));
                let out_ok = sh.out_ok.load(Relaxed);
                m.fx.retain(|s| s.mic < s.data.len() || (out_ok && s.local < s.data.len()));
                any
            };
            let want = open || (fx && !muted);
            sending |= want;
            board |= fx && !muted;
            sh.tx.store(want, Relaxed);
            if key { sh.trail[0].fetch_add(1, Relaxed); } if want { sh.trail[1].fetch_add(1, Relaxed); }
            if key && !muted { sh.keyed.fetch_add(1, Relaxed); if !want { sh.dumb.fetch_add(1, Relaxed); } }
            if sending {
                pcm.extend(f.iter().map(|v| soft_clip(*v)));
                if pcm.len() >= 960 {
                    if let Ok(len) = enc.encode_float(&pcm[..960], &mut buf[..]) { send(&sh, &buf[..len], if board { CodecType::OpusMusic } else { CodecType::OpusVoice }, &secret); }
                    pcm.clear();
                    board = false;
                    // An empty packet tells the server and everyone listening that we stopped.
                    if !want { sending = false; send(&sh, &[], CodecType::OpusVoice, &secret); }
                }
            }
        }
        fifo.drain(..n);
    }
}

/// Who hears a whisper: people, and everybody in some channels. Who may reach whom: `Shared::ears`.
#[derive(Clone, Default, PartialEq)]
pub struct Whom { pub people: Vec<u16>, pub rooms: Vec<u64> }
impl Whom {
    /// Every packet names them all and has to stay in one piece, beside the voice.
    pub fn new(mut people: Vec<u16>, mut rooms: Vec<u64>) -> Self { people.truncate(60); rooms.truncate(10); people.sort_unstable(); rooms.sort_unstable(); Self { people, rooms } }
    fn meets(&self, o: &Self) -> bool { self.people.iter().any(|p| o.people.contains(p)) || self.rooms.iter().any(|r| o.rooms.contains(r)) }
    fn without(&self, o: &Self) -> Self { Self { people: self.people.iter().copied().filter(|p| !o.people.contains(p)).collect(), rooms: self.rooms.iter().copied().filter(|r| !o.rooms.contains(r)).collect() } }
    fn nobody(&self) -> bool { self.people.is_empty() && self.rooms.is_empty() }
}
/// `to`: only for these. Nobody chosen means that nobody hears it, not everybody.
fn packet(data: &[u8], codec: CodecType, to: &Option<Whom>) -> Option<OutPacket> {
    Some(OutAudio::new(&match to { None => AudioData::C2S { id: 0, codec, data }, Some(v) if v.nobody() => return None, Some(v) => AudioData::C2SWhisper { id: 0, codec, channels: v.rooms.clone(), clients: v.people.clone(), data } }))
}
fn send(sh: &Shared, data: &[u8], codec: CodecType, to: &Option<Whom>) {
    let Some(p) = packet(data, codec, to) else { return };
    if let Some(s) = &*sh.sink.lock().unwrap() { if s.try_send(p).is_err() { sh.full.fetch_add(1, Relaxed); } }
}

/// Fill 10 ms of 48 kHz stereo and hand the mono sum to the echo canceller.
pub fn mix_block(sh: &Shared, out: &mut [f32], gain: f32, fx_local: f32) {
    out.fill(0.0);
    let deaf = sh.deaf.load(Relaxed);
    {
        let mut g = sh.mix.lock().unwrap();
        let m = &mut *g;
        for (id, q) in m.handler.get_mut_queues().iter_mut() { q.volume = if m.clean.hushed(id) { 0.0 } else { m.volumes.get(id).copied().unwrap_or(1.0) }; }
        let (levels, clean, vols) = (&mut m.levels, &mut m.clean, &m.volumes);
        for l in levels.values_mut() { *l *= 0.9; }
        let undo = clean.listens(); if !undo { clean.back.clear(); } let mut all = [0f32; FRAME];
        if undo { clean.own.tick(); }
        let (seats, mut said, mut spoke) = (&mut m.seats, [0f32; FRAME], false); let (soft, mut aloud, mut talked) = (&m.soft, [0f32; FRAME], false);
        let mut talk = false; let mut lead = false; let (bots, rest) = (clean.music_dip.gain(DUCK), clean.first_dip.gain(clean.dim));
        let gone = m.handler.fill_buffer_with_proc(out, |id, x| {
            if clean.even { clean.level.entry(*id).or_default().sides(x); }
            if undo && x.len() == FRAME * 2 {
                if clean.undoes(id) { let careful = clean.undo_pick.get(id) != Some(&true); let b = clean.back.entry(*id).or_insert_with(|| (Back::new(careful), 0)); b.1 = 0; b.0.run(&clean.own, x); }
                for (a, c) in all.iter_mut().zip(x.chunks_exact(2)) { *a += (c[0] + c[1]) * 0.5; }
            }
            clean.run(id, x);
            if !clean.robot(id) && !clean.music.contains(id) { if let Some(c) = clean.bright.get_mut(id) { c.run(x); } }
            if clean.even && !clean.robot(id) && !clean.is_bot(id) { let voice = !clean.music.contains(id); clean.level.entry(*id).or_default().run(x, voice); }
            // As loud as it will be behind both sliders.
            let by = vols.get(id).copied().unwrap_or(1.0) * gain.max(1.0); if by > 0.0 { clean.roof.entry(*id).or_default().run(x, crate::louder::Roof::TOP / by); }
            let l = (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt();
            let e = levels.entry(*id).or_insert(0.0);
            *e = e.max(l);
            let first = clean.first.contains(id);
            if clean.is_bot(id) { slide(x, bots); }
            else if l * vols.get(id).copied().unwrap_or(1.0) > 0.012 && !clean.music.contains(id) { talk = true; lead |= first; }
            if x.len() == FRAME * 2 && !clean.is_bot(id) {
                let v = if clean.hushed(id) { 0.0 } else { vols.get(id).copied().unwrap_or(1.0) }; spoke |= l * v > 0.004;
                for (a, c) in said.iter_mut().zip(x.chunks_exact(2)) { *a += (c[0] + c[1]) * 0.5 * v; }
                if !soft.contains(id) { talked |= l * v > 0.004; for (a, c) in aloud.iter_mut().zip(x.chunks_exact(2)) { *a += (c[0] + c[1]) * 0.5 * v; } }
                seats.place(id, x);
            }
            if !first { slide(x, rest); }
        });
        clean.ducks(talk); let on = !clean.first.is_empty(); clean.first_dip.step(on, lead);
        // Whoever has been silent for a minute is forgotten, unless what was learned is needed again.
        if undo { let (own, pick) = (&clean.own, &clean.undo_pick); clean.back.retain(|id, b| { b.0.rest(own, &all); b.1 = b.1.saturating_add(1); b.1 < 6000 || b.0.found() || pick.get(id) == Some(&true) }); }
        for id in gone { levels.remove(&id); clean.den.remove(&id); clean.music.remove(&id); clean.heard.remove(&id); }
        if deaf { out.fill(0.0); said = [0.0; FRAME]; aloud = said; }
        m.past.push(&said, spoke && !deaf); m.reel.push(&aloud, talked && !deaf);
        let (was, down) = (m.turn, m.fx.iter().any(|f| f.id == AGAIN)); m.turn = if down { (was + 0.1).min(1.0) } else { (was - 0.03).max(0.0) };
        if was > 0.0 || m.turn > 0.0 { let n = out.len() as f32; for (i, v) in out.iter_mut().enumerate() { *v *= 1.0 - 0.7 * (was + (m.turn - was) * i as f32 / n); } }
        for v in out.iter_mut() { *v *= gain; }
        for s in m.fx.iter_mut() {
            let n = (s.data.len() - s.local).min(out.len());
            // "~": the app's own sounds. They have their own volume and play even when the others are off.
            let own = s.id.starts_with('~');
            if !deaf || own { let k = s.vol * if own { 1.0 } else { fx_local }; for i in 0..n { out[i] += s.data[s.local + i] * k; } }
            s.local += n;
        }
        m.roof.run(out, crate::louder::Roof::TOP);
        {
            // The user's own voice is not in it, or the canceller would remove exactly that while they listen to themselves.
            let mut far = sh.far.lock().unwrap();
            if far.len() > 48000 { far.clear(); }
            far.extend(out.chunks_exact(2).map(|c| (soft_clip(c[0]) + soft_clip(c[1])) * 0.5));
        }
        if sh.monitor.load(Relaxed) {
            if m.monitor.len() > 9600 { let d = m.monitor.len() - 4800; m.monitor.drain(..d); }
            for c in out.chunks_exact_mut(2) { if let Some(v) = m.monitor.pop_front() { c[0] += v; c[1] += v; } }
        } else if !m.monitor.is_empty() { m.monitor.clear(); }
    }
    for v in out.iter_mut() { *v = soft_clip(*v); }
}

#[derive(Serialize, Clone)]
pub struct Dev { pub id: String, pub name: String }

pub fn devices(input: bool) -> Vec<Dev> {
    let h = cpal::default_host();
    let f = |d: cpal::Device| Some(Dev { id: d.id().ok()?.to_string(), name: d.description().ok()?.name().to_string() });
    if input { h.input_devices().map(|i| i.filter_map(f).collect()).unwrap_or_default() }
    else { h.output_devices().map(|i| i.filter_map(f).collect()).unwrap_or_default() }
}

/// Silence for a microphone that says nothing, piece by piece. The clock goes on while the computer sleeps: a whole night of it would fill the memory.
fn fill(fifo: &mut Vec<f32>, clock: &mut Instant, wait: Duration) {
    if clock.elapsed() > wait + Duration::from_millis(200) { *clock = Instant::now().checked_sub(wait).unwrap_or_else(Instant::now); fifo.extend([0f32; FRAME]); }
    while clock.elapsed() > wait { fifo.extend([0f32; FRAME]); *clock += Duration::from_millis(10); }
}

/// Id, name, whether it belongs to a headset, and whether it sounds like a telephone, as far as its rate tells.
pub(crate) fn microphones() -> Vec<(String, String, bool, bool)> {
    let f = |d: cpal::Device| { let n = d.description().ok()?; Some((d.id().ok()?.to_string(), n.name().to_string(), n.device_type() == cpal::DeviceType::Headset, d.default_input_config().is_ok_and(|c| c.sample_rate() <= 16000))) };
    cpal::default_host().input_devices().map(|i| i.filter_map(f).collect()).unwrap_or_default()
}

/// The one from the settings, if it is there now.
fn chosen(id: &Option<String>) -> Option<cpal::Device> { cpal::default_host().device_by_id(&id.as_ref()?.parse().ok()?) }
pub(crate) fn pick(id: &Option<String>, input: bool) -> Result<cpal::Device> {
    if let Some(d) = chosen(id) { return Ok(d); }
    let h = cpal::default_host();
    if input { h.default_input_device() } else { h.default_output_device() }.ok_or_else(|| anyhow!("no device"))
}

/// One channel of a microphone that has several. Mixing them makes laptop arrays hollow, and a one-sided microphone quiet.
struct Loudest { ch: usize, rate: f32, e: Vec<f32>, cur: usize, better: f32 }
impl Loudest {
    fn new(ch: usize, rate: u32) -> Self { Self { ch, rate: rate as f32, e: vec![0.0; ch], cur: 0, better: 0.0 } }
    fn take(&mut self, x: &[f32]) -> Vec<f32> {
        let n = x.len() / self.ch; if n == 0 { return vec![]; }
        let k = 1.0 - (-(n as f32) / self.rate / 0.3).exp();
        for c in 0..self.ch { let p = x.iter().skip(c).step_by(self.ch).map(|v| v * v).sum::<f32>() / n as f32; self.e[c] += (p - self.e[c]) * k; }
        let (old, best) = (self.cur, (0..self.ch).max_by(|a, b| self.e[*a].total_cmp(&self.e[*b])).unwrap_or(0));
        // 6 dB louder for half a second, and not just in silence.
        if self.e[best] > self.e[old] * 4.0 && self.e[best] > 1e-7 { self.better += n as f32 / self.rate; if self.better > 0.5 { self.cur = best; self.better = 0.0; } } else { self.better = 0.0; }
        x.chunks_exact(self.ch).enumerate().map(|(i, f)| if old == self.cur { f[old] } else { let t = i as f32 / n as f32; f[old] * (1.0 - t) + f[self.cur] * t }).collect()
    }
}

fn open_in<T: SizedSample + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, tx: SyncSender<Vec<f32>>, bad: Arc<AtomicBool>, sh: Arc<Shared>, got: Arc<AtomicU32>) -> Result<cpal::Stream>
where f32: FromSample<T> {
    let ch = c.channels as usize;
    let mut rs = Resampler::new(c.sample_rate, 48000, 1);
    let mut one = Loudest::new(ch, c.sample_rate);
    // Room for 100 ms, in case this thread has to wait. Sound still comes as often as before.
    let mut c = c; if cfg!(windows) { c.buffer_size = cpal::BufferSize::Fixed(c.sample_rate / 10); }
    let s2 = sh.clone();
    let s = d.build_input_stream(c, move |x: &[T], _| {
        got.fetch_add(1, Relaxed);
        let all: Vec<f32> = x.iter().map(|v| f32::from_sample_(*v)).collect();
        let mono = one.take(&all);
        let top = mono.iter().fold(0f32, |m, v| m.max(v.abs()));
        sh.top.fetch_max(top.to_bits(), Relaxed); sh.raw_peak.fetch_max(top.to_bits(), Relaxed); // positive floats sort like their bits
        if top >= 0.99 { sh.clip.fetch_add(mono.iter().filter(|v| v.abs() >= 0.99).count() as u32, Relaxed); }
        let mut o = Vec::with_capacity(mono.len() * 2);
        rs.push(&mono, &mut o);
        let _ = tx.try_send(o);
    }, move |e| { if e.kind() == cpal::ErrorKind::Xrun { s2.lost.fetch_add(1, Relaxed); } else { on_err(e, &bad, &s2) } }, Some(Duration::from_secs(5)))?;
    s.play()?;
    Ok(s)
}

fn open_out<T: SizedSample + FromSample<f32> + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, sh: Arc<Shared>, bad: Arc<AtomicBool>) -> Result<cpal::Stream> {
    let ch = c.channels as usize;
    let mut rs = Resampler::new(48000, c.sample_rate, 2);
    let s2 = sh.clone();
    let mut q: Vec<f32> = Vec::new();
    let mut block = [0f32; FRAME * 2];
    let (mut gain, mut fxl, mut ver) = (1.0, 0.6, 0);
    let s = d.build_output_stream(c, move |out: &mut [T], _| {
        let v = sh.cfg_ver.load(Relaxed);
        if v != ver { if let Ok(c) = sh.cfg.try_lock() { gain = crate::louder::lift(c.out_gain); fxl = c.fx_local; ver = v; } }
        let frames = out.len() / ch;
        while q.len() < frames * 2 { mix_block(&sh, &mut block, gain, fxl); rs.push(&block, &mut q); }
        for (i, f) in out.chunks_exact_mut(ch).enumerate() {
            let (l, r) = (q[i * 2], q[i * 2 + 1]);
            if ch == 1 { f[0] = T::from_sample_((l + r) * 0.5); }
            else { for (c, s) in f.iter_mut().enumerate() { *s = T::from_sample_(match c { 0 => l, 1 => r, _ => 0.0 }); } }
        }
        q.drain(..frames * 2);
    }, move |e| on_err(e, &bad, &s2), Some(Duration::from_secs(5)))?;
    s.play()?;
    Ok(s)
}

/// Windows hands over a voice that is louder than full scale in one piece, but everything after it cuts such peaks off flat, which sounds
/// covered and scratchy. So the voice is turned down before; it comes back slowly, or its loudness would pump.
pub struct Under { g: f32, /** Pieces since it first became too loud, and whether that came back: a voice, and not a knock. */ age: u32, loud: bool }
impl Default for Under { fn default() -> Self { Self { g: 1.0, age: 0, loud: false } } }
impl Under {
    const TOP: f32 = 0.9;
    pub fn run(&mut self, x: &mut [f32]) {
        let top = x.iter().fold(0f32, |m, v| m.max(v.abs())); let was = self.g; self.age = self.age.saturating_add(1);
        if top * was > Self::TOP && was >= 1.0 { (self.age, self.loud) = (0, false); }
        if top > Self::TOP && self.age > 15 { self.loud = true; }
        if top * was > Self::TOP {
            self.g = Self::TOP / top;
            // Down until the first sample that is too loud, so nothing is cut and nothing clicks.
            let at = x.iter().position(|v| v.abs() * was > Self::TOP).unwrap_or(0).max(1) as f32;
            for (i, v) in x.iter_mut().enumerate() { *v *= was + (self.g - was) * (i as f32 / at).min(1.0); }
        } else {
            // 1 dB in 5 seconds; after a mere knock within a second.
            self.g = (was * if !self.loud && self.age > 100 { 1.035 } else { 1.00023 }).min(1.0); let n = x.len().max(1) as f32; if was < 1.0 { for (i, v) in x.iter_mut().enumerate() { *v *= was + (self.g - was) * i as f32 / n; } }
        }
    }
}

/// Which device it is explains a lot: a Bluetooth headset in telephone mode, a laptop microphone, eight channels.
fn tell(what: &str, d: &cpal::Device, c: &cpal::SupportedStreamConfig) { tracing::warn!("{what}: {} at {} Hz, {} channels, {}", d.description().map(|d| d.name().to_string()).unwrap_or_default(), c.sample_rate(), c.channels(), c.sample_format()); }

/// Next number for `route`.
fn rerouted(sh: &Shared, headphones: bool) { let r = sh.route.load(Relaxed); sh.route.store((r | 1) + 1 + headphones as u32, Relaxed); }

fn on_err(e: cpal::Error, bad: &AtomicBool, sh: &Shared) {
    if e.kind() == cpal::ErrorKind::DeviceChanged { rerouted(sh, false); }
    tracing::warn!("audio stream: {e}");
    // Glitches and re-routes heal on their own; anything else reopens the device.
    if !matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied) { bad.store(true, Relaxed); }
}

fn start_in(d: &cpal::Device, tx: &SyncSender<Vec<f32>>, bad: &Arc<AtomicBool>, sh: &Arc<Shared>, got: &Arc<AtomicU32>) -> Result<cpal::Stream> {
    let c = d.default_input_config()?; tell("mic", d, &c);
    let s = match c.sample_format() {
        SampleFormat::F32 => open_in::<f32>(d, c.config(), tx.clone(), bad.clone(), sh.clone(), got.clone()),
        SampleFormat::I16 => open_in::<i16>(d, c.config(), tx.clone(), bad.clone(), sh.clone(), got.clone()),
        SampleFormat::I32 => open_in::<i32>(d, c.config(), tx.clone(), bad.clone(), sh.clone(), got.clone()),
        f => Err(anyhow!("format {f}")) }?;
    { let mut m = sh.mic.lock().unwrap(); m.0 += 1; m.1 = d.id().map(|i| i.to_string()).unwrap_or_default(); } Ok(s)
}
/// The stream, and whether it plays into headphones.
fn start_out(d: &cpal::Device, bad: &Arc<AtomicBool>, sh: &Arc<Shared>) -> Result<(cpal::Stream, bool)> {
    let ears = d.description().is_ok_and(|d| matches!(d.device_type(), cpal::DeviceType::Headphones | cpal::DeviceType::Headset)); let c = d.default_output_config()?; tell("speaker", d, &c);
    let s = match c.sample_format() {
        SampleFormat::F32 => open_out::<f32>(d, c.config(), sh.clone(), bad.clone())?,
        SampleFormat::I16 => open_out::<i16>(d, c.config(), sh.clone(), bad.clone())?,
        SampleFormat::I32 => open_out::<i32>(d, c.config(), sh.clone(), bad.clone())?,
        f => return Err(anyhow!("format {f}")) };
    if let Ok(i) = d.id() { crate::mic::undimmed(&i.to_string()); } Ok((s, ears))
}

/// Tells when an open microphone has delivered nothing for about six seconds: nobody else watches that. Counted in looks and not by the clock,
/// which goes on while the computer sleeps. After three times in vain it is left alone, until it has worked for half a minute.
#[derive(Default)]
struct Watch { seen: u32, still: u32, well: u32, tries: u32 }
impl Watch {
    fn dead(&mut self, got: u32) -> bool {
        if got != self.seen { self.seen = got; self.still = 0; self.well += 1; if self.well > 200 { self.tries = 0; } return false; }
        self.still += 1; if self.still < 40 || self.tries >= 3 { return false; }
        self.still = 0; self.well = 0; self.tries += 1; true
    }
}

/// Owns the streams; reopens them when settings change or a device disappears. While the chosen one is away the default of Windows stands in.
pub fn device_thread(sh: Arc<Shared>, tx: SyncSender<Vec<f32>>) {
    let (mut si, mut so): (Option<cpal::Stream>, Option<cpal::Stream>) = (None, None);
    let (mut wi, mut wo) = (None, None);
    let (bi, bo) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let mut next_try = Instant::now();
    // Whether another one stands in for the chosen microphone or speaker, and when to look for that again.
    let (mut fi, mut fo, mut look) = (false, false, Instant::now());
    let (mut ni, mut no) = (None, None); let name = |d: &cpal::Device| d.description().ok().map(|d| d.name().to_string());
    let (got, mut watch) = (Arc::new(AtomicU32::new(0)), Watch::default());
    // A missing device is tried every two seconds; the log needs to hear about it once.
    let (mut li, mut lo) = (String::new(), String::new());
    let say = |last: &mut String, now: String| if *last != now { tracing::warn!("{now}"); *last = now; };
    loop {
        let (ci, co) = { let c = sh.cfg.lock().unwrap(); (c.input.clone(), c.output.clone()) };
        if wi != Some(ci.clone()) || bi.swap(false, Relaxed) { si = None; wi = Some(ci.clone()); next_try = Instant::now(); }
        if wo != Some(co.clone()) || bo.swap(false, Relaxed) { so = None; wo = Some(co.clone()); next_try = Instant::now(); }
        if (si.is_none() || so.is_none()) && Instant::now() >= next_try {
            next_try = Instant::now() + Duration::from_secs(2);
            if si.is_none() {
                let own = chosen(&ci); fi = ci.is_some() && own.is_none();
                si = own.map_or_else(|| pick(&None, true), Ok).and_then(|d| { ni = name(&d); start_in(&d, &tx, &bi, &sh, &got) }).map_err(|e| say(&mut li, format!("mic: {e:#}"))).ok();
                if si.is_some() { rerouted(&sh, sh.route.load(Relaxed) & 1 == 1); say(&mut li, if fi { "mic: the chosen one is not there, the default is open" } else { "mic: open" }.into()); }
            }
            if so.is_none() {
                let own = chosen(&co); fo = co.is_some() && own.is_none();
                so = own.map_or_else(|| pick(&None, false), Ok).and_then(|d| { no = name(&d); start_out(&d, &bo, &sh) }).map_err(|e| say(&mut lo, format!("speaker: {e:#}"))).ok()
                    .map(|(s, ears)| { rerouted(&sh, ears); say(&mut lo, if fo { "speaker: the chosen one is not there, the default is open" } else { "speaker: open" }.into()); s });
            }
        }
        // The chosen one is back. It is opened before the other is let go: a Bluetooth headset is listed before it is ready.
        if ((fi && si.is_some()) || (fo && so.is_some())) && look.elapsed() > Duration::from_millis(2500) {
            look = Instant::now();
            if let Some(d) = chosen(&ci).filter(|_| fi && si.is_some()) { match start_in(&d, &tx, &bi, &sh, &got) {
                Ok(s) => { si = Some(s); fi = false; rerouted(&sh, sh.route.load(Relaxed) & 1 == 1); say(&mut li, "mic: the chosen one is back".into()); }
                Err(e) => say(&mut li, format!("mic: the chosen one is back, but {e:#}")) } }
            if let Some(d) = chosen(&co).filter(|_| fo && so.is_some()) { match start_out(&d, &bo, &sh) {
                Ok((s, ears)) => { so = Some(s); fo = false; rerouted(&sh, ears); say(&mut lo, "speaker: the chosen one is back".into()); }
                Err(e) => say(&mut lo, format!("speaker: the chosen one is back, but {e:#}")) } }
        }
        if si.is_some() && watch.dead(got.load(Relaxed)) { tracing::warn!("mic: open, but nothing comes; again"); si = None; next_try = Instant::now(); }
        sh.stands([ni.clone().filter(|_| fi && si.is_some()), no.clone().filter(|_| fo && so.is_some())]);
        sh.in_ok.store(si.is_some(), Relaxed);
        sh.out_ok.store(so.is_some(), Relaxed);
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Rng(u32);
    impl Rng { fn n(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0 } }
    /// Speech-shaped signal: pitched pulses through two moving resonances, in syllables.
    fn voice(secs: usize, seed: u32) -> Vec<f32> {
        let mut r = Rng(seed); let (mut ph, mut a, mut b) = (0f32, [0f32; 2], [0f32; 2]);
        (0..secs * 48000).map(|i| {
            let t = i as f32 / 48000.0;
            let f0 = 130.0 + 25.0 * (t * 2.1 + seed as f32).sin();
            ph += f0 / 48000.0; let p = if ph >= 1.0 { ph -= 1.0; 1.0 } else { 0.0 } + r.n() * 0.01;
            let mut res = |s: &mut [f32; 2], f: f32, x: f32| { let q = 0.985f32; let c = 2.0 * q * (std::f32::consts::TAU * f / 48000.0).cos(); let y = x + c * s[0] - q * q * s[1]; s[1] = s[0]; s[0] = y; y };
            let y = res(&mut a, 500.0 + 250.0 * (t * 3.3).sin(), p) + 0.6 * res(&mut b, 1500.0 + 500.0 * (t * 2.3).sin(), p);
            let env = ((t * 4.0 * std::f32::consts::PI).sin().max(0.0)).sqrt();
            y * env * 0.06
        }).collect()
    }
    #[test]
    fn a_stand_in_is_told_once() {
        let sh = Shared::new(Default::default()); let got = Arc::new(Mutex::new(vec![])); let g = got.clone(); let _ = sh.emit.set(Arc::new(move |n: &str, v| g.lock().unwrap().push((n.to_string(), v))));
        for n in [None, Some("Speakers"), Some("Speakers"), None] { sh.stands([None, n.map(Into::into)]); }
        assert_eq!(*got.lock().unwrap(), [("device".to_string(), json!({ "input": null, "output": "Speakers" })), ("device".into(), json!({ "input": null, "output": null }))]);
    }
    #[test]
    fn a_quieter_microphone_is_still_me() {
        let x = voice(26, 3); let vad = |f: &[f32]| (rms_db(f) > -50.0) as u32 as f32;
        let mut e = Enrol::default(); let mut me = x.chunks_exact(FRAME).cycle().find_map(|f| e.push(f, rms_db(f), vad(f))).unwrap(); (me.dev, me.gain) = ("a".into(), 1.0); me.thr -= 0.05; // only the loudness counts here
        let far = |g: &mut Gate, k: f32| x[..48000 * 6].chunks_exact(FRAME).filter(|f| { let y: Vec<f32> = f.iter().map(|v| v * k).collect(); g.push(&me, &y, rms_db(&y), vad(f)) == Who::Other }).count();
        let mut g = Gate::new(); g.moved(me.level("a", 1.0)); assert!(far(&mut g, 1.0) < 30); assert!(far(&mut g, 0.056) > 300, "a far voice stays out");
        // 25 dB less from another microphone, and the same from the slider.
        let mut g = Gate::new(); g.moved(me.level("b", 1.0)); let n = far(&mut g, 0.056); assert!(n < 30, "{n}");
        // Found that way, it keeps far voices out again.
        let mut g = Gate::new(); assert!(far(&mut g, 0.5) < 30); assert!(far(&mut g, 0.035) > 300);
        let mut g = Gate::new(); g.moved(me.level("a", 1.0)); g.louder(louder(1.0, 0.056)); let n = far(&mut g, 0.056); assert!(n < 30, "{n}"); assert!((me.level("a", 0.1).unwrap() - me.db + 20.0).abs() < 0.01);
    }
    #[test]
    fn a_night_asleep_is_not_made_up_for() {
        let (mut f, wait) = (vec![], Duration::from_millis(60)); let ago = |ms| Instant::now().checked_sub(Duration::from_millis(ms)).unwrap();
        let mut c = ago(20_000); fill(&mut f, &mut c, wait); assert!((1..5).contains(&(f.len() / FRAME)), "{}", f.len()); assert!(c.elapsed() <= wait + Duration::from_millis(10));
        // Late by a little is made up for in full.
        f.clear(); let mut c = ago(155); fill(&mut f, &mut c, wait); assert!((10..13).contains(&(f.len() / FRAME)), "{}", f.len());
    }
    #[test]
    fn a_dead_microphone_is_reopened_but_not_for_ever() {
        let mut w = Watch::default(); let mut n = 0; for _ in 0..1000 { n += w.dead(0) as u32; } assert_eq!(n, 3);
        for i in 1..300 { assert!(!w.dead(i)); } n = 0; for _ in 0..1000 { n += w.dead(299) as u32; } assert_eq!(n, 3);
    }
    fn cfg(noise: &str, echo: bool) -> AudioCfg { AudioCfg { noise: noise.into(), echo, agc: false, ..Default::default() } }
    fn run(c: &mut Cleaner, far: &[f32], near: &[f32]) -> Vec<f32> {
        let mut o = vec![];
        for (f, n) in far.chunks_exact(FRAME).zip(near.chunks_exact(FRAME)) { c.far(f); let mut x: [f32; FRAME] = n.try_into().unwrap(); c.near(&mut x); o.extend(x); }
        o
    }
    #[test]
    fn echo_is_removed() {
        let far = voice(10, 7);
        let d = 48 * 60; // 60 ms through the room
        let near: Vec<f32> = (0..far.len()).map(|i| if i > d + 500 { far[i - d] * 0.5 + far[i - d - 500] * 0.2 } else { 0.0 }).collect();
        let out = run(&mut Cleaner::new(&cfg("off", true)), &far, &near);
        let t = 48000 * 5;
        let cut = rms_db(&near[t..]) - rms_db(&out[t..]);
        println!("echo reduced by {cut:.1} dB"); assert!(cut > 20.0, "{cut}");
    }
    #[test]
    fn a_headset_keeps_the_voice_untouched() {
        // Others talk all the time, none of it reaches the microphone: the same as without the canceller.
        let (mut r, mut near) = (Rng(5), voice(30, 3)); near.iter_mut().enumerate().for_each(|(i, v)| if i / 48000 % 5 > 2 { *v *= 1e-3; }); // the made-up voices share their rhythm, so the others are noise
        let far: Vec<f32> = (0..near.len()).map(|i| r.n() * 0.2 * (i as f32 / 11000.0).sin().abs()).collect();
        let (mut c, mut plain) = (Cleaner::new(&cfg("off", true)), Cleaner::new(&cfg("off", false)));
        let (a, b) = (run(&mut c, &far, &near), run(&mut plain, &far, &near));
        assert!(!c.echo());
        let t = 48000 * 27; let d: Vec<f32> = a[t + LATE..].iter().zip(&b[t..]).map(|(a, b)| a - b).collect();
        assert!(rms_db(&d) < rms_db(&b[t..]) - 40.0, "{}", rms_db(&d) - rms_db(&b[t..]));
    }
    #[test]
    fn a_quiet_echo_is_noticed_while_i_talk() {
        let (far, own) = (voice(10, 7), voice(10, 3)); let d = 48 * 90;
        let near: Vec<f32> = (0..far.len()).map(|i| own[i] * 0.5 + if i > d { far[i - d] * 0.1 } else { 0.0 }).collect();
        let mut c = Cleaner::new(&cfg("off", true)); let _ = run(&mut c, &far, &near); assert!(c.echo());
    }
    #[test]
    fn others_do_not_come_back_while_i_am_silent() {
        // A quiet microphone in front of loudspeakers, everything on, as the user has it.
        let far = voice(12, 7); let mut r = Rng(4); let d = 48 * 80;
        let near: Vec<f32> = (0..far.len()).map(|i| r.n() * 1e-4 + if i > d { far[i - d] * 0.01 + if i > d + 900 { far[i - d - 900] * 0.004 } else { 0.0 } } else { 0.0 }).collect();
        let mut c = Cleaner::new(&AudioCfg::default()); let o = run(&mut c, &far, &near);
        let mut bare = Cleaner::new(&AudioCfg { echo: false, ..Default::default() }); let b = run(&mut bare, &far, &near);
        println!("echo sent {:.0} dB, without removal {:.0} dB", rms_db(&o[96000..]), rms_db(&b[96000..]));
        assert!(rms_db(&o[96000..]) < rms_db(&b[96000..]) - 20.0);
    }
    #[test]
    fn told_of_an_echo_it_comes_back() {
        // No echo that could be heard here, so the canceller stepped aside; the other side knows better.
        let (mut r, mut near) = (Rng(5), voice(30, 3)); near.iter_mut().enumerate().for_each(|(i, v)| if i / 48000 % 5 > 2 { *v *= 1e-3; });
        let far: Vec<f32> = (0..near.len()).map(|i| r.n() * 0.2 * (i as f32 / 11000.0).sin().abs()).collect();
        let mut c = Cleaner::new(&cfg("off", true)); let _ = run(&mut c, &far, &near); assert!(!c.echo());
        c.told(); let _ = run(&mut c, &far[..96000], &near[..96000]); assert!(c.echo());
        for _ in 0..4 { let _ = run(&mut c, &far, &near); } assert!(!c.echo()); c.told(); assert!(c.watch.near(&[0.0; FRAME]));
        for _ in 0..9 { c.watch.headphones(); c.told(); } assert!(!c.watch.near(&[0.0; FRAME]), "not without end");
    }
    #[test]
    fn a_voice_is_made_clear_until_it_is_switched_off() {
        let mut k = Clean::default(); let a = ClientId(1); k.brighten(a, true); k.brighten(a, true); assert_eq!(k.bright.len(), 1); k.brighten(a, false); assert!(k.bright.is_empty());
        k.brighten(a, true); k.forget(&a); assert!(k.bright.is_empty());
    }
    #[test]
    fn a_voice_above_full_scale_is_turned_down_and_not_cut() {
        let tone = |a: f32| -> Vec<f32> { (0..48000).map(|i| (i as f32 * 0.05).sin() * a).collect() }; let run = |x: &mut [f32]| { let mut u = Under::default(); for c in x.chunks_exact_mut(FRAME) { u.run(c); } };
        let (mut loud, mut soft) = (tone(1.8), tone(0.5)); run(&mut loud); run(&mut soft); assert_eq!(soft, tone(0.5));
        assert!(loud.iter().all(|v| v.abs() <= 0.901)); assert!(loud.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1));
        // Still a plain tone: nothing but its loudness is different.
        let (l, t) = (&loud[4800..], &tone(1.8)[4800..]); let k = l.iter().zip(t).map(|(a, b)| a * b).sum::<f32>() / t.iter().map(|b| b * b).sum::<f32>();
        assert!(l.iter().zip(t).all(|(a, b)| (a - b * k).abs() < 0.02), "{k}");
    }
    #[test]
    fn a_knock_is_soon_over_and_a_loud_voice_stays_down() {
        let go = |every: usize| { let mut u = Under::default(); for k in 0..600 { let mut x = [0.1f32; FRAME]; if k == 20 || k > 20 && k % every == 0 { x[100] = 2.0; } u.run(&mut x); } u.g };
        assert_eq!(go(10000), 1.0); assert!(go(50) < 0.5);
    }
    #[test]
    fn only_what_nobody_cleaned_is_cleaned() {
        let (a, b, c) = (ClientId(1), ClientId(2), ClientId(3)); let mut k = Clean { on: true, undo: true, ..Default::default() };
        k.vox = [b, c].into(); k.raw = [c].into();
        assert_eq!([a, b, c].map(|i| k.wants(&i)), [true, false, true]);
        k.pick = [(a, false), (b, true)].into(); assert_eq!([a, b, c].map(|i| k.wants(&i)), [false, true, true]);
        k.undo_echo(a, Some(false)); k.packet(c, true, false); assert_eq!([a, b, c].map(|i| k.undoes(&i)), [false, true, false]);
        k.undo = false; k.undo_echo(a, None); assert!(!k.listens()); k.undo_echo(c, Some(true)); assert!(k.listens() && k.undoes(&c) && !k.undoes(&a));
    }
    #[test]
    fn the_music_of_a_bot_stays_as_it_was_sent() {
        // One of ours, known from what it says about itself, and somebody else's, known from what it sends. Everything is switched on for both.
        let (ours, other) = (ClientId(1), ClientId(2)); let mut k = Clean { on: true, undo: true, ours: [ours].into(), ..Default::default() }; k.packet(other, true, false);
        for id in [ours, other] {
            k.pick.insert(id, true); k.undo_echo(id, Some(true)); assert!(!k.wants(&id) && !k.undoes(&id));
            let sent: Vec<f32> = (0..FRAME * 2).map(|i| (i as f32 * 0.1).sin() * 0.3).collect(); let mut x = sent.clone(); k.run(&id, &mut x); assert_eq!(x, sent);
        }
        // Between two songs nothing changes either.
        k.music.clear(); k.heard.clear(); assert!([ours, other].iter().all(|i| !k.wants(i) && !k.undoes(i)));
        k.forget(&ours); assert!(k.ours.is_empty());
    }
    #[test]
    fn music_makes_room_for_a_voice() {
        let mut k = Clean { duck: true, ..Default::default() }; let mut run = |k: &mut Clean, talk, n| { for _ in 0..n { k.ducks(talk); } k.music_dip.low.1 };
        assert_eq!(run(&mut k, true, 3), 0.0); // a click is not a voice
        assert_eq!(run(&mut k, false, 20), 0.0); assert_eq!(run(&mut k, true, 25), 1.0); assert_eq!(run(&mut k, false, 90), 1.0); assert_eq!(run(&mut k, false, 120), 0.0);
        k.duck = false; assert_eq!(run(&mut k, true, 50), 0.0);
        let (a, b) = (ClientId(1), ClientId(2)); k.vox = [b].into(); k.packet(a, true, false); k.packet(b, true, false); assert!(k.is_bot(&a) && !k.is_bot(&b));
    }
    #[test]
    fn a_priority_speaker_lowers_the_others() {
        let mut d = Dip::default(); assert_eq!(d.gain(0.1), (1.0, 1.0)); for _ in 0..40 { d.step(true, true); } let (a, b) = d.gain(0.1); assert!((a - 0.1).abs() < 1e-5 && (b - 0.1).abs() < 1e-5);
        let mut x = vec![1f32; 20]; slide(&mut x, (1.0, 0.1)); assert!(x[0] == 1.0 && x[19] > 0.1 && x[19] < 0.2); for _ in 0..300 { d.step(true, false); } assert_eq!(d.gain(0.1), (1.0, 1.0));
        for _ in 0..40 { d.step(false, true); } assert_eq!(d.gain(0.1), (1.0, 1.0));
    }
    #[test]
    fn a_one_sided_microphone_is_not_halved() {
        let v = voice(3, 5); let x: Vec<f32> = v.iter().flat_map(|s| [s * 0.01, *s]).collect(); let mut l = Loudest::new(2, 48000); let mut o = vec![];
        for c in x.chunks(960) { o.extend(l.take(c)); }
        assert_eq!(o.len(), v.len()); assert!((rms_db(&o[96000..]) - rms_db(&v[96000..])).abs() < 0.1);
    }
    #[test]
    fn noise_is_removed_and_voice_survives() {
        let mut r = Rng(99); let mut lp = 0.0;
        let fan: Vec<f32> = (0..48000 * 8).map(|_| { lp += (r.n() - lp) * 0.12; lp * 0.09 }).collect();
        let quiet = vec![0f32; fan.len()];
        for (mode, min) in [("normal", 10.0), ("strong", 20.0)] {
            let out = run(&mut Cleaner::new(&cfg(mode, false)), &quiet, &fan);
            let cut = rms_db(&fan[48000 * 4..]) - rms_db(&out[48000 * 4..]);
            println!("{mode}: fan noise reduced by {cut:.1} dB"); assert!(cut > min, "{mode} {cut}");
            let v = voice(8, 3);
            let mixed: Vec<f32> = v.iter().zip(&fan).map(|(a, b)| a + b).collect();
            let o = run(&mut Cleaner::new(&cfg(mode, false)), &quiet, &mixed);
            let loss = rms_db(&v[48000 * 4..]) - rms_db(&o[48000 * 4..]);
            println!("{mode}: voice level change {:.1} dB", -loss); assert!(loss < 6.0, "{mode} voice loss {loss}");
        }
    }
    #[test]
    fn mic_to_ear() {
        use tsproto_packets::packets::{Direction, InAudioBuf};
        let sh = Shared::new(AudioCfg { mode: "open".into(), noise: "off".into(), echo: false, agc: false, ..Default::default() });
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let (otx, mut orx) = mpsc::channel(4096);
        *sh.sink.lock().unwrap() = Some(otx);
        let h = { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)) };
        let v = voice(3, 5);
        for c in v.chunks(441) { tx.send(c.to_vec()).unwrap(); }
        std::thread::sleep(Duration::from_millis(30));
        sh.muted.store(true, Relaxed);
        for _ in 0..6 { tx.send(vec![0.5; FRAME]).unwrap(); }
        drop(tx); h.join().unwrap();
        let mut pk = vec![]; while let Ok(p) = orx.try_recv() { pk.push(p); }
        assert!((148..=153).contains(&pk.len()), "{} packets", pk.len());
        // Server would relay these with a sender id; do the same and play them.
        let ear = Shared::new(Default::default());
        let mut heard = vec![]; let mut largest = 0;
        for (i, p) in pk.iter().enumerate() {
            let c = InAudioBuf::try_new(Direction::C2S, p.clone().into_vec()).unwrap();
            let AudioData::C2S { codec, data, .. } = *c.data().data() else { panic!() };
            largest = largest.max(data.len());
            if i + 1 == pk.len() { assert!(data.is_empty(), "stream must end with an empty packet"); }
            let s = OutAudio::new(&AudioData::S2C { id: i as u16, from: 5, codec, data });
            ear.mix.lock().unwrap().handler.handle_packet(ClientId(5), InAudioBuf::try_new(Direction::S2C, s.into_vec()).unwrap()).unwrap();
            for _ in 0..2 { let mut b = [0f32; FRAME * 2]; mix_block(&ear, &mut b, 1.0, 1.0); heard.extend(b); }
        }
        let (a, b) = (rms_db(&v), rms_db(&heard));
        println!("{} packets, largest {largest} bytes, spoken {a:.1} dB, heard {b:.1} dB", pk.len());
        assert!((a - b).abs() < 2.0 && largest < 480);
    }
    /// Speech after silence must arrive with its soft first and last sounds.
    #[test]
    fn gate_keeps_the_edges() {
        use tsproto_packets::packets::{Direction, InAudioBuf};
        let sh = Shared::new(AudioCfg { echo: false, agc: false, ..Default::default() });
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let (otx, mut orx) = mpsc::channel(4096);
        *sh.sink.lock().unwrap() = Some(otx);
        let h = { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)) };
        // 2 s of near silence, 2 s of speech that fades in and out, 2 s of near silence.
        let mut r = Rng(9);
        let mut v: Vec<f32> = (0..96000).map(|_| r.n() * 1e-4).collect();
        let n = 96000; let sp = voice(2, 5);
        v.extend(sp.iter().enumerate().map(|(i, x)| x * (i.min(n - i) as f32 / 9600.0).min(1.0)));
        v.extend((0..96000).map(|_| r.n() * 1e-4));
        for c in v.chunks(480) { tx.send(c.to_vec()).unwrap(); }
        drop(tx); h.join().unwrap();
        let mut dec = audiopus::coder::Decoder::new(SampleRate::Hz48000, Channels::Mono).unwrap();
        let mut out = vec![];
        while let Ok(p) = orx.try_recv() {
            let c = InAudioBuf::try_new(Direction::C2S, p.into_vec()).unwrap();
            let AudioData::C2S { data, .. } = *c.data().data() else { panic!() };
            if data.is_empty() { continue; }
            let mut b = [0f32; 960]; dec.decode_float(Some(data.try_into().unwrap()), (&mut b[..]).try_into().unwrap(), false).unwrap(); out.extend(b);
        }
        let e = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        // The same speech, cleaned but never gated.
        let mut cl = Cleaner::new(&AudioCfg { echo: false, agc: false, ..Default::default() });
        let mut all = vec![]; for c in v.chunks_exact(FRAME) { let mut x: [f32; FRAME] = c.try_into().unwrap(); cl.near(&mut x); all.extend(x); }
        let kept = e(&out) / e(&all);
        // Loudness of the first audible 100 ms, against where the speech really starts.
        let first = |x: &[f32]| x.chunks(480).position(|c| rms_db(c) > -60.0).unwrap();
        let (lead, len) = (first(&out), out.len() as f32 / 48000.0);
        println!("sent {len:.2} s, energy kept {kept:.3}, quiet lead {lead} frames");
        assert!(kept > 0.9 && lead > 0 && (2.2..3.2).contains(&len));
    }
    #[test]
    fn noise_from_others_is_removed_but_music_is_not() {
        let noisy = |c: &mut Clean| { let mut r = Rng(3); let mut e = 0.0; for k in 0..300 { let mut x = [0f32; FRAME * 2]; for s in x.chunks_exact_mut(2) { s[0] = r.n() * 0.02; s[1] = s[0]; } c.run(&ClientId(1), &mut x); if k > 200 { e += x.iter().map(|v| v * v).sum::<f32>(); } } e };
        let raw = noisy(&mut Clean::default());
        println!("noise from others: {:.1} dB", 10.0 * (noisy(&mut Clean { on: true, ..Default::default() }) / raw).log10());
        assert!(noisy(&mut Clean { on: true, ..Default::default() }) < raw * 0.1);
        assert_eq!(noisy(&mut Clean { on: true, music: [ClientId(1)].into(), ..Default::default() }), raw);
        assert_eq!(noisy(&mut Clean { on: true, vox: [ClientId(1)].into(), ..Default::default() }), raw);
        assert!(noisy(&mut Clean { pick: [(ClientId(1), true)].into(), vox: [ClientId(1)].into(), ..Default::default() }) < raw * 0.1);
    }
    #[test]
    fn speech_in_a_music_channel_is_not_a_bot() {
        let (a, vox) = (ClientId(1), ClientId(2)); let mut c = Clean { no_music: true, no_fx: true, plain: [a, vox].into(), vox: [vox].into(), ..Default::default() };
        c.packet(a, true, false); c.packet(vox, true, false); assert!(!c.hushed(&a) && c.hushed(&vox));
        // The end of a clip is still on its way to the ear when speech comes in.
        c.packet(vox, false, true); c.packet(vox, false, false); assert!(c.hushed(&vox));
        std::thread::sleep(Duration::from_millis(220)); c.packet(vox, false, false); assert!(!c.hushed(&vox));
        c.plain.clear(); c.packet(a, true, false); assert!(c.hushed(&a) && c.bots.contains(&a)); c.plain.insert(a); c.sure(); assert!(c.bots.is_empty());
    }
    #[test]
    fn music_and_soundboards_can_be_hushed() {
        let (bot, vox) = (ClientId(1), ClientId(2)); let c = |no_music, no_fx, music: &[ClientId]| { let c = Clean { no_music, no_fx, vox: [vox].into(), music: music.iter().copied().collect(), ..Default::default() }; (c.hushed(&bot), c.hushed(&vox)) };
        assert_eq!(c(true, true, &[]), (false, false)); assert_eq!(c(true, false, &[bot, vox]), (true, false)); assert_eq!(c(false, true, &[bot, vox]), (false, true));
        // One person's soundboard, not what the others play and not that person's voice.
        let mut c = Clean { board_off: [vox].into(), vox: [vox, ClientId(3)].into(), music: [vox, ClientId(3)].into(), ..Default::default() };
        assert!(c.hushed(&vox) && !c.hushed(&ClientId(3))); c.music.remove(&vox); assert!(!c.hushed(&vox));
    }
    #[test]
    fn soundboard_reaches_channel_without_a_mic() {
        let sh = Shared::new(Default::default());
        let (_tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(8);
        let (otx, mut orx) = mpsc::channel(4096);
        *sh.sink.lock().unwrap() = Some(otx);
        sh.mix.lock().unwrap().fx.push(Fx { id: "a".into(), data: Arc::new(crate::sounds::builtin("laser").unwrap()), local: 0, mic: 0, vol: 1.0 });
        { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)); }
        std::thread::sleep(Duration::from_millis(1200));
        let mut n = 0; while orx.try_recv().is_ok() { n += 1; }
        assert!((22..=26).contains(&n), "{n}");
        assert!(sh.mix.lock().unwrap().fx.is_empty());
    }
    #[test]
    fn a_whisper_stays_one() {
        use tsproto_packets::packets::PacketType;
        // What leaves the worker: whispered or not, to whom, and when, while the key goes down and up again.
        let run = |to: Whom| {
            let sh = Shared::new(AudioCfg { mode: "open".into(), noise: "off".into(), echo: false, agc: false, ..Default::default() }); *sh.to.lock().unwrap() = to;
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64); let (otx, mut orx) = mpsc::channel(4096); *sh.sink.lock().unwrap() = Some(otx);
            { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)); }
            let mut out = vec![];
            for n in 0..150 { if n == 50 || n == 100 { std::thread::sleep(Duration::from_millis(60)); sh.whisper.store(n == 50, Relaxed); } let _ = tx.send((0..FRAME).map(|i| ((n * FRAME + i) as f32 * 0.03).sin() * 0.3).collect()); std::thread::sleep(Duration::from_millis(3)); while let Ok(p) = orx.try_recv() { out.push((n, p)); } }
            std::thread::sleep(Duration::from_millis(100)); while let Ok(p) = orx.try_recv() { out.push((150, p)); }
            out.into_iter().map(|(n, p)| (n, p.header().packet_type() == PacketType::VoiceWhisper, p.content().to_vec())).collect::<Vec<_>>()
        };
        let o = run(Whom::new(vec![5, 300], vec![])); let kinds: Vec<bool> = o.iter().map(|p| p.1).collect(); let a = kinds.iter().position(|k| *k).unwrap(); let b = kinds.iter().rposition(|k| *k).unwrap();
        assert!(kinds[a..=b].iter().all(|k| *k) && (23..=26).contains(&(b - a)), "{kinds:?}");
        assert!(o[a..=b].iter().all(|p| p.2[3..9] == [0, 2, 0, 5, 1, 44])); // no channel, two people
        // Both ends are said, and the channel hears nothing right after it.
        assert_eq!((o[a - 1].2.len(), o[b].2.len()), (3, 9)); assert!(o.len() - b - 1 >= 7 && o.len() - b - 1 <= 16, "{}", o.len() - b - 1);
        // A whole channel, and one person beside it.
        let o = run(Whom::new(vec![5], vec![258])); assert!(o.iter().filter(|p| p.1).count() > 20 && o.iter().filter(|p| p.1).all(|p| p.2[3..15] == [1, 1, 0, 0, 0, 0, 0, 0, 1, 2, 0, 5]));
        // However many: the packet stays in one piece.
        let p = packet(&[0; 280], CodecType::OpusMusic, &Some(Whom::new((0..500).collect(), (0..500).collect()))).unwrap(); assert!(p.content().len() < 487, "{}", p.content().len());
        // Nobody chosen: nobody hears it.
        let o = run(Whom::default()); assert!(o.iter().all(|p| !p.1) && o.len() < 48, "{}", o.len());
    }
    #[test]
    fn a_whisper_reaches_only_whom_it_may() {
        let sh = Shared::new(AudioCfg::default()); let to = |sh: &Shared| { let t = sh.to.lock().unwrap(); (t.people.clone(), t.rooms.clone()) };
        sh.wish(vec![9, 5, 7], vec![4]); assert_eq!(to(&sh), (vec![], vec![]), "nobody is known to be here");
        sh.near(Some([5, 9, 3].into())); assert_eq!(to(&sh), (vec![5, 9], vec![]));
        sh.near(Some([3, 7].into())); assert_eq!(to(&sh), (vec![7], vec![])); // two went away, one came
        sh.near(None); assert_eq!(to(&sh), (vec![5, 7, 9], vec![4])); // an admin
        sh.near(Some([3, 7].into())); assert_eq!(to(&sh), (vec![7], vec![])); // no more
        sh.wish((0..500).collect(), vec![]); assert_eq!(to(&sh).0, [3, 7]); // the limit counts those who may hear it
        sh.near(Some(HashSet::new())); assert_eq!(to(&sh), (vec![], vec![]));
    }
    #[test]
    fn a_whisper_follows_the_people_and_not_the_sounds() {
        use tsproto_packets::packets::PacketType;
        let sh = Shared::new(AudioCfg { mode: "ptt".into(), noise: "off".into(), echo: false, agc: false, ..Default::default() }); *sh.to.lock().unwrap() = Whom::new(vec![5], vec![]); sh.whisper.store(true, Relaxed); sh.in_ok.store(true, Relaxed); // or silence stands in for the microphone while the test waits
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64); let (otx, mut orx) = mpsc::channel(4096); *sh.sink.lock().unwrap() = Some(otx);
        { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)); }
        let mut go = |n: usize| { for _ in 0..n { let _ = tx.send(vec![0.1; FRAME]); std::thread::sleep(Duration::from_millis(3)); } std::thread::sleep(Duration::from_millis(80)); let mut v = vec![]; while let Ok(p) = orx.try_recv() { v.push((p.header().packet_type() == PacketType::VoiceWhisper, p.content().to_vec())); } v };
        assert!(go(20).iter().all(|p| p.0 && p.1[5..7] == [0, 5]));
        *sh.to.lock().unwrap() = Whom::new(vec![9], vec![]); let v = go(20); assert!(v[0].1.len() == 7 && v[0].1[5..7] == [0, 5] && v.len() > 5 && v[1..].iter().all(|p| p.0 && p.1[5..7] == [0, 9]));
        // One more, and one less: a clip goes on for whoever stays, only the one who left is told of an end.
        sh.mix.lock().unwrap().fx.push(Fx { id: "b".into(), data: Arc::new(vec![0.2; 48000 * 4]), local: 0, mic: 0, vol: 1.0 }); go(5);
        *sh.to.lock().unwrap() = Whom::new(vec![9, 4], vec![]); let v = go(10); assert!(v.len() > 2 && v.iter().all(|p| p.0 && p.1.len() > 9 && p.1[3..9] == [0, 2, 0, 4, 0, 9]));
        *sh.to.lock().unwrap() = Whom::new(vec![9], vec![]); let v = go(10); assert!(v[0].1.len() == 7 && v[0].1[5..7] == [0, 4] && v[1..].iter().all(|p| p.1.len() > 7 && p.1[5..7] == [0, 9]));
        { let mut m = sh.mix.lock().unwrap(); assert!(m.fx.iter().any(|f| f.mic > 0 && f.mic < f.data.len())); m.fx.clear(); }
        // A clip begun in the whisper does not go on in the channel, and a talk key that is down does not take the pause away.
        sh.mix.lock().unwrap().fx.push(Fx { id: "a".into(), data: Arc::new(vec![0.2; 48000 * 4]), local: 0, mic: 0, vol: 1.0 }); go(10);
        sh.ptt.store(true, Relaxed); sh.whisper.store(false, Relaxed); let v = go(12); assert!(v.iter().all(|p| p.0), "{}", v.len());
        sh.ptt.store(false, Relaxed); assert!(go(40).iter().all(|p| p.0));
    }
}
