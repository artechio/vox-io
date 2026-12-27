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
/// Short sounds for things that happen: rising is good news, falling is a goodbye.
pub fn note(name: &str) -> Option<Vec<f32>> {
    let tones: &[(f32, f32)] = match name { // pitch, start in seconds
        "on" => &[(523.3, 0.0), (659.3, 0.09), (784.0, 0.18)],
        "off" => &[(784.0, 0.0), (587.3, 0.11), (392.0, 0.22)],
        "join" => &[(587.3, 0.0), (880.0, 0.08)],
        "friend" => &[(659.3, 0.0), (880.0, 0.08), (1318.5, 0.16)],
        "leave" => &[(880.0, 0.0), (587.3, 0.08)],
        "pm" => &[(1046.5, 0.0), (1318.5, 0.07)],
        "chat" => &[(987.8, 0.0)],
        "poke" => &[(1174.7, 0.0), (1174.7, 0.12), (1568.0, 0.24)],
        "mute" => &[(440.0, 0.0), (330.0, 0.06)],
        "unmute" => &[(330.0, 0.0), (440.0, 0.06)],
        _ => return None,
    };
    let len = ((tones.last()?.1 + 0.32) * 48000.0) as usize;
    Some((0..len).flat_map(|i| {
        let t = i as f32 / 48000.0;
        let v: f32 = tones.iter().filter(|(_, at)| t >= *at).map(|(f, at)| { let u = t - at; ((TAU * f * u).sin() + 0.3 * (TAU * f * 2.0 * u).sin()) * (u / 0.004).min(1.0) * (-u * 16.0).exp() }).sum();
        let v = v * 0.32 * ((len - i) as f32 / 480.0).min(1.0);
        [v, v]
    }).collect())
}
#[cfg(test)]
mod tests {
    #[test]
    fn notes_are_short_and_clean() {
        for n in ["on", "off", "join", "friend", "leave", "pm", "chat", "poke", "mute", "unmute"] {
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
