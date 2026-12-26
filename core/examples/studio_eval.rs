//! The microphone path without and with the studio voice. Usage: studio_eval <in> <without.wav> <with.wav>
use voxio_core::{audio::*, studio::Studio};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let x: Vec<f32> = voxio_core::decode::load_clip(&a[1], 40).unwrap().chunks_exact(2).map(|c| c[0]).collect();
    let mut c = Cleaner::new(&AudioCfg::default()); c.moved(true); let mut s = Studio::default(); let (mut p, mut q) = (vec![], vec![]); let mut t = 0.0;
    for b in x.chunks_exact(480) {
        let mut f = [0f32; 480]; f.copy_from_slice(b); c.far(&[0.0; 480]); let vad = c.near(&mut f).1; p.extend(f.iter().flat_map(|v| [*v, *v]));
        let i = std::time::Instant::now(); s.run(&mut f, vad > 0.6); t += i.elapsed().as_secs_f32(); q.extend(f.iter().flat_map(|v| [soft(*v), soft(*v)]));
    }
    println!("{:.2} % of one core", t / x.len() as f32 * 48000.0 * 100.0); for (o, d) in [(&a[2], p), (&a[3], q)] { voxio_core::decode::write_wav(std::path::Path::new(o), &d, 2).unwrap(); }
}
fn soft(v: f32) -> f32 { voxio_core::dsp::soft_clip(v) }
