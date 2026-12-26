//! Asks the real site: `find_eval <folder> [words…]`. Lists what is found and says how loud the first clips are before and after.
use voxio_core::{decode, dsp::rms_db, find};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let dir = std::path::PathBuf::from(&a[0]); let qs = if a.len() > 1 { a[1..].to_vec() } else { vec![String::new()] };
    for q in qs { for page in 1..=2 { match find::search(&q, page) {
        Err(e) => println!("{q:?} {page}: {e:#}"),
        Ok(l) => { println!("{q:?} page {page}: {} found", l.len()); for f in l.iter().take(if page == 1 { 4 } else { 1 }) {
            let r = find::fetch(&f.url, &dir).and_then(|p| Ok((decode::load_clip(&p.to_string_lossy(), 60)?, find::clip(&p)?)));
            let top = |x: &[f32]| x.chunks(9600).map(rms_db).fold(-99f32, f32::max);
            match r { Ok((x, y)) => println!("  {:<50} {:>5.1} s  {:>6.1} -> {:>6.1} dB", f.name, y.len() as f32 / 96000.0, top(&x), top(&y)), Err(e) => println!("  {} FAILED {e:#}", f.name) }
        } } } } }
}
