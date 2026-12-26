//! What the echo switch does to real speech. Usage: echo_eval <near.wav> <far.wav> <echo dB, or none> <out.wav> [always]
//! "always" is the canceller without the switch, as up to 0.10.
use voxio_core::{audio::*, decode::{load_clip, write_wav}};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let mono = |p: &str| -> Vec<f32> { load_clip(p, 60).unwrap().chunks_exact(2).map(|c| c[0]).collect() };
    let level = |mut x: Vec<f32>, db: f32| { let e = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt(); let g = 10f32.powf(db / 20.0) / e; for v in x.iter_mut() { *v *= g; } x };
    let (near, far) = (level(mono(&a[1]), -25.0), level(mono(&a[2]), -20.0)); let g = a[3].parse::<f32>().map(|d| 10f32.powf(d / 20.0)).unwrap_or(0.0); let d = 48 * 70;
    let mut c = Cleaner::new(&AudioCfg { agc: false, ..Default::default() }); if a.get(5).is_some() { c.always(); }
    let (mut o, mut on) = (vec![], None);
    for i in 0..near.len() / FRAME { let at = |k: isize| if k < 0 { 0.0 } else { far[k as usize % far.len()] };
        let f: Vec<f32> = (0..FRAME).map(|j| at((i * FRAME + j) as isize)).collect(); c.far(&f);
        let mut x: [f32; FRAME] = std::array::from_fn(|j| { let k = i * FRAME + j; near[k] + g * (at(k as isize - d as isize) + 0.4 * at(k as isize - d as isize - 700)) }); c.near(&mut x); o.extend(x);
        if on.is_none() && c.echo() { on = Some(i as f32 / 100.0); } }
    write_wav(std::path::Path::new(&a[4]), &o, 1).unwrap(); println!("echo {} noticed {on:?}", a[3]);
}
