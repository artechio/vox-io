//! Spoken commands on recorded two-word phrases. Usage: cmd_eval <fsdd recordings dir>
use hamseda_core::{audio::{AudioCfg, Cleaner, FRAME}, decode::load_clip, voicecmd::*};
use std::collections::BTreeMap;
fn main() {
    let dir = std::env::args().nth(1).unwrap(); let cfg = AudioCfg { agc: false, echo: false, noise: "off".into(), ..Default::default() };
    let word = |s: &str, d: usize, i: usize| -> Vec<f32> { load_clip(&format!("{dir}/{d}_{s}_{i}.wav"), 3).unwrap().chunks_exact(2).map(|c| c[0]).collect() };
    let utter = |s: &str, ds: &[usize], i: usize| -> Option<Template> {
        let mut x: Vec<f32> = vec![0.0; 9600]; for (k, d) in ds.iter().enumerate() { x.extend(word(s, *d, (i + k * 7) % 50)); x.extend([0.0; 1920]); } 
        let e = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt(); for v in x.iter_mut() { *v *= 0.05 / e; } x.extend(vec![0.0; 48000]);
        let mut c = Cleaner::new(&cfg); let mut sp = Spotter::new(); let mut r = None;
        for f in x.chunks_exact(FRAME) { let mut b: [f32; FRAME] = f.try_into().unwrap(); let (db, v) = c.near(&mut b); if let Some(t) = sp.push(&c.clean, db, v) { r = Some(t); } } r };
    let cmds: Vec<Vec<usize>> = vec![vec![7, 3, 1], vec![2, 9, 4], vec![5, 8, 0], vec![6, 1, 7]];
    let (mut ok, mut wrong, mut tot, mut fa, mut ftot, mut seg) = (0, 0, 0, 0, 0, 0);
    for s in ["jackson", "nicolas", "theo", "yweweler", "george", "lucas"] {
        let mut m = BTreeMap::new(); for (k, c) in cmds.iter().enumerate() { m.insert(k.to_string(), (0..3).filter_map(|i| utter(s, c, i)).collect::<Vec<_>>()); }
        print!("{s}: spreads {:?} ", m.values().map(|t| (spread(t) * 100.0).round() / 100.0).collect::<Vec<_>>());
        let (o0, f0) = (ok, fa);
        for (k, c) in cmds.iter().enumerate() { for i in 5..20 { tot += 1; match utter(s, c, i) { None => seg += 1, Some(u) => match matches(&m, &u) { Some(r) if r == k.to_string() => ok += 1, Some(_) => wrong += 1, _ => {} } } } }
        for i in 0..150usize { let p = [i * 7 % 10, i * 3 % 10, (i / 10 + i) % 10]; let q = &p[..1 + i % 3]; if cmds.iter().any(|c| c == q) { continue; } ftot += 1; if let Some(u) = utter(s, q, 20 + i % 30) { if matches(&m, &u).is_some() { fa += 1; } } }
        println!("recognised {}/60, false alarms {}/150", ok - o0, fa - f0);
    }
    println!("recognised {ok}/{tot}, wrong command {wrong}, not segmented {seg}, false alarms {fa}/{ftot}");
}
