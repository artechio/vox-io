//! File / stream decoding to 48 kHz interleaved stereo.
use crate::dsp::Resampler;
use anyhow::{anyhow, bail, Result};
use std::cell::Cell;
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Mutex};
use symphonia::core::{
    audio::SampleBuffer, codecs::{Decoder, CODEC_TYPE_NULL}, errors::Error as SErr,
    formats::{FormatReader, SeekMode, SeekTo}, io::{MediaSource, MediaSourceStream}, meta::MetadataOptions, probe::Hint, units::Time,
};

/// Looking for the next sound can go on for ever in what a server sends without an end. So it ends here: when nobody wants it any more, or after
/// this much without any sound (pictures in front of a song are large).
const DRY: u64 = 16 << 20;
#[derive(Clone, Default)]
struct Leash { stop: Arc<AtomicBool>, dry: Arc<AtomicU64>, /** On the way to a place in the song: a lot goes by without a sound. */ far: Arc<AtomicBool>, /** The line broke off: this is not the end of the song. */ broke: Arc<AtomicBool> }
/// The last one: a radio, which has no end of its own.
struct HttpSource(Mutex<Box<dyn Read + Send + Sync>>, Leash, bool);
impl Read for HttpSource {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.1.stop.load(Relaxed) || self.1.dry.load(Relaxed) > DRY * if self.1.far.load(Relaxed) { 32 } else { 1 } { return Err(std::io::Error::other("enough")); }
        let r = self.0.get_mut().unwrap().read(b); if matches!(&r, Err(e) if e.kind() != std::io::ErrorKind::Interrupted) || (self.2 && matches!(r, Ok(0)) && !b.is_empty()) { self.1.broke.store(true, Relaxed); }
        let n = r?; self.1.dry.fetch_add(n as u64, Relaxed); Ok(n)
    }
}
impl Seek for HttpSource {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> { Err(std::io::ErrorKind::Unsupported.into()) }
}
impl MediaSource for HttpSource {
    fn is_seekable(&self) -> bool { false }
    fn byte_len(&self) -> Option<u64> { None }
}

thread_local! { /** This thread is reading a sound. */ static INSIDE: Cell<bool> = const { Cell::new(false) }; }
/// The decoders panic at many places when a file or a radio is damaged. That is the end of this sound and not of the talk: `None`.
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    let was = INSIDE.replace(true); let r = catch_unwind(AssertUnwindSafe(f)); INSIDE.set(was); r.ok() // whoever gets `None` must not use what `f` was working on again
}
/// A panic anywhere else ends the app at once, as `panic = "abort"` would: a thread that is gone alone leaves half an app and locks nobody can open.
pub fn only_there() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { let old = std::panic::take_hook(); std::panic::set_hook(Box::new(move |i| {
        if INSIDE.try_with(Cell::get).unwrap_or(false) { tracing::warn!("a damaged sound, line {}", i.location().map_or(0, |l| l.line())); return; }
        crate::troubles::fell(&i.to_string()); old(i); if !cfg!(debug_assertions) { std::process::abort(); }
    })); });
}

pub struct Source {
    fmt: Box<dyn FormatReader>,
    dec: Box<dyn Decoder>,
    track: u32,
    rs: Option<(u32, Resampler)>,
    leash: Leash,
    pub duration: Option<f32>,
    /// A radio: it goes on where it is now, and nobody can wind it.
    pub live: bool,
    /// A link without its size: most likely a song, but a radio that does not say so looks the same.
    pub loose: bool,
    /// New beginnings within the file since the last sound.
    anew: u32,
    /// The decoder fell over it: nothing more comes.
    dead: bool,
}
/// The track that can be heard, how long it is, and what decodes it.
fn sound(fmt: &dyn FormatReader) -> Result<(u32, Option<f32>, Box<dyn Decoder>)> {
    let t = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
        .ok_or_else(|| anyhow!("not-audio"))?;
    let duration = match (t.codec_params.n_frames, t.codec_params.sample_rate) {
        (Some(n), Some(r)) => Some(n as f32 / r as f32).filter(|d| *d > 0.0), _ => None };
    Ok((t.id, duration, symphonia::default::get_codecs().make(&t.codec_params, &Default::default())?))
}

pub fn is_url(s: &str) -> bool { s.starts_with("http://") || s.starts_with("https://") }

impl Source {
    pub fn open(loc: &str) -> Result<Self> { Self::probe(loc, symphonia::default::get_probe(), None, Leash::default()) }
    /// A song for the bot, given up as soon as `stop` is set. `care`: a stranger named it.
    pub fn song(loc: &str, care: bool, stop: Arc<AtomicBool>) -> Result<Self> { let l = Leash { stop, ..Default::default() }; if care { Self::stranger(loc, l) } else { Self::probe(loc, symphonia::default::get_probe(), None, l) } }
    /// A link somebody wrote into the chat. Only MP3, the kind least can go wrong with, and only from the
    /// internet: nobody gets to knock at this computer or at the others in the house that way. (Many routers answer inside to the address they have
    /// outside, too; that one cannot be known here.)
    fn stranger(loc: &str, l: Leash) -> Result<Self> { if !is_url(loc) { bail!("not a link"); } Self::probe(loc, &mp3(), Some(outside), l) }
    fn probe(loc: &str, probe: &symphonia::core::probe::Probe, who: Option<fn(&str) -> std::io::Result<Vec<SocketAddr>>>, leash: Leash) -> Result<Self> {
        let mut hint = Hint::new(); let (mut radio, mut sized) = (false, true);
        let src: Box<dyn MediaSource> = if is_url(loc) {
            let b = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(8)).timeout_read(std::time::Duration::from_secs(15));
            let agent = match who { Some(f) => b.resolver(f), None => b }.build(); // asked again for every place it is sent on to
            let r = agent.get(loc).set("User-Agent", "VoxIO/0.8").call().map_err(|e| anyhow!("http: {e}"))?;
            match r.content_type() {
                "audio/mpeg" | "audio/mp3" => { hint.with_extension("mp3"); }
                "audio/aac" | "audio/aacp" => { hint.with_extension("aac"); }
                "application/ogg" | "audio/ogg" => { hint.with_extension("ogg"); }
                t if t.starts_with("text/") => bail!("not-audio"),
                _ => {}
            }
            radio = r.headers_names().iter().any(|h| h.starts_with("icy-")); sized = r.header("content-length").is_some(); radio &= !sized;
            Box::new(HttpSource(Mutex::new(r.into_reader()), leash.clone(), radio))
        } else {
            if let Some(e) = Path::new(loc).extension().and_then(|e| e.to_str()) { hint.with_extension(e); }
            Box::new(std::fs::File::open(loc)?)
        };
        let mss = MediaSourceStream::new(src, Default::default());
        let (fmt, (track, duration, dec)) = guard(|| -> Result<_> { let fmt = probe.format(&hint, mss, &Default::default(), &MetadataOptions::default())?.format; let s = sound(&*fmt)?; Ok((fmt, s)) }).ok_or_else(|| anyhow!("not-audio"))??;
        Ok(Self { track, dec, fmt, rs: None, leash, duration, live: radio, loose: !sized && !radio, anew: 0, dead: false })
    }
    /// Whether `next` said no because the line broke off.
    pub fn broke(&self) -> bool { self.leash.broke.load(Relaxed) && !self.leash.stop.load(Relaxed) }
    /// Another piece begins within the file, as a radio in Ogg does with every song. The length was only that of the first.
    fn again(&mut self) -> bool {
        self.anew += 1; if self.anew > 8 { return false; }
        let Ok((track, _, dec)) = sound(&*self.fmt) else { return false }; (self.track, self.dec, self.rs, self.duration) = (track, dec, None, None); true
    }

    /// Goes on from there, or says that it cannot; then it has to be opened again. Where it is now, in seconds.
    pub fn seek(&mut self, to: f32) -> Option<f32> {
        if self.dead || self.duration.is_some_and(|d| to >= d) { return None; }
        guard(|| self.go(to)).unwrap_or_else(|| { self.dead = true; None })
    }
    fn go(&mut self, to: f32) -> Option<f32> {
        self.leash.far.store(true, Relaxed); let at = self.fmt.seek(SeekMode::Accurate, SeekTo::Time { time: Time::from(f64::from(to)), track_id: Some(self.track) }); self.leash.far.store(false, Relaxed); self.leash.dry.store(0, Relaxed); let at = at.ok()?; self.dec.reset(); self.rs = None;
        let t = self.fmt.tracks().iter().find(|t| t.id == self.track)?; Some(t.codec_params.time_base.map_or(to, |b| { let t = b.calc_time(at.actual_ts); t.seconds as f32 + t.frac as f32 }))
    }

    /// Appends decoded audio; `false` at the end.
    pub fn next(&mut self, out: &mut Vec<f32>) -> bool { !self.dead && guard(|| self.more(out)).unwrap_or_else(|| { self.dead = true; false }) }
    fn more(&mut self, out: &mut Vec<f32>) -> bool {
        loop {
            if self.leash.stop.load(Relaxed) { return false; }
            let p = match self.fmt.next_packet() { Ok(p) => p, Err(SErr::ResetRequired) if self.again() => continue, Err(_) => return false };
            if p.track_id() != self.track { continue; }
            let a = match self.dec.decode(&p) { Ok(a) => a, Err(SErr::DecodeError(_)) => continue, Err(SErr::ResetRequired) => if self.again() { continue } else { return false }, Err(_) => return false };
            let spec = *a.spec();
            if spec.rate < 1000 { return false; } // no sound has that, and a second of it would become minutes
            let ch = spec.channels.count().max(1);
            let mut sb = SampleBuffer::<f32>::new(a.capacity() as u64, spec);
            sb.copy_interleaved_ref(a);
            let st: Vec<f32> = match ch {
                1 => sb.samples().iter().flat_map(|v| [*v, *v]).collect(),
                _ => sb.samples().chunks_exact(ch).flat_map(|c| [c[0], c[1]]).collect(),
            };
            if self.rs.as_ref().map(|r| r.0) != Some(spec.rate) { self.rs = Some((spec.rate, Resampler::new(spec.rate, 48000, 2))); }
            self.rs.as_mut().unwrap().1.push(&st, out); if !st.is_empty() { self.leash.dry.store(0, Relaxed); self.anew = 0; }
            return true;
        }
    }
}

/// Whole clip for the soundboard, at most `max_s` seconds.
pub fn load_clip(path: &str, max_s: usize) -> Result<Vec<f32>> { whole(Source::open(path)?, max_s) }
/// The same for a file of a stranger: nothing but MP3 is even looked at, the kind least can go wrong with.
pub fn load_mp3(path: &str, max_s: usize) -> Result<Vec<f32>> {
    whole(Source::probe(path, &mp3(), None, Leash::default())?, max_s)
}
fn mp3() -> symphonia::core::probe::Probe { let mut p = symphonia::core::probe::Probe::default(); p.register_all::<symphonia::default::formats::MpaReader>(); p }
pub(crate) fn outside(place: &str) -> std::io::Result<Vec<SocketAddr>> {
    let l: Vec<_> = place.to_socket_addrs()?.filter(|a| public(a.ip()) && !at_home(a)).collect();
    if l.is_empty() { Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "not on the internet")) } else { Ok(l) }
}
/// The way there tells the address of this computer (nothing is sent for that). With the new addresses the whole house has the same first half.
fn at_home(a: &SocketAddr) -> bool {
    let me = std::net::UdpSocket::bind(if a.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).and_then(|s| { s.connect(a)?; s.local_addr() });
    me.is_ok_and(|m| same_house(m.ip(), a.ip()))
}
fn same_house(a: IpAddr, b: IpAddr) -> bool { match (a, b) { (IpAddr::V6(a), IpAddr::V6(b)) => a.segments()[..4] == b.segments()[..4], (a, b) => a == b } }
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(i) => { let [a, b, c, _] = i.octets(); !(i.is_private() || i.is_loopback() || i.is_link_local() || i.is_multicast() || a == 0 || a >= 240 || (a == 100 && (64..128).contains(&b)) || (a == 192 && b == 0 && c == 0) || (a == 198 && (b == 18 || b == 19))) }
        // Everything handed out so far is in 2000::/3; the others are this house, this computer, or a way around the rule above.
        IpAddr::V6(i) => { let s = i.segments(); s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && s[1] == 0) }
    }
}
fn whole(mut s: Source, max_s: usize) -> Result<Vec<f32>> {
    let mut out = Vec::new();
    while out.len() < max_s * 96000 && s.next(&mut out) {}
    out.truncate(max_s * 96000);
    if out.is_empty() { bail!("not-audio"); }
    Ok(out)
}

pub fn write_wav(path: &Path, x: &[f32], ch: u16) -> Result<()> {
    let mut b = Vec::with_capacity(44 + x.len() * 2);
    let n = (x.len() * 2) as u32;
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes()); b.extend(ch.to_le_bytes()); b.extend(48000u32.to_le_bytes());
    b.extend((48000 * ch as u32 * 2).to_le_bytes()); b.extend((ch * 2).to_le_bytes()); b.extend(16u16.to_le_bytes());
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for v in x { b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
    std::fs::write(path, b)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stranger_stays_outside() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.20.0.1", "169.254.1.1", "100.64.0.1", "0.0.0.0", "255.255.255.255", "::1", "fe80::1", "fd00::1", "::ffff:192.168.1.1", "2002:c0a8:0101::", "64:ff9b::c0a8:101"] { assert!(!public(a.parse().unwrap()), "{a}"); }
        for a in ["1.1.1.1", "185.1.2.3", "2606:4700::1111"] { assert!(public(a.parse().unwrap()), "{a}"); }
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.set_nonblocking(true).unwrap();
        assert!(Source::song(&format!("http://{}/a.mp3", l.local_addr().unwrap()), true, Default::default()).is_err() && l.accept().is_err());
        assert!(Source::song("/etc/passwd", true, Default::default()).is_err());
        for (a, b, home) in [("2001:db8:1:2::5", "2001:db8:1:2:9::1", true), ("2001:db8:1:2::5", "2001:db8:1:3::5", false), ("9.9.9.9", "9.9.9.9", true), ("9.9.9.9", "9.9.9.8", false)] { assert_eq!(same_house(a.parse().unwrap(), b.parse().unwrap()), home); }
    }
    /// A server that sends frames nobody can play, without an end.
    fn endless() -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let a = l.local_addr().unwrap();
        std::thread::spawn(move || for s in l.incoming() { let mut s = s.unwrap(); std::thread::spawn(move || { use std::io::Write; let _ = s.read(&mut [0; 1024]); let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\n\r\n"); let mut f = vec![0u8; 417]; f[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]); let good = f.repeat(8); let _ = s.write_all(&good); while s.write_all(&[0; 65536]).is_ok() {} }); });
        format!("http://{a}/a.mp3")
    }
    #[test]
    fn what_never_ends_is_given_up() {
        let url = endless(); let mut out = vec![];
        let mut s = Source::song(&url, false, Default::default()).unwrap(); let t = std::time::Instant::now(); while s.next(&mut out) { assert!(out.len() < 48000); } assert!(t.elapsed().as_secs() < 20);
        let stop = Arc::new(AtomicBool::new(false)); let mut s = Source::song(&url, false, stop.clone()).unwrap(); stop.store(true, Relaxed); assert!(!s.next(&mut out));
    }
    /// Frames of AAC with nothing but zeros after the head: sections of length 0, more than there is room for.
    #[test]
    fn a_gap_of_zeros_does_not_end_the_app() {
        let n = 200usize; let mut f = vec![0u8; n]; f[..7].copy_from_slice(&[0xff, 0xf1, 0x50, 0x40 | (n >> 11) as u8, (n >> 3) as u8, ((n & 7) << 5) as u8 | 0x1f, 0xfc]);
        f[9] = 0x01; f[10] = 0x80; // some bands, or there would be no sections at all (bits 19 to 24)
        let p = std::env::temp_dir().join("voxio_gap.aac"); std::fs::write(&p, f.repeat(20)).unwrap(); let mut s = Source::open(p.to_str().unwrap()).unwrap(); let mut out = vec![]; while s.next(&mut out) {}
    }
    /// Heads of real kinds with one thing in them that is not true. Each made the decoder panic, or ask for more memory than there is.
    #[test]
    fn a_damaged_file_does_not_end_the_app() {
        only_there(); let p = std::env::temp_dir().join(format!("voxio_bad_{}", std::process::id())); let bad = |b: &[u8], n: &str| { std::fs::write(&p, b).unwrap(); assert!(load_clip(p.to_str().unwrap(), 5).is_err(), "{n}"); };
        let wav = |rate: u32| { let mut w = b"RIFF\x64\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec(); w.extend(rate.to_le_bytes()); w.extend(b"\0\0\0\0\x02\0\x10\0data\x40\0\0\0"); w.extend([1; 64]); w }; bad(&wav(0), "no rate"); bad(&wav(1), "one sample a second");
        let atom = |n: &[u8], b: Vec<u8>| { let mut a = (b.len() as u32 + 8).to_be_bytes().to_vec(); a.extend(n); a.extend(b); a };
        for (n, size) in [("stco", 4), ("co64", 8), ("stts", 8), ("stsc", 12), ("stsz", 4)] {
            let mut t = vec![0; if n == "stsz" { 8 } else { 4 }]; t.extend([0xff; 4]); t.extend(vec![0; size]); let mut b = atom(b"ftyp", b"M4A \0\0\0\0".to_vec()); b.extend(atom(b"moov", atom(b"trak", atom(b"mdia", atom(b"minf", atom(b"stbl", atom(n.as_bytes(), t))))))); bad(&b, n);
        }
        // The first codebook of a Vorbis stream: 512 dimensions, 2^23 entries, all with codes of 23 bits, and a table of every value. (Without the limit a release build asks for 16 GB here.)
        let one = include_bytes!("../model/tone.ogg"); let i = one.windows(3).position(|w| w == b"BCV").unwrap() + 3; let mut b = one.to_vec(); let mut at = 0;
        for (n, v) in [(16, 512u32), (24, 1 << 23), (1, 1), (5, 22), (24, 1 << 23), (4, 2), (32, 0), (32, 0), (5, 0)] { for k in 0..n { let (x, bit) = (&mut b[i + at / 8], at % 8); *x = *x & !(1 << bit) | ((v >> k & 1) as u8) << bit; at += 1; } } seal(&mut b, 0); bad(&b, "codebook");
        let _ = std::fs::remove_file(p);
    }
    /// What panics is over, says so at once when it is asked again, and leaves the thread as it was.
    #[test]
    fn a_decoder_that_falls_over_is_not_asked_again() {
        struct Falls(u32); impl FormatReader for Falls {
            fn try_new(_: MediaSourceStream, _: &symphonia::core::formats::FormatOptions) -> symphonia::core::errors::Result<Self> { unreachable!() } fn cues(&self) -> &[symphonia::core::formats::Cue] { &[] } fn metadata(&mut self) -> symphonia::core::meta::Metadata<'_> { unreachable!() }
            fn seek(&mut self, _: SeekMode, _: SeekTo) -> symphonia::core::errors::Result<symphonia::core::formats::SeekedTo> { panic!() } fn tracks(&self) -> &[symphonia::core::formats::Track] { &[] } fn next_packet(&mut self) -> symphonia::core::errors::Result<symphonia::core::formats::Packet> { self.0 += 1; assert!(self.0 < 2); panic!() } fn into_inner(self: Box<Self>) -> MediaSourceStream { unreachable!() }
        }
        only_there(); let p = std::env::temp_dir().join(format!("voxio_falls_{}.wav", std::process::id())); write_wav(&p, &[0.1; 9600], 2).unwrap(); let open = || { let mut s = Source::open(p.to_str().unwrap()).unwrap(); s.fmt = Box::new(Falls(0)); s };
        let mut s = open(); let mut out = vec![]; assert!(!s.next(&mut out) && !s.next(&mut out) && s.seek(0.0).is_none() && !INSIDE.get()); let mut s = open(); assert!(s.seek(0.0).is_none() && !s.next(&mut out)); let _ = std::fs::remove_file(p);
    }
    /// Another number for the stream (`other`), and the sum over every page put right.
    fn seal(b: &mut [u8], other: u8) {
        let mut i = 0; while i < b.len() {
            let head = 27 + b[i + 26] as usize; let end = i + head + b[i + 27..i + head].iter().map(|v| *v as usize).sum::<usize>(); b[i + 14] ^= other; b[i + 22..i + 26].fill(0);
            let c = b[i..end].iter().fold(0u32, |c, v| (0..8).fold(c ^ ((*v as u32) << 24), |c, _| if c >> 31 == 1 { (c << 1) ^ 0x04c1_1db7 } else { c << 1 })); b[i + 22..i + 26].copy_from_slice(&c.to_le_bytes()); i = end;
        }
    }
    /// Two Ogg files in one, as a radio sends them.
    #[test]
    fn a_new_piece_in_the_same_file_goes_on() {
        let one = include_bytes!("../model/tone.ogg"); let p = std::env::temp_dir().join("voxio_two.ogg"); let mut two = one.to_vec();
        // The second needs a number of its own, or it would be the same piece twice; every page has a sum over all of it.
        let mut b = one.to_vec(); seal(&mut b, 1);
        let all = |x: &[u8]| { std::fs::write(&p, x).unwrap(); load_clip(p.to_str().unwrap(), 60).unwrap().len() }; let n = all(one); two.extend(b); let m = all(&two); assert!(n > 40000 && m > n * 19 / 10, "{n} {m}");
    }
    #[test]
    fn wav_roundtrip() {
        let x: Vec<f32> = (0..48000).flat_map(|i| { let v = (i as f32 * 0.05).sin() * 0.4; [v, v] }).collect();
        let p = std::env::temp_dir().join("voxio_t.wav");
        write_wav(&p, &x, 2).unwrap();
        let y = load_clip(p.to_str().unwrap(), 5).unwrap();
        assert_eq!(y.len(), x.len());
        assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 0.001));
    }
}
