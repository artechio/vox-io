//! The error log: kept short while it is written, stripped of private things before it is shown to anyone.
use std::{collections::HashMap, io::{self, Write}, net::{IpAddr, SocketAddr}};

const LINE: usize = 400;
const SAME: u32 = 3;

/// Cuts endless lines and drops the fourth and later copies of the same one.
pub struct Short<W> { to: W, seen: HashMap<String, u32> }
impl<W: Write> Short<W> { pub fn new(to: W) -> Self { Self { to, seen: HashMap::new() } } }
impl<W: Write> Write for Short<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let s = String::from_utf8_lossy(b);
        let s = s.trim_end();
        let mut cut: String = s.chars().take(LINE).collect();
        if cut.len() < s.len() { cut += " …"; }
        // The time in front differs, the rest says whether it is the same.
        let key = cut.split_once(' ').map_or("", |x| x.1).to_string();
        if self.seen.len() > 2000 { self.seen.clear(); }
        let n = self.seen.entry(key).or_insert(0);
        *n += 1;
        if *n <= SAME { writeln!(self.to, "{cut}{}", if *n == SAME { " (more like this are left out)" } else { "" })?; }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> { self.to.flush() }
}

const HARDWARE: &[&str] = &["microphone", "mic", "array", "speakers", "speaker", "headset", "headphones", "headphone", "earphone", "realtek", "usb", "audio", "high", "definition", "device", "hands-free", "stereo", "bluetooth", "intel", "smart", "sound", "technology", "digital", "microphones", "nvidia", "amd", "hdmi", "hyperx", "logitech", "razer", "steelseries", "corsair", "jbl", "sony", "airpods", "buds", "virtual", "cable", "line", "output", "input", "webcam", "camera", "r"];

/// Takes out addresses, Windows user names and whatever is listed in `secrets`.
pub fn clean(log: &str, secrets: &[String]) -> String {
    let mut s = log.to_string();
    let mut list: Vec<&String> = secrets.iter().filter(|x| x.chars().count() > 2).collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.len()));
    for x in list { s = s.replace(x.as_str(), "[hidden]"); }
    let mut out = String::with_capacity(s.len());
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String| {
        let t = w.trim_matches(|c| c == '.' || c == ':');
        let ip = t.parse::<IpAddr>().is_ok_and(|_| t.len() > 6) || t.parse::<SocketAddr>().is_ok() || t.rsplit_once(':').is_some_and(|(a, _)| a.parse::<std::net::Ipv4Addr>().is_ok());
        if ip { out.push_str("[address]"); } else { out.push_str(w); }
        w.clear();
    };
    for c in s.chars() { if c.is_ascii_hexdigit() || c == '.' || c == ':' { word.push(c); } else { flush(&mut word, &mut out); out.push(c); } }
    flush(&mut word, &mut out);
    let mut r = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(i) = rest.to_ascii_lowercase().find("\\users\\") {
        let at = i + 7;
        r.push_str(&rest[..at]); r.push_str("[user]");
        rest = &rest[at..];
        rest = &rest[rest.find(|c| c == '\\' || c == '"' || c == '\n').unwrap_or(rest.len())..];
    }
    r += rest;
    // Earphones are often called after their owner ("Sara's AirPods", "AirPods von Sara"). Only words that name hardware stay.
    r.split_inclusive('\n').map(|l| {
        // Up to 0.20.2 the microphone check wrote the name too, between "; " and the rate.
        let old = || { let k = l.find(" mic check: ")?; let a = k + l[k..].find("; ")? + 2; let e = a + l[a..].find(" Hz")?; Some((a, a + l[a..e].rfind(" at ")?)) };
        let Some((a, b)) = [" mic: ", " speaker: "].iter().find_map(|k| l.find(k).map(|i| i + k.len())).and_then(|a| Some((a, a + l[a..].rfind(" at ")?))).or_else(old) else { return l.to_string() };
        let name: Vec<&str> = l[a..b].split_whitespace().map(|w| { let t = w.trim_matches(|c: char| !c.is_alphanumeric()); if t.chars().all(|c| c.is_ascii_digit()) || HARDWARE.contains(&t.to_lowercase().as_str()) { t } else { "…" } }).filter(|t| !t.is_empty()).collect();
        format!("{}{}{}", &l[..a], name.join(" "), &l[b..])
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_log_stays_short() {
        let mut o = vec![];
        { let mut w = Short::new(&mut o); for i in 0..9 { w.write_all(format!("2026-01-01T00:00:0{i}Z  WARN x: same\n").as_bytes()).unwrap(); } w.write_all(format!("t  WARN {}\n", "PermList ".repeat(9000)).as_bytes()).unwrap(); }
        let s = String::from_utf8(o).unwrap();
        assert_eq!(s.lines().count(), 4); assert!(s.len() < 1000 && s.contains("left out"));
    }
    #[test]
    fn nothing_private_leaves() {
        let s = clean("2026-12-26T02:14:19.289530Z WARN Vox I/O 0.10.0 to voice.example.org:9987 (203.0.113.7:9987, 203.0.113.9) [2001:db8::1]:9987 file \"C:\\Users\\Some One\\AppData\\x\" by Nick", &["voice.example.org".into(), "Nick".into()]);
        for x in ["example", "203.", "2001:", "Some One", "Nick"] { assert!(!s.contains(x), "{x} in {s}"); }
        for n in ["Headset (Sara One's AirPods)", "AirPods von Sara", "Sara Buds", "Headphones (James' AirPods)"] {
            let d = clean(&format!("t WARN mic: {n} at 16000 Hz, 1 channels, f32\n"), &[]);
            assert!(!d.contains("Sara") && !d.contains("James") && !d.contains("One") && d.ends_with(" at 16000 Hz, 1 channels, f32\n"), "{d}");
        }
        let d = clean("t WARN mic check: ok, peak -9 dB, 0 clipped, talked 300 of 700; Headset (Sara One's AirPods) at 16000 Hz; levels unknown\n", &[]);
        assert!(!d.contains("Sara") && !d.contains("One") && d.contains("peak -9 dB, 0 clipped, talked 300 of 700; Headset") && d.ends_with("AirPods at 16000 Hz; levels unknown\n"), "{d}");
        let new = "t WARN mic check: ok, peak -9 dB, 0 clipped, talked 300 of 700; 16000 Hz; levels unknown\n"; assert_eq!(clean(new, &[]), new);
        assert!(clean("t WARN mic: Microphone Array (Realtek High Definition Audio) at 48000 Hz, 2 channels, f32", &[]).contains("mic: Microphone Array Realtek High Definition Audio at 48000"));
        assert!(s.contains("02:14:19.289530Z") && s.contains("0.10.0") && s.contains("\\AppData\\x"), "{s}");
    }
}
