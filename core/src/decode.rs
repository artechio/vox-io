//! File / stream decoding to 48 kHz interleaved stereo.
use crate::dsp::Resampler;
use anyhow::{anyhow, bail, Result};
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::sync::Mutex;
use symphonia::core::{
    audio::SampleBuffer, codecs::{Decoder, CODEC_TYPE_NULL}, errors::Error as SErr,
    formats::FormatReader, io::{MediaSource, MediaSourceStream}, meta::MetadataOptions, probe::Hint,
};

struct HttpSource(Mutex<Box<dyn Read + Send + Sync>>);
impl Read for HttpSource {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0.get_mut().unwrap().read(b) }
}
impl Seek for HttpSource {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> { Err(std::io::ErrorKind::Unsupported.into()) }
}
impl MediaSource for HttpSource {
    fn is_seekable(&self) -> bool { false }
    fn byte_len(&self) -> Option<u64> { None }
}

pub struct Source {
    fmt: Box<dyn FormatReader>,
    dec: Box<dyn Decoder>,
    track: u32,
    rs: Option<(u32, Resampler)>,
    pub duration: Option<f32>,
}

pub fn is_url(s: &str) -> bool { s.starts_with("http://") || s.starts_with("https://") }

impl Source {
    pub fn open(loc: &str) -> Result<Self> { Self::probe(loc, symphonia::default::get_probe(), None) }
    /// A link somebody wrote into the chat. Only MP3, since broken files of the other kinds can bring the whole app down, and only from the
    /// internet: nobody gets to knock at the router or at this computer that way.
    pub fn stranger(loc: &str) -> Result<Self> { if !is_url(loc) { bail!("not a link"); } Self::probe(loc, &mp3(), Some(outside)) }
    fn probe(loc: &str, probe: &symphonia::core::probe::Probe, who: Option<fn(&str) -> std::io::Result<Vec<SocketAddr>>>) -> Result<Self> {
        let mut hint = Hint::new();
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
            Box::new(HttpSource(Mutex::new(r.into_reader())))
        } else {
            if let Some(e) = Path::new(loc).extension().and_then(|e| e.to_str()) { hint.with_extension(e); }
            Box::new(std::fs::File::open(loc)?)
        };
        let mss = MediaSourceStream::new(src, Default::default());
        let fmt = probe.format(&hint, mss, &Default::default(), &MetadataOptions::default())?.format;
        let t = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
            .ok_or_else(|| anyhow!("not-audio"))?;
        let duration = match (t.codec_params.n_frames, t.codec_params.sample_rate) {
            (Some(n), Some(r)) => Some(n as f32 / r as f32), _ => None };
        let dec = symphonia::default::get_codecs().make(&t.codec_params, &Default::default())?;
        Ok(Self { track: t.id, dec, fmt, rs: None, duration })
    }

    /// Appends decoded audio; `false` at the end.
    pub fn next(&mut self, out: &mut Vec<f32>) -> bool {
        loop {
            let p = match self.fmt.next_packet() { Ok(p) => p, Err(_) => return false };
            if p.track_id() != self.track { continue; }
            let a = match self.dec.decode(&p) { Ok(a) => a, Err(SErr::DecodeError(_)) => continue, Err(_) => return false };
            let spec = *a.spec();
            let ch = spec.channels.count().max(1);
            let mut sb = SampleBuffer::<f32>::new(a.capacity() as u64, spec);
            sb.copy_interleaved_ref(a);
            let st: Vec<f32> = match ch {
                1 => sb.samples().iter().flat_map(|v| [*v, *v]).collect(),
                _ => sb.samples().chunks_exact(ch).flat_map(|c| [c[0], c[1]]).collect(),
            };
            if self.rs.as_ref().map(|r| r.0) != Some(spec.rate) { self.rs = Some((spec.rate, Resampler::new(spec.rate, 48000, 2))); }
            self.rs.as_mut().unwrap().1.push(&st, out);
            return true;
        }
    }
}

/// Whole clip for the soundboard, at most `max_s` seconds.
pub fn load_clip(path: &str, max_s: usize) -> Result<Vec<f32>> { whole(Source::open(path)?, max_s) }
/// The same for a file of a stranger: nothing but MP3 is even looked at. Broken files of the other kinds can bring the whole app down.
pub fn load_mp3(path: &str, max_s: usize) -> Result<Vec<f32>> {
    whole(Source::probe(path, &mp3(), None)?, max_s)
}
fn mp3() -> symphonia::core::probe::Probe { let mut p = symphonia::core::probe::Probe::default(); p.register_all::<symphonia::default::formats::MpaReader>(); p }
fn outside(place: &str) -> std::io::Result<Vec<SocketAddr>> {
    let l: Vec<_> = place.to_socket_addrs()?.filter(|a| public(a.ip())).collect();
    if l.is_empty() { Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "not on the internet")) } else { Ok(l) }
}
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
        assert!(Source::stranger(&format!("http://{}/a.mp3", l.local_addr().unwrap())).is_err() && l.accept().is_err());
        assert!(Source::stranger("/etc/passwd").is_err());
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
