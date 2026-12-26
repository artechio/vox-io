//! More clips for the soundboard, made up on the spot like those in `sounds.rs`: nothing to download, nothing to license.
use std::f32::consts::TAU;

const SR: f32 = 48000.0;
/// Every clip is brought to this loudness, measured where it sounds.
const LOUD: f32 = 0.25;
pub const NAMES: [&str; 24] = ["fanfare", "levelup", "coin", "applause", "combo", "gameover", "buzzer", "fall", "boo", "powerdown", "crickets", "boing", "raspberry", "quack",
    "siren", "clock", "count", "whistle", "phone", "boom", "shot", "reload", "teleport", "heart"];

struct Rnd(u32);
impl Rnd {
    /// -1 to 1.
    fn n(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0 }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (self.n() + 1.0) * 0.5 * (b - a) }
}
/// A resonance: what passes is around `f`, the narrower the larger `q` is.
#[derive(Default)]
struct Ring { a: f32, b: f32 }
impl Ring { fn pass(&mut self, x: f32, f: f32, q: f32) -> f32 { let g = 2.0 * (TAU / 2.0 * f / SR).sin(); self.a += g * self.b; let h = x - self.a - self.b / q; self.b += g * h; self.b / q } }
/// Seconds since `at`, while a sound of that length lasts.
fn since(t: f32, at: f32, len: f32) -> Option<f32> { let u = t - at; (0.0..len).contains(&u).then_some(u) }
fn sin(f: f32, t: f32) -> f32 { (TAU * f * t).sin() }
/// Soft start and end.
fn edge(u: f32, len: f32, a: f32, b: f32) -> f32 { (u / a).min(1.0) * ((len - u) / b).clamp(0.0, 1.0) }
fn make(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> { (0..(secs * SR) as usize).map(|i| f(i as f32 / SR)).collect() }
/// Trumpet: the louder, the brighter.
fn brass(f: f32, u: f32, len: f32) -> f32 { let e = edge(u, len, 0.025, 0.06); (1..12).map(|h| sin(f * h as f32, u * (1.0 + 0.0006 * (TAU * 5.5 * u).sin())) / h as f32 * (-(h as f32) * 0.32 * (1.2 - e)).exp()).sum::<f32>() * e }
fn bell(f: f32, u: f32, d: f32) -> f32 { (sin(f, u) + 0.4 * sin(f * 2.0, u) * (-u * 6.0).exp() + 0.15 * sin(f * 3.01, u) * (-u * 14.0).exp()) * (u / 0.003).min(1.0) * (-u / d).exp() }
/// Old game console: odd overtones only.
fn chip(f: f32, u: f32) -> f32 { sin(f, u) + sin(f * 3.0, u) / 3.0 + sin(f * 5.0, u) / 5.0 }

pub fn clip(name: &str) -> Option<Vec<f32>> {
    let mut r = Rnd(0x9e37_79b9); let mut ph = 0f32;
    let mut x = match name {
        // Won
        "fanfare" => make(2.3, |t| [(523.3, 0.0, 0.08), (523.3, 0.11, 0.08), (523.3, 0.22, 0.08), (698.5, 0.33, 0.24), (587.3, 0.62, 0.3)].iter().filter_map(|&(f, at, len)| Some(brass(f, since(t, at, len)?, len))).sum::<f32>()
            + since(t, 0.98, 1.3).map_or(0.0, |u| [523.3, 659.3, 784.0].iter().map(|f| brass(*f, u, 1.3)).sum::<f32>() * 0.6)),
        "levelup" => make(1.3, |t| [523.3, 659.3, 784.0, 1046.5, 1318.5, 1568.0].iter().enumerate().filter_map(|(i, f)| { let u = since(t, i as f32 * 0.075, 1.0)?; Some(chip(*f, u) * (u / 0.003).min(1.0) * (-u * if i == 5 { 4.0 } else { 14.0 }).exp()) }).sum()),
        "coin" => make(0.9, |t| [(1174.7, 0.0, 0.03), (1760.0, 0.05, 0.03), (2349.3, 0.11, 0.18)].iter().filter_map(|&(f, at, d)| Some(bell(f, since(t, at, 0.8)?, d))).sum()),
        "applause" => {
            let len = 3.2; let mut o = vec![0f32; (len * SR) as usize];
            for _ in 0..45 {
                let (f, beat, loud) = (r.between(900.0, 2600.0), r.between(0.19, 0.28), r.between(0.3, 1.0)); let mut at = r.between(0.0, 0.5);
                while at < len - 0.05 {
                    let mut ring = Ring::default(); let from = (at * SR) as usize;
                    for i in 0..(0.04 * SR) as usize { if let Some(s) = o.get_mut(from + i) { *s += ring.pass(r.n() * (-(i as f32) / SR / 0.006).exp(), f, 1.6) * loud; } }
                    at += beat * r.between(0.88, 1.12);
                }
            }
            for (i, s) in o.iter_mut().enumerate() { *s *= edge(i as f32 / SR, len, 0.35, 1.1); } o
        }
        "combo" => make(1.5, |t| (0..6).filter_map(|i| { let u = since(t, i as f32 * 0.12, 1.0)?; Some(bell(880.0 * 2f32.powf([0.0, 2.0, 4.0, 7.0, 9.0, 12.0][i] / 12.0), u, if i == 5 { 0.35 } else { 0.07 })) }).sum()),
        // Lost
        "gameover" => make(2.6, |t| [(659.3, 0.0, 0.22), (622.3, 0.25, 0.22), (587.3, 0.5, 0.22), (493.9, 0.75, 0.3), (392.0, 1.1, 0.3), (261.6, 1.45, 1.1)].iter().filter_map(|&(f, at, len)| { let u = since(t, at, len)?; Some((chip(f, u) + 0.6 * sin(f * 0.5, u)) * edge(u, len, 0.005, len * 0.7)) }).sum()),
        "buzzer" => { let (mut a, mut b) = (0f32, 0f32); make(0.95, |t| { a = (a + 116.5 / SR).fract(); b = (b + 123.0 / SR).fract(); ((if a < 0.5 { 1.0 } else { -1.0 }) + (if b < 0.3 { 1.0 } else { -0.43f32 })) * 0.5 * edge(t, 0.95, 0.004, 0.02) }) }
        "fall" => { let mut lp = 0.0; make(2.0, |t| {
            ph += (1900.0 * (-t * 1.35).exp() * (1.0 + 0.02 * sin(7.0, t))) / SR; let slide = since(t, 0.0, 1.5).map_or(0.0, |u| ((TAU * ph).sin() + 0.12 * (2.0 * TAU * ph).sin()) * edge(u, 1.5, 0.03, 0.08) * 0.6);
            let n = r.n(); lp += (n - lp) * 0.06; slide + since(t, 1.58, 0.42).map_or(0.0, |u| (sin(70.0 + 60.0 * (-u * 30.0).exp(), u) + lp * 1.5) * (-u * 11.0).exp()) }) }
        "boo" => {
            let v: Vec<(f32, f32, f32)> = (0..16).map(|_| (r.between(105.0, 235.0), r.between(0.0, 0.3), r.between(3.5, 6.0))).collect(); let mut p = [0f32; 16]; let (mut a, mut b) = (Ring::default(), Ring::default());
            make(2.4, |t| { let mut s = r.n() * 0.25; for (p, &(f, at, vib)) in p.iter_mut().zip(&v) { let Some(u) = since(t, at, 2.1) else { continue }; *p = (*p + f * (1.06 - 0.13 * u / 2.1 + 0.012 * sin(vib, u)) / SR).fract(); s += (*p * 2.0 - 1.0) * edge(u, 2.1, 0.25, 0.8); }
                (a.pass(s, 330.0, 4.0) + 0.45 * b.pass(s, 760.0, 6.0)) * edge(t, 2.4, 0.05, 0.3) })
        }
        "powerdown" => { let mut lp = 0.0; make(1.8, |t| { ph = (ph + (30.0 + 520.0 * (-t * 2.3).exp()) / SR).fract(); lp += ((ph * 2.0 - 1.0) - lp) * (0.02 + 0.3 * (-t * 2.0).exp()); lp * (1.0 + 0.35 * sin(3.0 + 14.0 * (-t).exp(), t)) * edge(t, 1.8, 0.01, 0.7) }) }
        // Jokes
        "crickets" => make(3.0, |t| [(0.1, 4450.0, 1.0), (1.05, 4450.0, 1.0), (2.0, 4450.0, 1.0), (0.62, 4900.0, 0.35), (1.6, 4900.0, 0.35)].iter().filter_map(|&(at, f, v)| { let u = since(t, at, 0.42)?; Some(sin(f, u) * (sin(31.0, u).max(0.0)).powi(2) * edge(u, 0.42, 0.06, 0.1) * v) }).sum()),
        "boing" => make(1.3, |t| { ph += 190.0 * (1.0 + 0.5 * t) * (1.0 + 0.42 * sin(13.0, t) * (-t * 2.6).exp()) / SR; ((TAU * ph).sin() + 0.5 * (TAU * 2.0 * ph).sin() + 0.35 * (TAU * 3.0 * ph).sin() + 0.2 * (TAU * 5.0 * ph).sin()) * (t / 0.004).min(1.0) * (-t * 3.4).exp() }),
        "raspberry" => { let (mut lp, mut f, mut hit) = (0f32, 80f32, 1f32); let mut ring = Ring::default(); make(1.15, |t| {
            ph += f / SR; if ph >= 1.0 { ph -= 1.0; f = (118.0 - 48.0 * t) * r.between(0.8, 1.2); hit = r.between(0.55, 1.0); }
            let s = ((-ph * 5.0).exp() * 2.0 - 0.6 + r.n() * 0.35 * (1.0 - ph)) * hit; lp += (s - lp) * 0.16; (lp + 0.8 * ring.pass(lp, 520.0, 2.0)) * edge(t, 1.15, 0.02, 0.12) }) }
        "quack" => { let (mut a, mut b) = (Ring::default(), Ring::default()); make(0.75, |t| {
            let v = [(0.0, 0.2), (0.32, 0.27)].iter().find_map(|&(at, len)| Some((since(t, at, len)?, len))); let (f, e) = v.map_or((200.0, 0.0), |(u, len)| (275.0 - 330.0 * u + 260.0 * (u - 0.05).abs(), edge(u, len, 0.012, 0.06)));
            ph = (ph + f / SR).fract(); let s = (if ph < 0.18 { 1.0 } else { -0.22 } + r.n() * 0.08) * e; a.pass(s, 1150.0, 5.0) * 1.4 + b.pass(s, 2500.0, 6.0) + s * 0.12 }) }
        // Look out
        "siren" => make(3.2, |t| { ph += (930.0 - 370.0 * (TAU * t / 1.6).cos()) / SR; ((TAU * ph).sin() + 0.35 * (TAU * 2.0 * ph).sin() + 0.25 * (TAU * 3.0 * ph).sin()).tanh() * edge(t, 3.2, 0.03, 0.15) }),
        "clock" => make(2.1, |t| (0..8).filter_map(|i| { let u = since(t, (i / 4) as f32 * 1.0 + (i % 4) as f32 * 0.16, 0.09)?; Some(chip(2048.0, u) * edge(u, 0.09, 0.003, 0.006)) }).sum()),
        "count" => make(3.0, |t| (0..4).filter_map(|i| { let (f, len) = if i == 3 { (1318.5, 0.75) } else { (659.3, 0.16) }; let u = since(t, i as f32 * 0.7, len)?; Some(chip(f, u) * edge(u, len, 0.004, len * 0.4)) }).sum()),
        "whistle" => { let mut air = Ring::default(); make(1.5, |t| { let Some((u, len)) = [(0.0, 0.18), (0.3, 1.1)].iter().find_map(|&(at, len)| Some((since(t, at, len)?, len))) else { return 0.0 }; let pea = sin(27.0, u); ph += (2850.0 + 170.0 * pea) / SR;
            ((TAU * ph).sin() + 0.5 * (TAU * 1.13 * ph).sin() + air.pass(r.n(), 3000.0, 3.0) * 0.7) * (0.72 + 0.28 * pea) * edge(u, len, 0.012, 0.05) }) }
        "phone" => make(3.0, |t| [0.0, 1.55].iter().filter_map(|at| { let u = since(t, *at, 1.35)?; let beat = (u * 24.0).fract() / 24.0; Some([1040.0, 1310.0, 2730.0, 3920.0].iter().enumerate().map(|(i, f)| sin(*f, u) / (1.0 + i as f32 * 0.6)).sum::<f32>() * (0.25 + (-beat * 34.0).exp()) * edge(u, 1.35, 0.004, 0.35)) }).sum()),
        // Game
        "boom" => { let (mut a, mut b) = (0f32, 0f32); make(2.4, |t| { let k = 0.012 + 0.5 * (-t * 7.0).exp(); a += (r.n() - a) * k; b += (a - b) * k.max(0.05); ((b * 5.0 * (-t * 1.9).exp() + sin(34.0 + 50.0 * (-t * 9.0).exp(), t) * (-t * 3.2).exp()) * 1.8).tanh() * edge(t, 2.4, 0.001, 0.4) }) }
        "shot" => { let (mut lp, mut room) = (0f32, 0f32); make(0.8, |t| { let n = r.n(); lp += (n - lp) * (0.1 + 0.8 * (-t * 60.0).exp()); room += (n - room) * 0.07; ((lp * 3.0 * (-t * 28.0).exp() + sin(120.0 * (-t * 14.0).exp() + 45.0, t) * (-t * 22.0).exp() + room * 1.4 * (-t * 6.5).exp()) * 1.6).tanh() * edge(t, 0.8, 0.0006, 0.2) }) }
        "reload" => { let mut rings: [Ring; 3] = Default::default(); make(1.05, |t| { let hit: f32 = [(0.0, 0.8, 0.004), (0.05, 0.4, 0.003), (0.36, 1.0, 0.006), (0.66, 0.7, 0.003), (0.76, 1.2, 0.006)].iter().filter_map(|&(at, v, d)| { let u = since(t, at, 0.06)?; Some(v * (-u / d).exp()) }).sum();
            let slide = since(t, 0.62, 0.12).map_or(0.0, |u| edge(u, 0.12, 0.03, 0.03) * 0.09); let s = r.n() * (hit + slide); rings[0].pass(s, 1700.0, 5.0) + rings[1].pass(s, 3300.0, 8.0) + 0.7 * rings[2].pass(s, 620.0, 3.0) }) }
        "teleport" => { let mut air = Ring::default(); make(1.6, |t| { let up = (t / 1.0).min(1.0); ph += (180.0 + 1500.0 * up * up) / SR; let wob = 1.0 + 0.6 * sin(18.0 + 22.0 * up, t);
            let rise = since(t, 0.0, 1.05).map_or(0.0, |u| ((TAU * ph).sin() * wob * 0.5 + air.pass(r.n(), 500.0 + 4500.0 * up, 3.0) * 0.9) * edge(u, 1.05, 0.25, 0.06));
            rise + [1568.0, 2093.0, 2637.0].iter().enumerate().filter_map(|(i, f)| Some(bell(*f, since(t, 1.0 + i as f32 * 0.045, 0.6)?, 0.14) * 0.6)).sum::<f32>() }) }
        "heart" => make(2.9, |t| (0..6).filter_map(|i| { let u = since(t, (i / 2) as f32 * 0.92 + (i % 2) as f32 * 0.27, 0.3)?; let (f, v) = if i % 2 == 0 { (58.0, 1.0) } else { (74.0, 0.7) }; Some((sin(f + 45.0 * (-u * 40.0).exp(), u) + 0.5 * sin(f * 2.0, u) + 0.6 * sin(f * 3.0, u) + 0.7 * sin(f * 4.0, u) + 0.5 * sin(f * 5.0, u)) * v * (u / 0.008).min(1.0) * (-u * 15.0).exp()) }).sum()),
        _ => return None,
    };
    let (mut last, mut y) = (0f32, 0f32); for v in &mut x { y = *v - last + y * 0.9974; last = *v; *v = y; } // nothing below 20 Hz
    // As loud as each other where they sound; the few peaks above that are bent, not cut.
    let mut e: Vec<f32> = x.chunks(960).map(|c| c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).collect(); e.sort_by(|a, b| b.total_cmp(a)); e.truncate((e.len() / 4).max(1));
    let g = LOUD / (e.iter().sum::<f32>() / e.len() as f32).sqrt().max(1e-6); let n = x.len();
    for (i, v) in x.iter_mut().enumerate() { let w = *v * g; *v = if w.abs() > 0.5 { w.signum() * (0.5 + 0.42 * ((w.abs() - 0.5) / 0.42).tanh()) } else { w } * ((n - i) as f32 / 480.0).min(1.0) * (i as f32 / 24.0).min(1.0); }
    Some(x)
}

#[cfg(test)]
mod tests {
    /// Every group of the soundboard in the interface is played from here or from `sounds.rs`.
    #[test]
    fn all_clean_and_as_loud_as_each_other() {
        for n in super::NAMES {
            let x = super::clip(n).unwrap(); let peak = x.iter().fold(0f32, |m, v| m.max(v.abs())); let mean = x.iter().sum::<f32>() / x.len() as f32;
            let best = x.chunks(9600).map(crate::dsp::rms_db).fold(-99f32, f32::max);
            assert!(x.iter().all(|v| v.is_finite()) && (0.15..0.93).contains(&peak) && mean.abs() < 0.02 && (-19.0..-8.0).contains(&best) && x.last().unwrap().abs() < 0.01 && x[0].abs() < 0.2 && x.len() <= 48000 * 4, "{n}: peak {peak}, mean {mean}, {best} dB");
        }
        assert!(super::clip("nothing").is_none());
    }
}
