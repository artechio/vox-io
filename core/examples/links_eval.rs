//! Are the ready-made sounds still there, and what are they like? `links_eval <folder> [file with the links]`, by default `ui/sounds.js`.
//! For each: seconds, silence before it starts, loudness before and after `even`. A link that is gone is named at the end.
use voxio_core::{decode, dsp::rms_db, find};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let dir = std::path::PathBuf::from(&a[0]);
    let text = std::fs::read_to_string(a.get(1).map_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/sounds.js"), |s| s)).unwrap(); let mut gone = vec![];
    for l in text.lines().filter_map(|l| Some(l.trim().strip_prefix("['")?.split_once('\'')?.0)) {
        let r = find::fetch(&format!("https://www.myinstants.com/media/sounds/{l}.mp3"), &dir).and_then(|p| Ok((decode::load_clip(&p.to_string_lossy(), 60)?, find::clip(&p)?)));
        let top = |x: &[f32]| x.chunks(9600).map(rms_db).fold(-99f32, f32::max);
        match r { Err(e) => { println!("{l}: {e:#}"); gone.push(l); } Ok((x, y)) => { let peak = y.iter().fold(0f32, |m, v| m.max(v.abs())); let quiet = y.iter().position(|v| v.abs() > peak * 0.05).unwrap_or(0);
            println!("{l:<52} {:>5.1} s  starts {:>4.2}  {:>6.1} -> {:>6.1} dB", x.len() as f32 / 96000.0, quiet as f32 / 96000.0, top(&x), top(&y)); } }
    }
    println!("{} gone {gone:?}", gone.len());
}
