//! What "clear voice" does to a recording. Usage: clear_eval <in> <out.wav>
fn main() {
    let a: Vec<String> = std::env::args().collect(); let mut x = voxio_core::decode::load_clip(&a[1], 120).unwrap(); let mut c = voxio_core::clear::Clear::default();
    let t = std::time::Instant::now(); let n = x.len() / 960; for p in x.chunks_exact_mut(960) { c.run(p); }
    println!("{:.1} s, {:.2} % of one core", n as f32 / 100.0, t.elapsed().as_secs_f32() / n as f32 * 1e4); voxio_core::decode::write_wav(std::path::Path::new(&a[2]), &x, 2).unwrap();
}
