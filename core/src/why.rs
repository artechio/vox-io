//! Why there is no way to a server: the network of the user, the address, or the server itself. Asked only when a first connection takes long or has failed.
//! A server that answers says by itself what is wrong; this is about silence.
use futures::{stream::FuturesUnordered, Future, StreamExt};
use std::{io::ErrorKind, net::{IpAddr, SocketAddr, UdpSocket as Plain}, pin::Pin, time::{Duration, Instant}};
use tokio::{io::AsyncReadExt, net::{lookup_host, TcpStream, UdpSocket}, time::timeout};
use tsclientlib::Error;

const WAIT: Duration = Duration::from_secs(3);
/// What was found out about the network counts for so long.
const FRESH: Duration = Duration::from_secs(30);
/// Places that are nearly always there. One answer is enough, so a country that shuts some of them out does not look like no internet. Nothing is sent to them but the greeting of TCP.
const BY_NUMBER: [&str; 3] = ["1.1.1.1:443", "8.8.8.8:443", "9.9.9.9:443"];
const BY_NAME: [&str; 3] = ["www.msftconnecttest.com:80", "github.com:443", "reymit.ir:443"];
/// Here TeamSpeak looks up short names.
const NICKS: &str = "named.myteamspeak.com:443";
/// An address that belongs to nobody, kept for examples in books. Whoever answers there is not it.
const NOWHERE: &str = "192.0.2.1:10011";
/// They tell everybody who asks by UDP under which address they see them (STUN). Voice needs UDP, and some networks and VPNs do not carry it.
const STUN: [&str; 4] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302", "stun.nextcloud.com:443", "stun.sipgate.net:3478"];
/// Some VPNs carry questions for names and no other UDP. If only these answer, nothing is known about UDP; nor if all that is far away is shut out.
const NAMES: [&str; 3] = ["1.1.1.1:53", "8.8.8.8:53", "9.9.9.9:53"];

/// The network of the user.
#[derive(Clone, Copy, Debug)]
pub struct Net { pub route: bool, pub web: bool, pub names: bool, /// None: not known
    pub udp: Option<bool>, at: Instant }
impl Net { pub fn fresh(&self) -> bool { self.at.elapsed() < FRESH } pub fn off(&self) -> Option<&'static str> { if !self.route { Some("NoNetwork") } else if !self.web { Some("NoInternet") } else { None } } }

/// What the machine of the server does on its other ports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Host { Quiet, /// It refuses, so it is there
    On, /// TeamSpeak itself answers
    Runs }

/// How the attempt went.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tried { /// Its address, if one was found
    pub at: Option<SocketAddr>, /// It was written as a name
    pub named: bool, /// A short name that only TeamSpeak itself can look up
    pub nick: bool, /// The server had answered already
    pub inside: bool, /// Its machine said that nobody listens there
    pub shut: bool, /// It answered something we do not understand
    pub odd: bool, pub old: bool }

impl Tried {
    pub fn new(address: &str, at: Option<SocketAddr>, inside: bool, e: &Error) -> Self {
        let mut t = Tried { at, inside, nick: !address.contains('.') && !address.contains(':') && address.trim() != "localhost", named: address.trim().parse::<IpAddr>().is_err() && address.trim().parse::<SocketAddr>().is_err(), ..Default::default() }; t.read(e); t
    }
    fn read(&mut self, e: &Error) {
        use tsproto::client::Error as C;
        match e {
            Error::ConnectFailed { errors, .. } => for e in errors { self.read(e); },
            Error::Connect(C::TsProto(tsproto::Error::Network(e))) => self.shut |= matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::ConnectionRefused),
            Error::Connect(C::TsProto(tsproto::Error::Timeout(_)) | C::ConnectionEnd) => {}
            Error::Connect(C::OutdatedServer) => self.old = true,
            Error::Connect(_) | Error::InitserverParse(_) => self.odd = true,
            _ => {}
        }
    }
}

/// The server stands in the house of the user or on the same computer: the internet has no part in it.
pub fn at_home(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(i) => i.is_loopback() || i.is_private() || i.is_link_local() || (i.octets()[0] == 100 && i.octets()[1] & 0xc0 == 64),
        IpAddr::V6(i) => i.is_loopback() || i.is_unique_local() || i.is_unicast_link_local(),
    }
}
/// Where names lead to that are shut out in Iran.
fn walled(ip: IpAddr) -> bool { matches!(ip.to_canonical(), IpAddr::V4(i) if i.octets()[..3] == [10, 10, 34]) }

/// The judgement, from the surest sign to the least sure one. The words for it stand in `WHY` (`app.js`).
pub fn judge(t: &Tried, n: &Net, h: Host) -> &'static str {
    if t.named && t.at.is_some_and(|a| walled(a.ip())) { return "Filtered"; }
    if t.old { return "OldServer"; }
    if t.odd { return "Strange"; }
    if t.inside { return "HalfWay"; }
    if t.shut { return "Closed"; }
    let Some(at) = t.at else { return n.off().unwrap_or(if n.names { "NotFound" } else { "NoDns" }) };
    if !at_home(at.ip()) && h == Host::Quiet { if let Some(w) = n.off() { return w; } }
    if !at_home(at.ip()) && n.udp == Some(false) { return "NoUdp"; }
    match h { Host::Runs => "WrongPort", Host::On => "Closed", Host::Quiet if at_home(at.ip()) => "SilentHome", Host::Quiet => "Silent" }
}

/// True as soon as one of them is.
async fn any<'a>(l: impl IntoIterator<Item = Pin<Box<dyn Future<Output = bool> + Send + 'a>>>) -> bool {
    let mut l: FuturesUnordered<_> = l.into_iter().collect();
    timeout(WAIT, async { while let Some(x) = l.next().await { if x { return true; } } false }).await.unwrap_or(false)
}
/// A refusal is an answer, too.
async fn there(a: &str) -> bool { match TcpStream::connect(a).await { Ok(_) => true, Err(e) => matches!(e.kind(), ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset) } }
async fn by_udp(to: &str, q: &[u8], id: std::ops::Range<usize>) -> bool {
    async { let to = lookup_host(to).await.ok()?.find(|a| a.is_ipv4())?; let s = UdpSocket::bind("0.0.0.0:0").await.ok()?; s.connect(to).await.ok()?;
        let mut b = [0u8; 512];
        // Once more after a second: one packet may get lost.
        for _ in 0..3 { s.send(q).await.ok()?; if let Ok(Ok(n)) = timeout(Duration::from_secs(1), s.recv(&mut b)).await { return Some(n >= id.end && b[id.clone()] == q[id.clone()]); } } None
    }.await.unwrap_or(false)
}
fn stun() -> Vec<u8> { let mut q = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42]; q.extend(rand12()); q }
/// Where is example.com?
fn question() -> Vec<u8> { let mut q = rand12()[..2].to_vec(); q.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 0]); q.extend(b"\x07example\x03com\0\0\x01\0\x01"); q }
fn rand12() -> [u8; 12] { use std::hash::{BuildHasher, Hasher}; let r = || std::collections::hash_map::RandomState::new().build_hasher().finish().to_le_bytes(); let (a, b) = (r(), r()); std::array::from_fn(|i| if i < 8 { a[i] } else { b[i - 8] }) }
/// Whether this computer knows a way out at all. Nothing is sent for that.
fn route() -> bool { [("0.0.0.0:0", "1.1.1.1:53"), ("[::]:0", "[2606:4700:4700::1111]:53")].iter().any(|(me, to)| Plain::bind(me).and_then(|s| s.connect(to)).is_ok()) }

pub async fn network() -> Net {
    let (q, s) = (question(), stun());
    let (number, name, names, udp, dns) = tokio::join!(
        any(BY_NUMBER.map(|a| Box::pin(there(a)) as Pin<Box<dyn Future<Output = bool> + Send>>)),
        any(BY_NAME.map(|a| Box::pin(there(a)) as _)),
        any(BY_NAME.map(|a| Box::pin(async move { lookup_host(a).await.is_ok_and(|mut l| l.next().is_some()) }) as _)),
        any(STUN.map(|a| Box::pin(by_udp(a, &s, 8..20)) as _)),
        any(NAMES.map(|a| Box::pin(by_udp(a, &q, 0..2)) as _)),
    );
    Net { route: route(), web: number || name || udp, names, udp: if udp { Some(true) } else if dns || !number || !names { None } else { Some(false) }, at: Instant::now() }
}

/// The port for questions greets with `TS3`; the one for files only has to be there or refuse.
pub async fn host(ip: IpAddr) -> Host { let (h, fake) = tokio::join!(host_at(ip, 10011, 30033), async { !at_home(ip) && timeout(WAIT / 2, there(NOWHERE)).await.unwrap_or(false) }); believe(h, fake) }
/// Some networks and VPNs answer in the name of everybody. Then a refusal says nothing; the greeting of TeamSpeak still does.
fn believe(h: Host, fake: bool) -> Host { if fake && h == Host::On { Host::Quiet } else { h } }
async fn host_at(ip: IpAddr, query: u16, files: u16) -> Host {
    let refused = |e: std::io::Error| if e.kind() == ErrorKind::ConnectionRefused { Host::On } else { Host::Quiet };
    let ask = async { match TcpStream::connect((ip, query)).await { Ok(mut s) => { let mut b = [0u8; 3]; if s.read_exact(&mut b).await.is_ok() && &b == b"TS3" { Host::Runs } else { Host::Quiet } } Err(e) => refused(e) } };
    let file = async { match TcpStream::connect((ip, files)).await { Ok(_) => Host::On, Err(e) => refused(e) } };
    let (a, b) = tokio::join!(timeout(WAIT, ask), timeout(WAIT, file)); let (a, b) = (a.unwrap_or(Host::Quiet), b.unwrap_or(Host::Quiet));
    if a == Host::Quiet { b } else { a }
}

/// All of it. `known`: what was found out about the network while the attempt still went on.
pub async fn find(t: Tried, known: Option<Net>) -> &'static str {
    let n = async { match known { Some(n) if n.fresh() => n, _ => network().await } };
    let h = async { match t.at { Some(a) if !t.shut && !t.inside => host(a.ip()).await, _ => Host::Quiet } };
    let (n, h) = tokio::join!(n, h); let mut w = judge(&t, &n, h);
    if w == "NotFound" && t.nick && !timeout(WAIT, there(NICKS)).await.unwrap_or(false) { w = "NoNick"; }
    tracing::warn!("no way to the server: {w}; route {}, web {}, names {}, udp {:?}, its machine {h:?}, address found {}, answered {}, refused {}", n.route, n.web, n.names, n.udp, t.at.is_some(), t.inside, t.shut);
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    fn good() -> Net { Net { route: true, web: true, names: true, udp: Some(true), at: Instant::now() } }
    fn to(a: &str) -> Tried { Tried { at: Some(a.parse().unwrap()), named: true, ..Default::default() } }

    #[test]
    fn the_right_one_gets_the_blame() {
        let (far, n, q) = (to("203.0.113.7:9987"), good(), Host::Quiet); let lost = Tried { named: true, ..Default::default() };
        let dead = Net { web: false, names: false, udp: Some(false), ..n };
        assert_eq!(judge(&far, &n, q), "Silent");
        assert_eq!(judge(&far, &n, Host::On), "Closed");
        assert_eq!(judge(&far, &n, Host::Runs), "WrongPort");
        assert_eq!(judge(&Tried { shut: true, ..far }, &n, q), "Closed");
        assert_eq!(judge(&Tried { inside: true, ..far }, &dead, q), "HalfWay");
        assert_eq!(judge(&Tried { odd: true, ..far }, &n, q), "Strange");
        assert_eq!(judge(&Tried { old: true, ..far }, &n, q), "OldServer");
        // No internet, no network, no UDP; what is not known is not said
        assert_eq!(judge(&far, &dead, q), "NoInternet");
        assert_eq!(judge(&far, &Net { route: false, ..dead }, q), "NoNetwork");
        assert_eq!(judge(&far, &Net { udp: Some(false), ..n }, Host::Runs), "NoUdp");
        assert_eq!(judge(&far, &Net { udp: None, ..n }, q), "Silent");
        // All the others are shut out, but the machine of the server is there: so the internet is not gone
        assert_eq!(judge(&far, &Net { udp: None, ..dead }, Host::On), "Closed");
        assert_eq!([believe(Host::On, true), believe(Host::Runs, true), believe(Host::On, false)], [Host::Quiet, Host::Runs, Host::On]);
        // The name leads nowhere
        assert_eq!(judge(&lost, &n, q), "NotFound");
        assert_eq!(judge(&lost, &Net { names: false, ..n }, q), "NoDns");
        assert_eq!(judge(&lost, &dead, q), "NoInternet");
        // A wall behind a name, a server at home behind a number
        assert_eq!(judge(&to("10.10.34.35:9987"), &n, q), "Filtered");
        assert_eq!(judge(&Tried { named: false, ..to("10.10.34.35:9987") }, &n, q), "SilentHome");
        assert_eq!(judge(&Tried { shut: true, ..to("10.10.34.35:9987") }, &n, q), "Filtered");
        // At home the internet does not matter
        for at in ["192.168.1.5:9987", "127.0.0.1:9987", "[fd00::1]:9987"] { assert_eq!(judge(&to(at), &Net { route: false, ..dead }, q), "SilentHome", "{at}"); }
    }

    #[test]
    fn what_went_wrong_is_read_from_the_error() {
        let net = |k: ErrorKind| Error::Connect(tsproto::Error::Network(k.into()).into()); let all = |errors| Error::ConnectFailed { address: String::new(), errors };
        let t = |a: &str, e| Tried::new(a, None, false, &e);
        assert!(t("a.example", all(vec![net(ErrorKind::TimedOut), net(ErrorKind::ConnectionReset)])).shut);
        let quiet = t(" 1.2.3.4:99 ", all(vec![Error::Connect(tsproto::Error::Timeout("x").into())])); assert!(!quiet.shut && !quiet.odd && !quiet.named);
        assert!(t("myclan", all(vec![])).nick && !t("localhost", all(vec![])).nick && !t("a.example", all(vec![])).nick);
        assert!(t("a.example:99", all(vec![])).named && !t("1.2.3.4", all(vec![])).named && !t("[::1]:9", all(vec![])).named);
        assert!(t("a.example", all(vec![Error::Connect(tsproto::client::Error::OutdatedServer)])).old);
        assert!(t("a.example", all(vec![Error::Connect(tsproto::client::Error::InvalidOmegaKey(tsproto_types::crypto::Error::EmptyKeyData))])).odd);
    }

    #[test]
    fn the_machine_of_the_server_is_asked() {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            use tokio::{io::AsyncWriteExt, net::TcpListener};
            let here: IpAddr = "127.0.0.1".parse().unwrap(); let (l, free) = (TcpListener::bind((here, 0)).await.unwrap(), TcpListener::bind((here, 0)).await.unwrap()); let (query, none) = (l.local_addr().unwrap().port(), free.local_addr().unwrap().port()); drop(free);
            let says = |t: &'static [u8]| async move { let (mut s, _) = l.accept().await.unwrap(); s.write_all(t).await.unwrap(); l };
            let (h, l) = tokio::join!(host_at(here, query, none), says(b"TS3\n\r")); assert_eq!(h, Host::Runs);
            let says = |t: &'static [u8]| async move { let (mut s, _) = l.accept().await.unwrap(); s.write_all(t).await.unwrap(); };
            let (h, _) = tokio::join!(host_at(here, query, none), says(b"SSH-2.0")); assert_eq!(h, Host::On);
            assert_eq!(host_at(here, none, none).await, Host::On);
            let files = TcpListener::bind((here, 0)).await.unwrap(); assert_eq!(host_at(here, none, files.local_addr().unwrap().port()).await, Host::On);
            // A question by UDP needs an answer to that very question
            let s = UdpSocket::bind("127.0.0.1:0").await.unwrap(); let at = s.local_addr().unwrap().to_string(); let q = stun();
            let echo = async { let mut b = [0u8; 64]; let (n, a) = s.recv_from(&mut b).await.unwrap(); s.send_to(&b[..n], a).await.unwrap(); };
            assert!(tokio::join!(by_udp(&at, &q, 8..20), echo).0);
            let other = async { let mut b = [0u8; 64]; let (n, a) = s.recv_from(&mut b).await.unwrap(); b[9] ^= 1; s.send_to(&b[..n], a).await.unwrap(); };
            assert!(!tokio::join!(by_udp(&at, &q, 8..20), other).0);
        });
    }
}
