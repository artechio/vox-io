//! Finds the settings that suit this voice, this microphone and this room, from a recording: first silence, then talking.
//! What is best was measured with real speech through made-up microphones, near and far, with four levels of three noises (`auto_eval`):
//! strong noise removal nearly always, normal only in a very quiet room; the studio voice and an even volume always.
//! What differs most from one user to the next is the gate: too high a threshold eats words, above all far from the microphone. So the gate is run over the recording.
use crate::{audio::{heard, AudioCfg, Cleaner, Under, FRAME}, studio::Studio};
use serde::Serialize;

/// Frames kept from before the gate opened, as `audio::PRE`.
const PRE: usize = 16;
/// So much of a voice may be missing before the microphone rather stays open.
const LOST: f32 = 0.02;
/// The threshold of the app. Higher is only worth it where the room itself opens the gate.
const USUAL: f32 = -48.0;

#[derive(Clone, Default)]
pub struct Take { pub x: Vec<f32>, /** Where the talking begins, in samples. */ pub from: usize, /** It ends by itself here, whatever becomes of the one who asked for it. */ pub max: usize, /** Which run it belongs to. */ pub no: u32 }

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Choice { pub noise: String, pub mode: String, pub threshold: f32, /** Voice above noise, in dB. */ pub snr: f32, /** Part of the voice the gate ate, before and now. */ pub was: f32, pub lost: f32 }

fn mean(x: &[f32]) -> f32 { 10.0 * (x.iter().map(|d| 10f32.powf(d / 10.0)).sum::<f32>() / x.len().max(1) as f32).max(1e-12).log10() }
fn part(x: &[f32], p: f32) -> f32 { let mut y = x.to_vec(); y.sort_by(f32::total_cmp); y.get(((y.len() as f32 - 1.0) * p).max(0.0) as usize).copied().unwrap_or(-100.0) }

/// The path of the microphone over the recording, twice, so everything has learned the voice as it has after a while of talking.
fn path(t: &Take, cfg: &AudioCfg, mut out: impl FnMut(usize, [f32; FRAME], f32, f32)) {
    let c = AudioCfg { echo: false, ..cfg.clone() }; let (mut under, mut cl, mut st) = (Under::default(), Cleaner::new(&c), Studio::default()); let n = t.x.len() / FRAME;
    for i in 0..n * 2 {
        let mut f = [0f32; FRAME]; for (d, s) in f.iter_mut().zip(&t.x[i % n * FRAME..]) { *d = s * cfg.mic_gain; }
        under.run(&mut f); let (db, vad) = cl.near(&mut f); if cfg.studio { st.run(&mut f, vad > 0.6); }
        if i >= n { out(i - n, f, db, vad); }
    }
}
fn levels(t: &Take, cfg: &AudioCfg) -> Vec<(f32, f32)> { let mut v = vec![]; path(t, &AudioCfg { studio: false, agc: false, ..cfg.clone() }, |_, _, db, vad| v.push((db, vad))); v }
/// Which frames get out.
fn open(lv: &[(f32, f32)], mode: &str, threshold: f32) -> Vec<bool> {
    let mut hold = 0; let o: Vec<bool> = lv.iter().map(|(d, v)| mode != "voice" || heard(&mut hold, threshold, *d, *v)).collect();
    (0..o.len()).map(|i| o[i..(i + PRE).min(o.len())].contains(&true)).collect()
}

/// The threshold for this voice, and the part of it that is still lost.
fn fit(lv: &[(f32, f32)], voice: &[bool], from: usize) -> (f32, f32) {
    let said = voice.iter().filter(|v| **v).count().max(1) as f32; let lost = |d: f32| voice.iter().zip(open(lv, "voice", d)).filter(|(v, o)| **v && !*o).count() as f32 / said;
    let all: Vec<(f32, f32)> = (-70..=-20).map(|d| (d as f32, lost(d as f32))).collect(); let best = all.iter().map(|t| t.1).fold(1.0, f32::min);
    // The highest that loses hardly more than the lowest, and room for quieter words than those just said.
    let top = (all.iter().rev().find(|t| t.1 <= best + 0.005).map_or(USUAL, |t| t.0) - 6.0).max(-70.0); let mut d = top.min(USUAL);
    let quiet = from.min(lv.len()); while d < top && open(&lv[..quiet], "voice", d).iter().skip(20).filter(|o| **o).count() * 20 > quiet { d = (d + 2.0).min(top); }
    (d, lost(d))
}

/// None when somebody talked during the silence: nothing could be told apart then.
pub fn choose(t: &Take, now: &AudioCfg) -> Option<Choice> {
    let from = t.from / FRAME; let plain = levels(t, &AudioCfg { noise: "off".into(), ..now.clone() });
    let (quiet, talk) = plain.split_at(from.min(plain.len())); let q: Vec<f32> = quiet.iter().skip(20).map(|l| l.0).collect(); let a: Vec<f32> = talk.iter().map(|l| l.0).collect();
    // A frame of the voice: well above the room, not far below the loud words, and something like speech close by.
    let near = part(&a, 0.9) - 20.0; if quiet.iter().skip(20).filter(|l| l.1 > 0.6 && l.0 > near).count() > 25 { return None; }
    let least = (part(&q, 0.95) + 6.0).max(part(&a, 0.9) - 30.0);
    let voice: Vec<bool> = (0..plain.len()).map(|i| i >= from && plain[i].0 > least && plain[i.saturating_sub(20)..(i + 20).min(plain.len())].iter().any(|l| l.1 > 0.3)).collect();
    let count = voice.iter().filter(|v| **v).count(); let said = count.max(1) as f32; let loud: Vec<f32> = plain.iter().zip(&voice).filter(|v| *v.1).map(|l| l.0.0).collect(); let snr = mean(&loud) - mean(&q);
    let noise = if snr >= 40.0 { "normal" } else { "strong" }; let lost = |o: &[bool]| voice.iter().zip(o).filter(|(v, o)| **v && !**o).count() as f32 / said;
    // Hardly anything stands out from the room: what cannot be judged stays as it is.
    if count < 100 { return Some(Choice { noise: "strong".into(), mode: now.mode.clone(), threshold: now.threshold, snr: 0.0, was: 0.0, lost: 0.0 }); }
    let was = lost(&open(&levels(t, now), &now.mode, now.threshold));
    let lv = levels(t, &AudioCfg { noise: noise.into(), ..now.clone() }); let (threshold, left) = fit(&lv, &voice, from);
    let end = from.min(lv.len()); let rest = mean(&lv[20.min(end)..end].iter().map(|l| l.0).collect::<Vec<_>>()); let clean = mean(&lv.iter().zip(&voice).filter(|v| *v.1).map(|l| l.0.0).collect::<Vec<_>>()) - rest;
    // A key is a habit, not a matter of sound. An open microphone only where the room is not heard through it.
    let mode = if now.mode == "ptt" { "ptt" } else if left > LOST && clean > 30.0 { "open" } else { "voice" };
    Some(Choice { noise: noise.into(), mode: mode.into(), threshold, snr, was, lost: if mode == "voice" { left } else { 0.0 } })
}

/// What the others would hear of the talking with these settings.
pub fn render(t: &Take, cfg: &AudioCfg) -> Vec<f32> {
    let (mut y, mut lv) = (vec![], vec![]); path(t, cfg, |_, f, db, vad| { y.extend(f.map(crate::dsp::soft_clip)); lv.push((db, vad)); });
    for (i, o) in open(&lv, &cfg.mode, cfg.threshold).iter().enumerate() { if !o { y[i * FRAME..(i + 1) * FRAME].fill(0.0); } }
    y.drain(..t.from.min(y.len())); y
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Three seconds of room, then words of 300 ms with gaps of 700 ms, longer than the gate stays open.
    fn talk(word: f32, room: (f32, f32)) -> (Vec<(f32, f32)>, Vec<bool>) { let v: Vec<bool> = (0..1000).map(|i| i >= 300 && i % 100 < 30).collect(); (v.iter().map(|v| if *v { (word, 0.9) } else { room }).collect(), v) }
    #[test]
    fn the_threshold_follows_the_voice() {
        let (lv, v) = talk(-60.0, (-85.0, 0.1)); let (d, lost) = fit(&lv, &v, 300); assert!((-67.5..=-66.0).contains(&d) && lost == 0.0, "{d} {lost}");
        // Loud enough for the usual one: left alone.
        let (lv, v) = talk(-25.0, (-85.0, 0.1)); assert_eq!(fit(&lv, &v, 300), (USUAL, 0.0));
        // Somebody talks in the room: above that, but below the voice.
        let (lv, v) = talk(-25.0, (-42.0, 0.8)); let (d, lost) = fit(&lv, &v, 300); assert!((-42.0..=-31.0).contains(&d) && lost == 0.0, "{d} {lost}");
    }
    #[test]
    fn silence_and_nothing_at_all_are_no_reason_to_fall_over() {
        for t in [Take::default(), Take { x: vec![0.0; 480 * 100], from: 480 * 30, ..Default::default() }, Take { x: vec![0.0; 1000], from: 5000, ..Default::default() }] { let c = choose(&t, &AudioCfg::default()).unwrap(); assert!(c.threshold >= -70.0 && c.was.is_finite() && c.lost.is_finite(), "{c:?}"); render(&t, &AudioCfg::default()); }
        assert_eq!(choose(&Take::default(), &AudioCfg { mode: "ptt".into(), ..Default::default() }).unwrap().mode, "ptt");
    }
}
