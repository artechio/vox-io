//! Everything the app reads from the web. Browsers follow the proxy in the settings of Windows, which many tools against blocked sites set,
//! so the app does as well: first that way, then the plain one.
use std::{sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Duration};

/// Whether the proxy of Windows is used at all: a switch in the settings.
static USE: AtomicBool = AtomicBool::new(true);
pub fn follow(on: bool) { USE.store(on, Relaxed) }
fn way() -> Option<String> { if USE.load(Relaxed) { system().and_then(|s| pick(&s)) } else { None } }
/// For the settings: the proxy Windows has now, nothing, or `?` for a kind we cannot use (SOCKS alone, a script).
pub fn now() -> String { told(system(), script()) }
fn told(s: Option<String>, script: bool) -> String { match s { Some(s) => pick(&s).map_or_else(|| if s.trim().is_empty() { String::new() } else { "?".into() }, |p| { let p = p.trim_start_matches("http://"); p.rsplit('@').next().unwrap_or(p).into() }), None if script => "?".into(), None => String::new() } }

/// `whole`: the most the entire answer may take. Without it only silence counts, for large files.
pub fn get(url: &str, agent: &str, accept: &str, whole: Option<Duration>) -> Result<ureq::Response, ureq::Error> { through(way().as_deref(), url, agent, accept, whole, None) }
/// Hands over a text, the same two ways.
pub fn post(url: &str, agent: &str, body: &str) -> Result<(), ureq::Error> { through(way().as_deref(), url, agent, "*/*", Some(Duration::from_secs(if body.len() > 200_000 { 150 } else { 30 })), Some(body)).map(|_| ()) }

fn through(proxy: Option<&str>, url: &str, agent: &str, accept: &str, whole: Option<Duration>, body: Option<&str>) -> Result<ureq::Response, ureq::Error> {
    let ask = |b: ureq::AgentBuilder| {
        let b = b.https_only(!cfg!(test)).redirects(5).timeout_connect(Duration::from_secs(8)).timeout_read(Duration::from_secs(20));
        let b = match whole { Some(t) => b.timeout(t), None => b }.build();
        let r = if body.is_some() { b.post(url).set("Content-Type", "application/json") } else { b.get(url) }.set("User-Agent", agent).set("Accept", accept);
        match body { Some(t) => r.send_string(t), None => r.call() }
    };
    let mut said = None; // what the site itself answered tells more than a plain way that is blocked
    if let Some(p) = proxy.and_then(|p| ureq::Proxy::new(p).ok()) {
        match ask(ureq::AgentBuilder::new().proxy(p)) {
            Err(ureq::Error::Status(404, r)) => return Err(ureq::Error::Status(404, r)),
            Err(e) => { tracing::warn!("web: not through the proxy of the system: {}", match &e { ureq::Error::Status(n, _) => n.to_string(), e => e.kind().to_string() }); if matches!(e, ureq::Error::Status(..)) { said = Some(e); } }
            ok => return ok,
        }
    }
    match ask(ureq::AgentBuilder::new().try_proxy_from_env(USE.load(Relaxed))) { Err(e @ ureq::Error::Transport(_)) => Err(said.unwrap_or(e)), r => r }
}

/// The banner of a server. Whoever runs the server chose the address, so it must not lead into the house of the user: the plain way goes only to
/// public addresses, asked for again with every step. A proxy looks up the names itself; through it only https is asked for, and nobody in the
/// house has a certificate for a name outside of it.
pub fn banner(url: &str) -> Result<String, String> {
    const MAX: u64 = 3 << 20; use std::io::Read;
    if url.len() > 1000 || !crate::decode::is_url(url) { return Err("not a link".into()); }
    let by = way().and_then(|p| ureq::Proxy::new(p).ok()).filter(|_| named(url)).and_then(|p| ureq::AgentBuilder::new().proxy(p).https_only(true).redirects(3).timeout_connect(Duration::from_secs(8)).timeout(Duration::from_secs(20)).build().get(url).set("User-Agent", "VoxIO").set("Accept", "image/*").call().ok());
    let r = match by { Some(r) => r, None => ureq::AgentBuilder::new().resolver(crate::decode::outside).redirects(3).timeout_connect(Duration::from_secs(8)).timeout(Duration::from_secs(20)).build().get(url).set("User-Agent", "VoxIO").set("Accept", "image/*").call().map_err(|e| match e { ureq::Error::Status(n, _) => n.to_string(), e => e.kind().to_string() })? };
    let mut b = vec![]; r.into_reader().take(MAX + 1).read_to_end(&mut b).map_err(|e| e.to_string())?; if b.len() as u64 > MAX { return Err("too large".into()); }
    crate::net::picture(&b).ok_or_else(|| "not a picture".into())
}
/// https, and a name, not a bare address.
fn named(url: &str) -> bool { url.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).map(|h| h.rsplit('@').next().unwrap_or(h)).map(|h| h.rsplit_once(':').map_or(h, |(h, _)| h)).is_some_and(|h| h.contains('.') && !h.ends_with('.') && h.rsplit('.').next().is_some_and(|t| t.starts_with(|c: char| c.is_ascii_alphabetic())) && !h.starts_with('[')) }

/// What Windows keeps: `127.0.0.1:10809`, or one for each kind, `http=a:1;https=b:2;socks=c:3`.
fn pick(s: &str) -> Option<String> {
    let l: Vec<&str> = s.split([';', ' ']).map(str::trim).filter(|p| !p.is_empty()).collect();
    let of = |k: &str| l.iter().find_map(|p| p.split_once('=').filter(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v));
    let p = of("https").or_else(|| l.iter().find(|p| !p.contains('=')).copied()).or_else(|| of("http"))?;
    let p = p.split_once("://").map_or(p, |(_, r)| r).trim_end_matches('/'); (!p.is_empty()).then(|| format!("http://{p}"))
}

#[cfg(windows)]
fn system() -> Option<String> {
    use windows_sys::{core::w, Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD}};
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    let (mut on, mut n) = (0u32, 4u32);
    if unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("ProxyEnable"), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut on).cast(), &mut n) } != 0 || on == 0 { return None; }
    crate::machine::text(HKEY_CURRENT_USER, key, w!("ProxyServer"))
}
#[cfg(windows)]
fn script() -> bool { use windows_sys::{core::w, Win32::System::Registry::HKEY_CURRENT_USER}; crate::machine::text(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings"), w!("AutoConfigURL")).is_some_and(|s| !s.trim().is_empty()) }
#[cfg(not(windows))]
fn system() -> Option<String> { None }
#[cfg(not(windows))]
fn script() -> bool { false }

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener};
    #[test]
    fn the_proxy_of_windows_is_understood() {
        for (s, p) in [("127.0.0.1:10809", Some("http://127.0.0.1:10809")), ("http=a:1;https=b:2;socks=c:3", Some("http://b:2")), ("http=a:1;socks=c:3", Some("http://a:1")), ("http://a:1/", Some("http://a:1")), ("HTTPS=https://b:2", Some("http://b:2")), ("socks=c:3", None), ("", None)] { assert_eq!(pick(s).as_deref(), p, "{s}"); }
    }
    #[test]
    fn the_settings_say_which_proxy_there_is() {
        for (s, pac, t) in [(Some("127.0.0.1:10809"), false, "127.0.0.1:10809"), (Some("http://me:secret@a.b:1"), true, "a.b:1"), (Some("socks=c:3"), false, "?"), (Some(" "), false, ""), (None, true, "?"), (None, false, "")] { assert_eq!(told(s.map(Into::into), pac), t, "{s:?}"); }
    }
    #[test]
    fn a_banner_does_not_lead_into_the_house() {
        for (u, y) in [("https://a.b/x", true), ("https://a.b:444", true), ("http://a.b/x", false), ("https://192.168.1.1/", false), ("https://router/", false), ("https://[::1]/", false), ("https://a.b@10.0.0.1/", false)] { assert_eq!(named(u), y, "{u}"); }
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); l.set_nonblocking(true).unwrap(); assert!(banner(&format!("http://{}/a.png", l.local_addr().unwrap())).is_err()); assert!(l.accept().is_err(), "it knocked"); assert!(banner("file:///etc/passwd").is_err());
    }
    #[test]
    fn a_report_is_handed_over() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://{}/", l.local_addr().unwrap());
        let t = std::thread::spawn(move || { let (mut c, _) = l.accept().unwrap(); let mut s = String::new(); let mut b = [0; 2048]; while !s.ends_with("{\"a\":\"é\"}") { let n = c.read(&mut b).unwrap(); assert!(n > 0, "{s}"); s += &String::from_utf8_lossy(&b[..n]); } c.write_all(b"HTTP/1.1 429 No\r\nContent-Length: 0\r\n\r\n").unwrap(); s });
        assert!(through(Some(&at), "http://127.0.0.1:1/x", "VoxIO", "*/*", None, Some("{\"a\":\"é\"}")).is_err()); let s = t.join().unwrap().to_lowercase();
        assert!(s.starts_with("post http://127.0.0.1:1/x ") && s.contains("content-type: application/json") && s.contains("content-length: 10") && s.contains("user-agent: voxio"), "{s}");
    }
    #[test]
    fn first_the_proxy_then_the_plain_way() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || { let (mut c, _) = l.accept().unwrap(); let mut b = [0; 512]; let n = c.read(&mut b).unwrap(); c.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").unwrap(); String::from_utf8_lossy(&b[..n]).into_owned() });
        // Port 1 of this computer: nobody there, so the plain way fails quickly, too.
        assert!(matches!(through(Some(&at), "https://127.0.0.1:1/x", "t", "*/*", None, None), Err(ureq::Error::Transport(_))));
        assert!(t.join().unwrap().starts_with("CONNECT 127.0.0.1:1 "));
    }
}
