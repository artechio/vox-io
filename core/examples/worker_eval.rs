//! The real microphone thread, end to end: learn a voice, then see who gets sent. Usage: worker_eval <speakers dir> <me> <other>
use hamseda_core::{audio::*, decode::load_clip, voicecmd::Job};
use std::{sync::{atomic::Ordering::Relaxed, Arc}, time::Duration};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let clips = |s: &str| -> Vec<Vec<f32>> { let mut f: Vec<_> = std::fs::read_dir(format!("{}/{s}", a[1])).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "flac")).collect(); f.sort();
        f.iter().map(|p| { let mut x: Vec<f32> = load_clip(p.to_str().unwrap(), 12).unwrap().chunks_exact(2).map(|c| c[0]).collect(); let e = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt(); for v in x.iter_mut() { *v *= 0.06 / e; } x }).collect() };
    let (me, ot) = (clips(&a[2]), clips(&a[3]));
    let sh = Shared::new(AudioCfg { only_me: std::env::var("OFF").is_err(), ..Default::default() });
    let _ = sh.emit.set(Arc::new(|n, v| if v["what"] != "learning" { println!("  event {n} {v}") }));
    *sh.job.lock().unwrap() = Job::Enrol;
    let (tx, rx) = std::sync::mpsc::sync_channel(4); let (otx, mut orx) = tokio::sync::mpsc::channel(100000); *sh.sink.lock().unwrap() = Some(otx);
    { let s = sh.clone(); std::thread::spawn(move || mic_worker(s, rx)); }
    let mut play = |x: &[f32]| { for c in x.chunks(480) { tx.send(c.to_vec()).unwrap(); } for _ in 0..80 { tx.send(vec![0.0; 480]).unwrap(); } std::thread::sleep(Duration::from_millis(60)); let mut n = 0; while orx.try_recv().is_ok() { n += 1; } n as f32 * 0.02 };
    let mut s = 0.0; for c in me[..5].iter().cycle().take(25) { if *sh.job.lock().unwrap() == Job::None { break; } s += play(c); }
    println!("sent while learning: {s:.1}s, learned: {}", sh.voice.lock().unwrap().me.is_some());
    for i in 5..8 { println!("me    {:.1}s spoken -> {:.1}s sent", me[i].len() as f32 / 48000.0, play(&me[i])); println!("other {:.1}s spoken -> {:.1}s sent (who {})", ot[i].len() as f32 / 48000.0, play(&ot[i]), sh.who.load(Relaxed)); }
}
