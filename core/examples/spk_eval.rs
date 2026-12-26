//! How well do short stretches of speech separate speakers? Usage: spk_eval <dir with one folder per speaker>
use hamseda_core::{audio::{AudioCfg, Cleaner, FRAME}, decode::load_clip, voiceid::*};
use std::{collections::BTreeMap, time::Instant};
fn main() {
    let mut spk: BTreeMap<String, Vec<Vec<f32>>> = BTreeMap::new();
    for d in std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().flatten().filter(|d| d.path().is_dir()) {
        let mut f: Vec<_> = std::fs::read_dir(d.path()).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "flac")).collect(); f.sort();
        let clips = f.iter().map(|p| {
            let x: Vec<f32> = load_clip(p.to_str().unwrap(), 20).unwrap().chunks_exact(2).map(|c| c[0]).collect();
            let mut c = Cleaner::new(&AudioCfg { agc: false, echo: false, ..Default::default() }); let mut o = vec![];
            for f in x.chunks_exact(FRAME) { let mut b: [f32; FRAME] = f.try_into().unwrap(); let (db, v) = c.near(&mut b); if v > 0.5 && db > -55.0 { o.extend(b); } } o
        }).collect(); spk.insert(d.file_name().into_string().unwrap(), clips);
    }
    let names: Vec<_> = spk.keys().cloned().collect(); println!("{} speakers", names.len());
    // enrol on the first three clips, test on the rest
    let enrol = |cs: &[Vec<f32>]| { let mut m = [0f32; DIM]; for c in cs { let mut l = Listener::new(); for f in c.chunks(FRAME) { l.push(f); if l.frames > 80 && l.frames % 20 == 0 { let e = l.embed(); for i in 0..DIM { m[i] += e[i]; } } } } norm(&mut m); m };
    let t = Instant::now(); let me: Vec<Embed> = names.iter().map(|n| enrol(&spk[n][..3])).collect();
    let secs: f32 = names.iter().map(|n| spk[n][..3].iter().map(|c| c.len()).sum::<usize>() as f32 / 48000.0).sum();
    println!("cost: {:.1}% of one core", t.elapsed().as_secs_f32() / secs * 100.0);
    for ms in [300usize, 500, 800, 1200, 1600] {
        let (mut own, mut oth, mut nown, mut noth) = (vec![], vec![], vec![], vec![]);
        for (s, n) in names.iter().enumerate() { for c in &spk[n][3..] { for seg in c.chunks_exact(48 * ms.max(800)) {
            let mut l = Listener::new(); l.push(&seg[..48 * ms]); let e = l.embed(); let sc: Vec<f32> = me.iter().map(|m| cos(&e, m)).collect();
            for k in 0..names.len() {
                // cohort: every speaker that is neither the target nor the one talking
                let mut co: Vec<f32> = (0..names.len()).filter(|j| *j != k && *j != s).map(|j| sc[j]).collect(); co.sort_by(|a, b| b.total_cmp(a));
                let z = sc[k] - co[..3].iter().sum::<f32>() / 3.0;
                if k == s { own.push(sc[k]); nown.push(z) } else { oth.push(sc[k]); noth.push(z) } } } } }
        let eer = |a: &mut Vec<f32>, b: &mut Vec<f32>| { a.sort_by(f32::total_cmp); b.sort_by(f32::total_cmp); let mut best = (9.0, 0.0, 0.0); for t in a.iter().chain(b.iter()) { let m = a.partition_point(|v| v < t) as f32 / a.len() as f32; let f = 1.0 - b.partition_point(|v| v < t) as f32 / b.len() as f32; if (m - f).abs() < best.0 { best = ((m - f).abs(), (m + f) / 2.0, *t); } } (best.1 * 100.0, best.2) };
        let r = eer(&mut own, &mut oth); let q = eer(&mut nown, &mut noth);
        println!("{ms} ms: raw EER {:.1}% @ {:.2} | cohort EER {:.1}% @ {:.2} | cohort own p5 {:.2} p50 {:.2}, other p50 {:.2} p95 {:.2} ({} trials)", r.0, r.1, q.0, q.1, nown[nown.len() / 20], nown[nown.len() / 2], noth[noth.len() / 2], noth[noth.len() * 19 / 20], nown.len());
    }
}
