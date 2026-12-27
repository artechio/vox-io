//! Every setting of the microphone over one recording. Usage: auto_eval <in, f32 48 kHz mono> <out prefix>
use voxio_core::{audio::*, dsp::soft_clip, studio::Studio};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let x: Vec<f32> = std::fs::read(&a[1]).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    for noise in ["off", "normal", "strong"] { for agc in [false, true] { for studio in [false, true] {
        let mut c = Cleaner::new(&AudioCfg { noise: noise.into(), agc, echo: false, ..Default::default() }); let mut s = Studio::default(); let mut out = vec![];
        for b in x.chunks_exact(FRAME).chain(x.chunks_exact(FRAME)) { let mut f = [0f32; FRAME]; f.copy_from_slice(b); let vad = c.near(&mut f).1; if studio { s.run(&mut f, vad > 0.6); } out.extend(f.iter().flat_map(|v| soft_clip(*v).to_le_bytes())); }
        std::fs::write(format!("{}{noise}{}{}.f32", a[2], agc as u8, studio as u8), &out[out.len() / 2..]).unwrap();
    } } }
}
