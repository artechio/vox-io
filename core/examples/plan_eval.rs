//! Reads templates of Discord by their links, as the app does: `cargo run -p voxio-core --example plan_eval -- discord.new/…`. With `--json` as the page gets them.
fn main() {
    let (json, links): (Vec<_>, Vec<_>) = std::env::args().skip(1).partition(|a| a == "--json");
    for l in links { match voxio_core::plans::from_link(&l) {
        Err(e) => println!("{l}: {e}"),
        Ok(p) if !json.is_empty() => println!("{}", serde_json::to_string(&p).unwrap()),
        Ok(p) => { println!("{l}: {} ({})", p.en, p.about.en); for r in &p.rooms { println!("   {:?} {} {}", r.kind, r.en, r.max); } println!("   groups: {}", p.groups.iter().map(|g| g.en.as_str()).collect::<Vec<_>>().join(", ")); }
    } }
}
