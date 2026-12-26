//! What becomes of a voice louder than full scale. Usage: over_eval <in> <peak in dB> <before.wav> <after.wav>
use voxio_core::audio::*;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let x: Vec<f32> = voxio_core::decode::load_clip(&a[1], 20).unwrap().chunks_exact(2).map(|c| c[0]).collect();
    let k = 10f32.powf(a[2].parse::<f32>().unwrap() / 20.0) / x.iter().fold(0f32, |m, v| m.max(v.abs()));
    for (keep, out) in [(false, &a[3]), (true, &a[4])] {
        let mut c = Cleaner::new(&AudioCfg::default()); c.moved(true); let mut u = Under::default(); let mut o = vec![];
        for p in x.chunks_exact(480) { let mut f = [0f32; 480]; for (d, s) in f.iter_mut().zip(p) { *d = s * k; } if keep { u.run(&mut f); } c.far(&[0.0; 480]); c.near(&mut f); o.extend(f.iter().flat_map(|v| [*v, *v])); }
        voxio_core::decode::write_wav(std::path::Path::new(out), &o, 2).unwrap();
    }
}
