//! Looks at the microphone the way a friend would: is it too loud for Windows, is it switched off there, is there a better one plugged in?
//! What can be put right from here is put right on request, with the way back kept; the rest is said in plain words by the interface.
use crate::audio::{pick, Shared};
use cpal::traits::DeviceTrait;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;

/// How loud the loudest syllable should be, in dB below full scale.
const GOAL: f32 = -9.0;

/// Loudest sample in dB, how many were at the very top, and for how many frames somebody talked: keys or a fan are not a quiet voice. In six seconds of speech at least 219 frames were heard as such down to a peak of -48 dB, of keys and a fan about 56.
fn judge(peak: f32, clipped: u32, talk: u32) -> &'static str { if clipped > 20 || peak > -0.5 { "loud" } else if peak < -50.0 || talk < 100 { "none" } else if peak < -28.0 { "quiet" } else { "ok" } }

/// Now, least, most and step of a level in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knob { pub now: f32, pub min: f32, pub max: f32, pub step: f32 }
/// New values for the boosts and the level. What is too loud was cut off where the boost made it loud, so at least one step of it goes,
/// and the level gives back what was too much. A boost is never raised, it would bring the noise up.
fn plan(change: f32, boosts: &[Knob], level: Knob) -> (Vec<f32>, f32) {
    let mut left = change; let mut new: Vec<f32> = boosts.iter().map(|b| b.now).collect();
    if change < 0.0 {
        for (b, n) in boosts.iter().zip(&mut new) { let s = b.step.max(0.1); let k = ((-left).max(0.0) / s - 0.01).ceil().min(((b.now - b.min) / s + 0.01).floor()).max(0.0); *n -= k * s; left += k * s; }
    }
    (new, (level.now + left).clamp(level.min, level.max))
}

/// The microphone in the laptop. There is no sure sign of it, but Windows calls nearly all of them so.
fn inside(name: &str) -> bool { let n = name.to_lowercase(); n.contains("array") || n.contains("internal") }
fn phone(name: &str) -> bool { let n = name.to_lowercase(); n.contains("hands-free") || n.contains("hf audio") }
/// A microphone that is likely closer to the mouth than the one in the laptop.
fn closer(now: &str, all: &[(String, String, bool, bool)]) -> Option<usize> {
    if !inside(now) { return None; }
    all.iter().position(|(_, name, headset, tel)| {
        let n = name.to_lowercase(); let not = ["virtual", "cable", "mix", "voicemod", "steam", "line in", "webcam", "camera"].iter().any(|w| n.contains(w));
        name != now && !inside(name) && !phone(name) && !tel && !not && (*headset || ["headset", "headphone", "external", "usb", "earphone"].iter().any(|w| n.contains(w)))
    })
}

/// What was set in one microphone before the first change.
#[derive(Clone)]
pub struct Before { id: String, boosts: Vec<f32>, level: f32, muted: bool }
impl Before {
    /// After several changes the way back leads to the first one; only a microphone that was opened since stays open.
    /// Another microphone has a way back of its own.
    pub fn keep(self, all: &mut Vec<Before>) { match all.iter_mut().find(|f| f.id == self.id) { Some(f) => f.muted = self.muted, None => all.push(self) } }
}

type Mic = (cpal::Device, String);
fn chosen(want: &Option<String>) -> Option<Mic> { let d = pick(want, true).ok()?; let id = d.id().ok()?.id().to_string(); Some((d, id)) }
/// On a thread of its own, because of what COM remembers about threads.
/// Windows turns every other program down while one of them has a call open. Ours is a call itself and asks to be left alone.
pub fn undimmed(id: &str) { let id = id.strip_prefix("wasapi:").unwrap_or(id).to_string(); std::thread::spawn(move || if let Err(e) = windows::undimmed(&id) { tracing::warn!("calls: Windows may turn us down during other calls: {e}"); }); }
fn aside<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> { std::thread::spawn(f).join().ok() }
/// What would be set for this finding.
fn wanted(state: &str, peak: f32, w: &Look) -> (Vec<f32>, f32) {
    let now = || w.boosts.iter().map(|b| b.now).collect();
    match state {
        "muted" => (now(), w.level.now), "down" => (now(), w.level.max.min(0.0)),
        // A level that is only arithmetic of Windows does not mend what the microphone has cut off; only what it adds can go.
        "loud" if !w.real => plan(change(state, peak), &w.boosts, Knob { min: w.level.now.min(0.0), ..w.level }),
        _ => plan(change(state, peak), &w.boosts, w.level),
    }
}

/// So many 10 ms of speech are no silence any more, the same as in `tune::choose`.
const TALKED: u32 = 25;
/// Waits while nobody talks. False at once when somebody does: nobody should finish a recording that is good for nothing. `strict` off: listens to the end all the same,
/// for a room in which somebody else never stops.
fn hush(sh: &Shared, secs: u64, strict: bool) -> bool {
    let (t0, was) = (std::time::Instant::now(), sh.talk.load(Relaxed)); let all = std::time::Duration::from_secs(secs);
    while let Some(left) = all.checked_sub(t0.elapsed()).filter(|d| !d.is_zero()) {
        std::thread::sleep(left.min(std::time::Duration::from_millis(50))); if strict && sh.talk.load(Relaxed).wrapping_sub(was) > TALKED { return false; }
    }
    true
}
/// Listens to the room, before the user talks. False when it was not silent.
pub fn quiet(sh: &Shared, secs: u64, strict: bool) -> bool {
    // Nothing of our own may come out of the loudspeakers meanwhile.
    { let mut m = sh.mix.lock().unwrap(); m.fx.retain(|f| f.id != "~v" && f.id != crate::audio::AGAIN); m.monitor.clear(); } sh.monitor.store(false, Relaxed);
    let no = { let mut t = sh.take.lock().unwrap(); let no = t.no.wrapping_add(1); *t = crate::tune::Take { no, max: (secs as usize + 1) * 48000, ..Default::default() }; no }; sh.taking.store(true, Relaxed);
    let ok = hush(sh, secs, strict); let mut t = sh.take.lock().unwrap(); if t.no == no { t.from = t.x.len(); if !ok { t.x.clear(); t.from = 0; sh.taking.store(false, Relaxed); } } ok
}
/// The plain microphone for a report, before anything is done to it: `still` seconds of the room, then `secs` of talking. `None` when somebody talked too early. What the automatic setup recorded comes back afterwards.
pub fn sample(sh: &Shared, still: u64, secs: u64, strict: bool) -> Option<Vec<f32>> {
    let (no, old) = { let mut t = sh.take.lock().unwrap(); let no = t.no.wrapping_add(1); (no, std::mem::replace(&mut *t, crate::tune::Take { no, max: (still + secs) as usize * 48000, ..Default::default() })) }; sh.taking.store(true, Relaxed);
    let ok = hush(sh, still, strict); if ok { std::thread::sleep(std::time::Duration::from_secs(secs)); }
    let mut t = sh.take.lock().unwrap(); if t.no != no { return Some(vec![]); } sh.taking.store(false, Relaxed);
    let x = std::mem::replace(&mut *t, crate::tune::Take { no, ..old }).x; ok.then_some(x)
}
/// Listens for `secs` seconds, in which the user talks.
pub fn check(sh: &Shared, secs: u64) -> Value {
    let want = sh.cfg.lock().unwrap().input.clone(); let w = want.clone(); let id = aside(move || chosen(&w).map(|m| m.1)).flatten();
    let no = { let mut t = sh.take.lock().unwrap(); t.from = t.x.len(); t.max = t.from + (secs as usize + 1) * 48000; t.no };
    sh.top.store(0, Relaxed); let (c, t) = (sh.clip.load(Relaxed), sh.talk.load(Relaxed)); std::thread::sleep(std::time::Duration::from_secs(secs));
    // Another run has begun meanwhile: the recording is no longer ours.
    { let t = sh.take.lock().unwrap(); if t.no != no { return json!({ "state": "moved" }); } sh.taking.store(false, Relaxed); }
    let peak = 20.0 * f32::from_bits(sh.top.load(Relaxed)).max(1e-5).log10(); let (clipped, talk) = (sh.clip.load(Relaxed).wrapping_sub(c), sh.talk.load(Relaxed).wrapping_sub(t));
    let still = sh.cfg.lock().unwrap().input == want; let heard = judge(peak, clipped, talk);
    aside(move || {
        let m = chosen(&want); if !still || m.as_ref().map(|m| &m.1) != id.as_ref() { return json!({ "state": "moved" }); }
        let name = m.as_ref().and_then(|m| m.0.description().ok()).map(|d| d.name().to_string()).unwrap_or_default();
        let rate = m.as_ref().and_then(|m| m.0.default_input_config().ok()).map_or(48000, |c| c.sample_rate());
        let mut all = crate::audio::microphones(); for a in &mut all { a.3 |= windows::wireless(a.0.strip_prefix("wasapi:").unwrap_or(&a.0)); }
        let better = closer(&name, &all).map(|i| json!({ "id": all[i].0, "name": all[i].1 }));
        let w = id.as_deref().and_then(windows::look); let tel = phone(&name) || rate <= 16000 || id.as_deref().is_some_and(windows::wireless);
        let state = match &w { Some(w) if w.muted => "muted", Some(w) if heard == "none" && w.level.now < w.level.max.min(0.0) - 20.0 => "down", _ => heard };
        let can = w.as_ref().is_some_and(|w| match state { "muted" | "down" => true, "none" | "ok" => false, _ => { let (b, l) = wanted(state, peak, w); (b.iter().sum::<f32>() + l - w.boosts.iter().map(|b| b.now).sum::<f32>() - w.level.now).abs() > 1.0 } });
        tracing::warn!("mic check: {state}, peak {peak:.0} dB, {clipped} clipped, talked {talk} of {}; {rate} Hz; {}", secs * 100, w.as_ref().map_or("levels unknown".into(), |w| format!("level {:?} in {}, boosts {:?}, effects {:?}", w.level, if w.real { "hardware" } else { "software" }, w.boosts, w.effects)));
        json!({ "state": state, "id": id, "peak": peak, "name": name, "inside": inside(&name), "phone": tel, "better": better, "can": can, "effects": w.and_then(|w| w.effects) })
    }).unwrap_or_else(|| json!({ "state": heard, "peak": peak, "can": false }))
}
/// For "nobody hears me": the check above, and how far the voice came. In 10 ms: `talk` sounded like speech, `pressed` had the talk key down, `aired` came through the gate; `sent` counts packets.
pub fn trace(sh: &Shared, secs: u64) -> Value {
    // What the automatic setup recorded is needed for its "before" and "after".
    let (no, old) = { let mut t = sh.take.lock().unwrap(); let no = t.no.wrapping_add(1); (no, std::mem::replace(&mut *t, crate::tune::Take { no, ..Default::default() })) };
    let now = || sh.trail.each_ref().map(|t| t.load(Relaxed)); let (was, talk) = (now(), sh.talk.load(Relaxed));
    let mut v = check(sh, secs); let is = now(); let d = |i: usize| is[i].wrapping_sub(was[i]);
    { let mut t = sh.take.lock().unwrap(); if t.no == no { *t = crate::tune::Take { no, ..old }; } }
    v["talk"] = json!(sh.talk.load(Relaxed).wrapping_sub(talk)); for (i, k) in ["pressed", "aired", "sent"].iter().enumerate() { v[*k] = json!(d(i)); }
    tracing::warn!("voice check: {}, key down {} of {}, let through {}, {} packets sent", v["state"], d(0), secs * 100, d(1), d(2)); v
}
/// A voice that was cut off was louder than what is left of it.
fn change(state: &str, peak: f32) -> f32 { let d = GOAL - peak; if state == "loud" { d.min(-9.0) } else { d.clamp(0.0, 20.0) } }

/// Puts the level in Windows right, for the microphone that was checked. Gives back what was there before.
pub fn fix(id: String, state: String, peak: f32) -> Option<Before> {
    aside(move || {
        let w = windows::look(&id)?; let before = Before { id: id.clone(), boosts: w.boosts.iter().map(|b| b.now).collect(), level: w.level.now, muted: w.muted };
        let (b, l) = wanted(&state, peak, &w);
        tracing::warn!("mic fix: {state}, boosts {:?} to {b:?}, level {:.1} to {l:.1} dB", before.boosts, before.level);
        windows::set(&Before { id, boosts: b, level: l, muted: false }).then_some(before)
    }).flatten()
}
pub fn undo(b: &Before) -> bool { let b = b.clone(); aside(move || windows::set(&b)).unwrap_or(false) }

pub struct Look { pub boosts: Vec<Knob>, pub level: Knob, /** Whether the level is set in the hardware. */ pub real: bool, pub muted: bool, /** Whether Windows may change the sound with effects of the driver. */ pub effects: Option<bool> }

#[cfg(windows)]
mod windows {
    use super::{Before, Knob, Look};
    use ::windows::{core::{Interface, Result, BSTR, GUID, HSTRING}, Win32::{Foundation::PROPERTYKEY, Media::{Audio::{Endpoints::IAudioEndpointVolume, *}, KernelStreaming::KSNODETYPE_VOLUME}, System::Com::{CLSCTX_ALL, STGM_READ}}};

    /// Boosts between the jack and the converter: levels that can only add. Their name depends on the language of Windows.
    /// One with the range of the whole endpoint is the level itself, seen from below.
    fn boosts(d: &IMMDevice, level: &Knob) -> Vec<IAudioVolumeLevel> {
        fn walk(p: &IPart, out: &mut Vec<IAudioVolumeLevel>, seen: &mut Vec<u32>, deep: u32) {
            unsafe {
                let Ok(id) = p.GetLocalId() else { return }; if deep > 20 || seen.contains(&id) { return; } seen.push(id);
                if p.GetSubType().is_ok_and(|t| t == KSNODETYPE_VOLUME) {
                    let mut v: Option<IAudioVolumeLevel> = None;
                    if p.Activate(CLSCTX_ALL.0, &IAudioVolumeLevel::IID, Some((&mut v as *mut Option<IAudioVolumeLevel>).cast())).is_ok() { if let Some(v) = v.filter(|v| knob(v).is_some_and(|k| k.min >= -0.01 && k.max > 1.0)) { out.push(v); } }
                }
                let Ok(next) = p.EnumPartsOutgoing() else { return }; for i in 0..next.GetCount().unwrap_or(0) { if let Ok(n) = next.GetPart(i) { walk(&n, out, seen, deep + 1); } }
            }
        }
        let mut out = vec![];
        let _ = (|| -> Result<()> { unsafe { let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?; walk(&t.GetConnector(0)?.GetConnectedTo()?.cast()?, &mut out, &mut vec![], 0); } Ok(()) })();
        out.retain(|b| knob(b).is_some_and(|k| (k.min - level.min).abs() > 0.2 || (k.max - level.max).abs() > 0.2)); out
    }
    fn knob(v: &IAudioVolumeLevel) -> Option<Knob> { unsafe { let (mut min, mut max, mut step) = (0.0, 0.0, 0.0); v.GetLevelRange(0, &mut min, &mut max, &mut step).ok()?; Some(Knob { now: v.GetLevel(0).ok()?, min, max, step }) } }
    fn device(id: &str) -> Option<IMMDevice> { let _ = wasapi::initialize_mta(); Some(wasapi::DeviceEnumerator::new().ok()?.get_device(id).ok()?.as_immdevice().clone()) }

    pub fn look(id: &str) -> Option<Look> {
        let d = device(id)?;
        unsafe {
            let (v, level) = level(&d)?;
            Some(Look { boosts: boosts(&d, &level).iter().filter_map(knob).collect(), level, real: v.QueryHardwareSupport().is_ok_and(|h| h & ENDPOINT_HARDWARE_SUPPORT_VOLUME != 0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), effects: effects(id) })
        }
    }
    fn level(d: &IMMDevice) -> Option<(IAudioEndpointVolume, Knob)> { unsafe { let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).ok()?; let (mut min, mut max, mut step) = (0.0, 0.0, 0.0); v.GetVolumeRange(&mut min, &mut max, &mut step).ok()?; let now = v.GetMasterVolumeLevel().ok()?; Some((v, Knob { now, min, max, step })) } }
    /// The switch is kept beside the effects of the driver, not among the properties of the device. No such place, no effects.
    fn effects(id: &str) -> Option<bool> {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};
        let key = HSTRING::from(format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\{}\\FxProperties", id.rsplit_once('.')?.1));
        let (mut off, mut n) = (0u32, 4u32); let name = windows_sys::core::w!("{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5");
        match unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name, RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut off as *mut u32).cast(), &mut n) } { 0 => Some(off == 0), 2 => unsafe {
            // Error 2 is a missing key as well as a missing value; the key alone tells which.
            let mut k = std::ptr::null_mut(); let there = windows_sys::Win32::System::Registry::RegOpenKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, windows_sys::Win32::System::Registry::KEY_READ, &mut k) == 0;
            if there { windows_sys::Win32::System::Registry::RegCloseKey(k); Some(true) } else { None }
        }, _ => None }
    }
    /// Bluetooth: its microphone turns the whole headset into a telephone.
    /// The session is the one of the whole program, which the stream that was just opened belongs to.
    pub fn undimmed(id: &str) -> std::result::Result<(), String> {
        let d = device(id).ok_or("no such device")?;
        unsafe { let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?; m.GetAudioSessionControl(None, 0).and_then(|c| c.cast::<IAudioSessionControl2>()).and_then(|c| c.SetDuckingPreference(true)).map_err(|e| e.to_string()) }
    }
    pub fn wireless(id: &str) -> bool {
        const BUS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 24 };
        device(id).and_then(|d| unsafe { d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&BUS).ok() }).and_then(|v| BSTR::try_from(&v).ok()).is_some_and(|b| b.to_string().to_uppercase().starts_with("BTH"))
    }
    pub fn set(to: &Before) -> bool {
        let Some((d, (v, now))) = device(&to.id).and_then(|d| { let l = level(&d)?; Some((d, l)) }) else { return false };
        unsafe {
            for (b, l) in boosts(&d, &now).iter().zip(&to.boosts) { if knob(b).is_some_and(|k| (k.now - l).abs() > 0.1) { for c in 0..b.GetChannelCount().unwrap_or(0) { let _ = b.SetLevel(c, *l, None); } } }
            v.SetMasterVolumeLevel(to.level, std::ptr::null()).is_ok() && v.SetMute(to.muted, std::ptr::null()).is_ok()
        }
    }
}
#[cfg(not(windows))]
mod windows { pub fn undimmed(_: &str) -> Result<(), String> { Ok(()) } pub fn wireless(_: &str) -> bool { false } pub fn look(_: &str) -> Option<super::Look> { None } pub fn set(b: &super::Before) -> bool { let _ = (&b.id, &b.boosts, b.level, b.muted); false } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn talking_too_early_ends_the_silence_at_once() {
        let sh = Shared::new(Default::default()); let t = std::time::Instant::now(); let s = sh.clone();
        let h = std::thread::spawn(move || { for _ in 0..40 { std::thread::sleep(std::time::Duration::from_millis(10)); s.talk.fetch_add(1, Relaxed); } });
        assert!(!quiet(&sh, 3, true) && t.elapsed().as_millis() < 1500 && !sh.taking.load(Relaxed)); h.join().unwrap();
        // A few clicks are no speech, and who may not be strict hears it to the end.
        let t = std::time::Instant::now(); sh.talk.fetch_add(10, Relaxed); assert!(quiet(&sh, 1, true) && t.elapsed().as_millis() >= 1000);
        let s = sh.clone(); let h = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(100)); s.talk.fetch_add(60, Relaxed); }); assert!(quiet(&sh, 1, false)); h.join().unwrap();
        let s = sh.clone(); let h = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(100)); s.talk.fetch_add(60, Relaxed); }); assert!(sample(&sh, 1, 5, true).is_none()); h.join().unwrap();
        assert_eq!(sample(&sh, 0, 0, true), Some(vec![]));
    }
    fn k(now: f32, min: f32, max: f32, step: f32) -> Knob { Knob { now, min, max, step } }
    #[test]
    fn a_loud_microphone_loses_its_boost_first() {
        let level = k(0.0, -17.0, 12.0, 1.5);
        assert_eq!(plan(-12.0, &[k(20.0, 0.0, 30.0, 10.0)], level), (vec![0.0], 8.0));
        assert_eq!(plan(-12.0, &[], level), (vec![], -12.0));
        assert_eq!(plan(-9.0, &[k(20.0, 0.0, 30.0, 10.0)], level), (vec![10.0], 1.0)); assert_eq!(plan(-9.0, &[k(0.0, 0.0, 30.0, 10.0)], level), (vec![0.0], -9.0));
        assert_eq!(plan(-9.0, &[k(20.0, 0.0, 30.0, 10.0)], k(-17.0, -17.0, 12.0, 1.5)), (vec![10.0], -16.0));
        assert_eq!(plan(-9.0, &[], k(-17.0, -17.0, 12.0, 1.5)), (vec![], -17.0));
        // A quiet one is raised by its level, never by the boost, which would bring the noise up.
        assert_eq!(plan(10.0, &[k(0.0, 0.0, 30.0, 10.0)], level), (vec![0.0], 10.0)); assert_eq!(plan(20.0, &[], level).1, 12.0);
    }
    #[test]
    fn what_was_heard_is_judged() {
        assert_eq!([judge(3.0, 900, 0), judge(-0.2, 3, 200), judge(-12.0, 0, 200), judge(-35.0, 0, 200), judge(-35.0, 0, 5), judge(-80.0, 0, 200)], ["loud", "loud", "ok", "quiet", "none", "none"]);
        assert_eq!([change("loud", 3.0), change("loud", 0.0), change("quiet", -35.0)], [-12.0, -9.0, 20.0]);
    }
    #[test]
    fn a_headset_is_offered_instead_of_the_laptop() {
        let l = |n: &[(&str, bool)]| n.iter().map(|(n, h)| (n.to_string(), n.to_string(), *h, n.contains("AirPods"))).collect::<Vec<_>>(); let own = "Microphone Array (Realtek(R) Audio)";
        assert_eq!(closer(own, &l(&[(own, false), ("Stereo Mix (Realtek)", false), ("Headset (X Hands-Free AG Audio)", true), ("Headset Microphone (Realtek)", true)])), Some(3));
        assert_eq!(closer(own, &l(&[(own, false), ("Headset (AirPods)", true)])), None);
        assert_eq!(closer(own, &l(&[(own, false), ("CABLE Output (VB-Audio Virtual Cable)", false), ("Microphone (HD Webcam USB)", false)])), None);
        assert_eq!(closer("Microphone (HyperX QuadCast)", &l(&[("Headset Microphone (Realtek)", true)])), None);
    }
    #[test]
    fn a_level_that_is_only_arithmetic_is_no_cure() {
        let w = |now, real, boosts: &[Knob]| Look { boosts: boosts.to_vec(), level: k(now, -96.0, 30.0, 0.1), real, muted: false, effects: None };
        assert_eq!(wanted("loud", 0.0, &w(-2.0, false, &[])).1, -2.0); assert_eq!(wanted("loud", 0.0, &w(6.0, false, &[])).1, 0.0); assert_eq!(wanted("loud", 0.0, &w(0.0, true, &[])).1, -9.0);
        assert_eq!(wanted("down", -80.0, &w(-90.0, false, &[])).1, 0.0); assert_eq!(wanted("quiet", -29.0, &w(0.0, false, &[])).1, 20.0);
    }
    #[test]
    fn the_way_back_leads_to_the_start() {
        let b = |id: &str, level, muted| Before { id: id.into(), boosts: vec![], level, muted };
        let mut all = vec![]; b("a", 0.0, true).keep(&mut all); b("a", -9.0, false).keep(&mut all); assert!(all.len() == 1 && all[0].level == 0.0 && !all[0].muted); b("b", -9.0, false).keep(&mut all); assert!(all.len() == 2 && all[0].level == 0.0 && all[1].level == -9.0);
    }
}
