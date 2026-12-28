//! The app's own sounds one after the other in a wav, to be listened to: `notes_eval <file.wav>`. Loudness and peak of each are printed.
use voxio_core::{decode, dsp::rms_db, sounds};
fn main() {
    let mut all = vec![];
    for n in ["on", "join", "leave", "friend", "pm", "chat", "poke", "mute", "unmute", "deaf", "undeaf", "off"] {
        let x = sounds::note(n).unwrap(); println!("{n:<8}{:>5.2} s {:>6.1} dB, peak {:.2}", x.len() as f32 / 96000.0, x.chunks(9600).map(rms_db).fold(-99.0, f32::max), x.iter().fold(0f32, |m, v| m.max(v.abs())));
        all.extend(x); all.extend(vec![0.0; 48000]);
    }
    decode::write_wav(std::env::args().nth(1).unwrap().as_ref(), &all, 2).unwrap();
}
