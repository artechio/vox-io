//! Me and other people taking turns: how much of each gets through? Usage: gate_eval <speakers dir>
use voxio_core::{audio::{AudioCfg, Cleaner, FRAME}, decode::load_clip, voicecmd::*};
use std::collections::BTreeMap;
fn main() {
    let mut spk: BTreeMap<String, Vec<Vec<f32>>> = BTreeMap::new();
    for d in std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().flatten().filter(|d| d.path().is_dir()) {
        let mut f: Vec<_> = std::fs::read_dir(d.path()).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "flac")).collect(); f.sort();
        spk.insert(d.file_name().into_string().unwrap(), f.iter().map(|p| { let mut x: Vec<f32> = load_clip(p.to_str().unwrap(), 15).unwrap().chunks_exact(2).map(|c| c[0]).collect();
            let e = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt(); for v in x.iter_mut() { *v *= 0.06 / e; } x }).collect());
    }
    let names: Vec<_> = spk.keys().cloned().collect();
    let cfg = AudioCfg { agc: false, echo: false, ..Default::default() };
    for (label, gain) in [("as loud as me", 1.0f32), ("6 dB quieter", 0.5), ("12 dB quieter (TV across the room)", 0.25)] {
        let (mut mi, mut mo, mut oi, mut oo, mut dly) = (0u32, 0u32, 0u32, 0u32, vec![]); let mut late = [0u32; 2]; let mut early = [0u32; 2]; let mut cnt = [0u32; 2];
        for (a, n) in names.iter().enumerate() {
            let mut c = Cleaner::new(&cfg); let mut en = Enrol::default(); let mut me = None;
            'e: for clip in spk[n][..5].iter().cycle().take(25) { for f in clip.chunks_exact(FRAME) { let mut b: [f32; FRAME] = f.try_into().unwrap(); let (db, v) = c.near(&mut b); me = en.push(&c.clean, db, v); if me.is_some() { break 'e; } } }
            let me = me.expect("enrol"); if gain == 1.0 { print!("{:.2} ", me.thr); } let mut g = Gate::new(); g.moved(Some(me.db));
            for k in 0..5 {
                let o = &spk[&names[(a + 1 + k) % names.len()]][k];
                for (mine, clip, gn) in [(true, &spk[n][5 + k % 4], 1.0), (false, o, gain)] {
                    let mut first = None; let mut t = 0; let mut pend = 0u32;
                    for f in clip[..].chunks_exact(FRAME).chain(std::iter::repeat_n(&[0f32; FRAME][..], if k % 2 == 0 { 0 } else { 60 })) {
                        let mut b = [0f32; FRAME]; for i in 0..FRAME { b[i] = f[i] * gn; }
                        let (db, v) = c.near(&mut b); let w = g.push(&me, &c.clean, db, v);
                        if v > 0.5 && db > -58.0 { t += 1; let pass = w == Who::Mine || w == Who::Unsure && g.trusted();
                            if w == Who::Unsure && !pass { pend += 1; } else { if w == Who::Mine { if mine { mo += pend } else { oo += pend; late[k % 2] += pend; } } pend = 0; }
                            if mine { mi += 1; mo += pass as u32; if pass && first.is_none() { first = Some(t); } } else { oi += 1; oo += pass as u32; let g = k % 2; cnt[g] += 1; if t < 150 { early[g] += pass as u32 } else { late[g] += pass as u32 } } }
                    }
                    if mine { dly.push(first.unwrap_or(999)); }
                }
            }
        }
        println!("   others: no pause: first 1.5 s {:.0}%, later {:.0}% | after a pause: first 1.5 s {:.0}%, later {:.0}%", early[0] as f32 / cnt[0] as f32 * 100.0, late[0] as f32 / cnt[0] as f32 * 100.0, early[1] as f32 / cnt[1] as f32 * 100.0, late[1] as f32 / cnt[1] as f32 * 100.0);
        dly.sort(); println!("{label}: my voice through {:.1}% (held part replayed), others through {:.1}%; time to recognise me: median {} ms, p90 {} ms", mo as f32 / mi as f32 * 100.0, oo as f32 / oi as f32 * 100.0, dly[dly.len() / 2] * 10, dly[dly.len() * 9 / 10] * 10);
    }
}
