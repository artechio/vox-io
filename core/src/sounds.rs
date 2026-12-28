//! Built-in soundboard clips, synthesised so nothing has to be downloaded or licensed.
use std::f32::consts::TAU;

pub fn builtin(name: &str) -> Option<Vec<f32>> {
    let sr = 48000.0;
    let mut seed = 0x1234_5678u32;
    let mut noise = move || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 * 2.0 - 1.0 };
    let gen = |secs: f32, f: &mut dyn FnMut(f32) -> f32| -> Vec<f32> { (0..(secs * sr) as usize).map(|i| f(i as f32 / sr)).collect() };
    let mono = match name {
        "horn" => {
            let mut ph = [0f32; 3];
            let mut lp = 0.0;
            gen(1.5, &mut |t| {
                // three short blasts, then a long one
                let seg = [(0.0, 0.12), (0.17, 0.29), (0.34, 0.46), (0.51, 1.45)].iter().find(|(a, b)| t >= *a && t < *b);
                let Some((a, b)) = seg else { return 0.0 };
                let env = ((t - a) / 0.01).min(1.0) * ((b - t) / 0.05).min(1.0);
                let bend = 1.0 - 0.06 * ((t - 1.0).max(0.0) / 0.45);
                let mut s = 0.0;
                for (i, f) in [466.0, 554.4, 698.5].iter().enumerate() {
                    ph[i] = (ph[i] + f * bend / sr).fract();
                    s += ph[i] * 2.0 - 1.0;
                }
                lp += (s / 3.0 - lp) * 0.45;
                (lp * 2.2).tanh() * env * 0.55
            })
        }
        "ding" => gen(1.6, &mut |t| {
            let e = |d: f32| (-t / d).exp();
            ((TAU * 1318.5 * t).sin() * e(0.5) + 0.5 * (TAU * 2637.0 * t).sin() * e(0.3) + 0.25 * (TAU * 3951.0 * t).sin() * e(0.12)) * 0.4 * (t / 0.002).min(1.0)
        }),
        "rimshot" => gen(1.3, &mut |t| {
            let n = noise();
            let tom = |t0: f32, f: f32| { let u = t - t0; if u < 0.0 { 0.0 } else { (TAU * f * u * (1.0 + 0.5 * (-u * 30.0).exp())).sin() * (-u * 14.0).exp() } };
            let sn = |t0: f32, d: f32| { let u = t - t0; if u < 0.0 { 0.0 } else { (-u / d).exp() } };
            (tom(0.0, 190.0) * 0.7 + n * sn(0.0, 0.03) * 0.3 + tom(0.16, 120.0) * 0.8 + n * sn(0.16, 0.03) * 0.3 + n * sn(0.46, 0.22) * 0.38) * 0.7
        }),
        "sad" => {
            let mut ph = 0f32;
            let mut lp = 0f32;
            gen(2.5, &mut |t| {
                let (f, a, b) = if t < 0.4 { (293.7, 0.0, 0.4) } else if t < 0.8 { (277.2, 0.4, 0.8) } else if t < 1.2 { (261.6, 0.8, 1.2) } else { (246.9, 1.2, 2.5) };
                let vib = if t > 1.35 { 1.0 + 0.025 * (TAU * 5.5 * t).sin() - 0.03 * (t - 1.35) } else { 1.0 };
                ph = (ph + f * vib / sr).fract();
                let env = ((t - a) / 0.04).min(1.0) * ((b - t) / 0.06).clamp(0.0, 1.0);
                lp += ((ph * 2.0 - 1.0) - lp) * (0.08 + 0.12 * env);
                lp * env * 0.75
            })
        }
        "laser" => {
            let mut ph = 0f32;
            gen(0.45, &mut |t| { ph = (ph + (180.0 + 2600.0 * (-t * 9.0).exp()) / sr).fract(); (TAU * ph + 1.4 * (TAU * ph).sin()).sin() * (1.0 - t / 0.45) * 0.5 })
        }
        "drum" => gen(2.4, &mut |t| {
            let n = noise();
            let roll = if t < 1.8 { let r = 26.0; let u = (t * r).fract() / r; (-u * 45.0).exp() * (0.15 + 0.5 * t / 1.8) } else { 0.0 };
            let u = t - 1.8;
            let hit = if u >= 0.0 { (TAU * 62.0 * u).sin() * (-u * 8.0).exp() * 0.8 + n * (-u * 7.0).exp() * 0.3 } else { 0.0 };
            n * roll * 0.6 + hit
        }),
        _ => crate::board::clip(name)?,
    };
    Some(mono.into_iter().flat_map(|v| { let v = v.clamp(-0.95, 0.95); [v, v] }).collect())
}
/// Short sounds for things that happen: rising is good news, falling is a goodbye. Soft and warm, a felt mallet in a small room, in the
/// manner of Discord (his wish); the melodies and the sound are our own, nothing of theirs is in here.
pub fn note(name: &str) -> Option<Vec<f32>> {
    // Pitch, start in seconds, loudness. All of them are taken from one scale (D major, five tones), so two in a row never clash.
    let tones: &[(f32, f32, f32)] = match name {
        "on" => &[(293.7, 0.0, 0.8), (440.0, 0.09, 0.9), (587.3, 0.18, 1.0)],
        "off" => &[(587.3, 0.0, 0.9), (440.0, 0.11, 0.9), (293.7, 0.22, 1.0)],
        "join" => &[(440.0, 0.0, 0.8), (659.3, 0.1, 1.0)],
        "leave" => &[(659.3, 0.0, 0.8), (440.0, 0.1, 1.0)],
        "friend" => &[(440.0, 0.0, 0.7), (587.3, 0.08, 0.8), (880.0, 0.16, 1.0)],
        "pm" => &[(740.0, 0.0, 0.8), (987.8, 0.08, 1.0)],
        "chat" => &[(740.0, 0.0, 0.8)],
        "poke" => &[(880.0, 0.0, 0.9), (880.0, 0.12, 0.9), (1174.7, 0.24, 1.0)],
        "mute" => &[(370.0, 0.0, 0.8), (293.7, 0.06, 0.9)],
        "unmute" => &[(293.7, 0.0, 0.8), (370.0, 0.06, 0.9)],
        "deaf" => &[(370.0, 0.0, 0.8), (293.7, 0.06, 0.8), (220.0, 0.12, 1.0)],
        "undeaf" => &[(220.0, 0.0, 0.9), (293.7, 0.06, 0.8), (370.0, 0.12, 0.9)],
        _ => return None,
    };
    let len = ((tones.last()?.1 + 0.55) * 48000.0) as usize;
    let dry: Vec<f32> = (0..len).map(|i| {
        let t = i as f32 / 48000.0;
        tones.iter().filter(|(_, at, _)| t >= *at).map(|(f, at, g)| {
            // The mallet: the overtones are there for a moment only, high tones die away sooner; the octave below gives the body.
            let u = t - at; let p = TAU * f * u; let fall = 7.0 + f / 110.0;
            let v = (p + 0.9 * (-u * 45.0).exp() * (p * 2.0).sin()).sin() * (-u * fall).exp() + 0.22 * (p * 0.5).sin() * (-u * 14.0).exp() + 0.06 * (p * 4.0).sin() * (-u * 60.0).exp();
            v * g * (u / 0.006).min(1.0)
        }).sum()
    }).collect();
    // The room: a few soft echoes, others at the left than at the right.
    let side = |taps: [(usize, f32); 4], i: usize| dry[i] + taps.iter().filter(|(d, _)| i >= *d).map(|(d, g)| dry[i - d] * g).sum::<f32>();
    Some((0..len).flat_map(|i| {
        let g = 0.34 * ((len - i) as f32 / 4800.0).min(1.0);
        [side([(1103, 0.2), (2017, 0.14), (3391, 0.1), (5003, 0.06)], i) * g, side([(1327, 0.2), (2239, 0.14), (3109, 0.1), (5417, 0.06)], i) * g]
    }).collect())
}
#[cfg(test)]
mod tests {
    #[test]
    fn notes_are_short_and_clean() {
        for n in ["on", "off", "join", "friend", "leave", "pm", "chat", "poke", "mute", "unmute", "deaf", "undeaf"] {
            let x = super::note(n).unwrap();
            assert!(x.len() < 48000 * 2 && x.iter().all(|v| v.abs() < 0.9) && x.iter().any(|v| v.abs() > 0.2) && x.last().unwrap().abs() < 0.01, "{n}");
        }
    }
    #[test]
    fn all_sane() {
        for n in ["horn", "ding", "rimshot", "sad", "laser", "drum"] {
            let x = super::builtin(n).unwrap();
            let db = crate::dsp::rms_db(&x);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 1.0) && db > -30.0 && db < -6.0, "{n} {db}");
        }
    }
}
