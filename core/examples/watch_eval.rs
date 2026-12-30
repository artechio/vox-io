//! When the canceller steps aside, and when it is back. Usage: watch_eval <stereo.wav: microphone left, speaker right>… [shout=<second>]
//! With "shout" the user is 15 dB louder for a second from there on.
use voxio_core::{decode::load_clip, echo::EchoWatch};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let at = a.iter().find_map(|x| x.strip_prefix("shout=")).and_then(|x| x.parse::<usize>().ok());
    for p in a.iter().filter(|x| !x.starts_with("shout=")) {
        let d = load_clip(p, 120).unwrap(); let (mut w, mut was, mut l) = (EchoWatch::new(), true, vec![]);
        // Twice over, for a talk that is long enough.
        let n = d.len() / 960; let mut r = 9u32; for k in 0..n * 2 { let c = &d[(k % n) * 960..][..960]; w.far(&c.iter().skip(1).step_by(2).copied().collect::<Vec<_>>()); let s = at.is_some_and(|s| (s * 100..s * 100 + 100).contains(&k)); let x: Vec<f32> = c.iter().step_by(2).map(|v| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; if s { v + (r as f32 / u32::MAX as f32 - 0.5) * 0.9 } else { *v } }).collect(); let on = w.near(&x); if on != was { l.push(format!("{}{:.0}s", if on { "+" } else { "-" }, k as f32 / 100.0)); was = on; } }
        println!("{} {} {:.0} dB", p.rsplit('/').next().unwrap(), l.join(" "), w.level());
    }
}
