//! The settings chosen for a recording. Usage: tune_eval <in, f32 48 kHz mono> <seconds of silence at the start> [threshold in use]. Prints the choice and which frames get out.
use voxio_core::{audio::AudioCfg, tune::*};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let x: Vec<f32> = std::fs::read(&a[1]).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let t = Take { x, from: (a[2].parse::<f32>().unwrap() * 48000.0) as usize, ..Default::default() }; let now = AudioCfg { threshold: a.get(3).map_or(-48.0, |v| v.parse().unwrap()), ..Default::default() }; let i = std::time::Instant::now(); let Some(c) = choose(&t, &now) else { return println!("somebody talked during the silence") }; let s = i.elapsed().as_secs_f32();
    let bits = |c: &AudioCfg| render(&t, c).chunks_exact(480).map(|f| if f.iter().any(|v| *v != 0.0) { '1' } else { '0' }).collect::<String>();
    println!("{}\n{s:.2}\n{}\n{}", serde_json::to_string(&c).unwrap(), bits(&now), bits(&AudioCfg { noise: c.noise.clone(), mode: c.mode.clone(), threshold: c.threshold, studio: true, ..now.clone() }));
}
