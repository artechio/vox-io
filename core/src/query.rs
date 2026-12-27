//! Who is on a server, without connecting to it. Servers answer this on a port of their own (ServerQuery, TCP 10011), if whoever runs them lets everybody ask.
use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use serde_json::{json, Value};
use std::{collections::HashMap, net::SocketAddr, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpStream, time::timeout};

const PORT: u16 = 10011;
const WAIT: Duration = Duration::from_secs(4);
const MOST: usize = 1 << 20;

fn plain(s: &str) -> String {
    let (mut o, mut c) = (String::new(), s.chars());
    while let Some(x) = c.next() { if x != '\\' { o.push(x); continue; } match c.next() { Some('s') => o.push(' '), Some('p') => o.push('|'), Some('n' | 'r' | 't' | 'v' | 'f') => o.push(' '), Some('a' | 'b') | None => {} Some(y) => o.push(y) } }
    o
}
fn rows(s: &str) -> Vec<HashMap<&str, String>> { s.split('|').map(|r| r.split_whitespace().filter_map(|p| p.split_once('=')).map(|(k, v)| (k, plain(v))).collect()).collect() }
/// Real people with the name of the channel they are in; other queries are left out.
fn people(clients: &str, channels: &str) -> Vec<Value> {
    let ch: HashMap<String, String> = rows(channels).into_iter().filter_map(|mut r| Some((r.remove("cid")?, r.remove("channel_name")?))).collect();
    rows(clients).into_iter().filter(|r| r.get("client_type").is_some_and(|t| t == "0")).filter_map(|mut r| Some(json!({ "name": r.remove("client_nickname")?, "uid": r.remove("client_unique_identifier"), "channel": r.get("cid").and_then(|c| ch.get(c)) }))).collect()
}

struct Line { s: TcpStream, buf: Vec<u8> }
impl Line {
    /// One line, without its end. The server ends them with \n\r.
    async fn line(&mut self) -> Result<String> {
        loop {
            if let Some(n) = self.buf.iter().position(|b| *b == b'\n') { let l: Vec<u8> = self.buf.drain(..=n).collect(); return Ok(String::from_utf8_lossy(&l).trim_matches(['\r', '\n']).to_string()); }
            if self.buf.len() > MOST { bail!("too long"); }
            let mut b = [0u8; 4096]; let n = self.s.read(&mut b).await?; if n == 0 { bail!("closed"); } self.buf.extend(&b[..n]);
        }
    }
    async fn ask(&mut self, q: &str) -> Result<String> {
        self.s.write_all(format!("{q}\n").as_bytes()).await?; let mut out = String::new();
        loop { let l = self.line().await?; if let Some(e) = l.strip_prefix("error ") { if rows(e)[0].get("id").is_some_and(|i| i == "0") { return Ok(out); } bail!("refused: {}", rows(e)[0].get("id").cloned().unwrap_or_default()); } if !l.is_empty() { out = l; } if out.len() > MOST { bail!("too long"); } }
    }
}
async fn ask(at: SocketAddr, port: u16) -> Result<Vec<Value>> {
    let s = timeout(WAIT, TcpStream::connect(at)).await??; let mut l = Line { s, buf: vec![] };
    timeout(WAIT, async {
        if l.line().await? != "TS3" { bail!("something else"); } l.line().await?;
        l.ask(&format!("use port={port}")).await?; let c = l.ask("clientlist -uid").await?; let ch = l.ask("channellist").await.unwrap_or_default(); Ok(people(&c, &ch))
    }).await?
}
/// Everybody on that server. `no`: it does not tell; `later`: it could not be reached just now.
pub async fn who(address: &str) -> Result<Vec<Value>, &'static str> {
    let mut at = Box::pin(tsclientlib::resolver::resolve(address.trim().to_string()));
    let first = timeout(WAIT * 2, async { while let Some(a) = at.next().await { if let Ok(a) = a { return Some(a); } } None }).await.ok().flatten().ok_or("later")?;
    ask(SocketAddr::new(first.ip(), PORT), first.port()).await.map_err(|e| {
        let shut = e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused); let t = e.to_string();
        if shut || t.starts_with("refused") || t == "something else" { "no" } else { "later" }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_server_tells_who_is_there() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let (l, asked) = rt.block_on(async {
            let srv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let at = srv.local_addr().unwrap();
            let s = async {
                let (mut s, _) = srv.accept().await.unwrap(); let mut got = String::new(); let mut b = [0u8; 256]; s.write_all(b"TS3\n\rWelcome to the TeamSpeak 3 ServerQuery interface\n\r").await.unwrap();
                for a in ["error id=0 msg=ok\n\r", "clid=1 cid=2 client_database_id=3 client_nickname=Sara\\sB\\p client_type=0 client_unique_identifier=ab\\/c=|clid=2 cid=1 client_nickname=query client_type=1 client_unique_identifier=x\n\rerror id=0 msg=ok\n\r", "cid=2 channel_name=The\\sLobby|cid=1 channel_name=Other\n\rerror id=0 msg=ok\n\r"] { let n = s.read(&mut b).await.unwrap(); got += std::str::from_utf8(&b[..n]).unwrap(); s.write_all(a.as_bytes()).await.unwrap(); }
                got
            };
            let (got, l) = tokio::join!(s, ask(at, 9987)); (l.unwrap(), got)
        });
        assert_eq!(l, vec![json!({ "name": "Sara B|", "uid": "ab/c=", "channel": "The Lobby" })]); assert_eq!(asked, "use port=9987\nclientlist -uid\nchannellist\n");
    }
    #[test]
    fn a_refusal_is_one() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (say, why) in [("TS3\n\rhi\n\rerror id=2568 msg=insufficient\n\r", "refused: 2568"), ("SSH-2.0\n\r", "something else"), ("", "closed")] {
            let e = rt.block_on(async { let srv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let at = srv.local_addr().unwrap(); let s = async { let (mut s, _) = srv.accept().await.unwrap(); s.write_all(say.as_bytes()).await.unwrap(); s.shutdown().await.unwrap(); s }; tokio::join!(s, ask(at, 1)).1 }); assert_eq!(e.unwrap_err().to_string(), why);
        }
    }
    #[test]
    fn it_can_be_asked_from_inside_the_app() {
        // The app runs commands on a runtime of its own; starting a second one in there would end it.
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        assert_eq!(rt.block_on(rt.spawn(async { who("127.0.0.1").await })).unwrap(), Err("no"));
    }
}
