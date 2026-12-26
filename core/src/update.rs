//! New versions come from this project's GitHub releases. Nothing is sent but the request itself.
use anyhow::{anyhow, ensure, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, path::Path, time::Duration};

const API: &str = "https://api.github.com/repos/artechio/vox-io/releases?per_page=10";
const FILES: &str = "https://github.com/artechio/vox-io/releases/download/";
const SETUP: &str = "VoxIO-Setup.exe";
const MAX: u64 = 200 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Update { pub version: String, url: String, sha: String }

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut p = v.trim_start_matches('v').split('.').map(|n| n.parse().ok());
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}

/// The newest release above `now` whose installer GitHub has a checksum for.
fn newest(list: &Value, now: &str) -> Option<Update> {
    let now = parts(now)?;
    list.as_array()?.iter().filter(|r| r["draft"] != true).filter_map(|r| {
        let tag = r["tag_name"].as_str()?;
        let v = parts(tag).filter(|v| *v > now)?;
        let a = r["assets"].as_array()?.iter().find(|a| a["name"] == SETUP)?;
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(FILES))?;
        let sha = a["digest"].as_str()?.strip_prefix("sha256:").filter(|s| s.len() == 64)?;
        Some((v, Update { version: tag.trim_start_matches('v').into(), url: url.into(), sha: sha.to_lowercase() }))
    }).max_by_key(|(v, _)| *v).map(|(_, u)| u)
}

fn get(url: &str) -> Result<ureq::Response> {
    let a = ureq::AgentBuilder::new().try_proxy_from_env(true).https_only(true).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(20)).build();
    Ok(a.get(url).set("User-Agent", "vox-io").call()?)
}

pub fn check(now: &str) -> Result<Option<Update>> {
    Ok(newest(&serde_json::from_str(&get(API)?.into_string()?)?, now))
}

/// Leaves a file at `to` only when it is exactly what GitHub published.
pub fn download(u: &Update, to: &Path) -> Result<()> {
    let r = (|| {
        let mut src = get(&u.url)?.into_reader().take(MAX);
        let (mut f, mut h, mut b) = (std::fs::File::create(to)?, Sha256::new(), vec![0; 64 << 10]);
        loop { let n = src.read(&mut b)?; if n == 0 { break; } h.update(&b[..n]); f.write_all(&b[..n])?; }
        f.sync_all()?;
        let got: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        ensure!(got == u.sha, "checksum mismatch");
        Ok(())
    })();
    if r.is_err() { let _ = std::fs::remove_file(to); }
    r.map_err(|e: anyhow::Error| anyhow!("update: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_newer_releases_with_a_checksum_count() {
        let rel = |tag: &str, digest: Value, url: &str| json!({ "tag_name": tag, "draft": false, "assets": [{ "name": SETUP, "browser_download_url": format!("{url}{tag}/{SETUP}"), "digest": digest }] });
        let sha = json!(format!("sha256:{}", "a".repeat(64)));
        let l = json!([rel("v0.9.0", sha.clone(), FILES), rel("v0.10.0", sha.clone(), FILES), rel("v0.11.0", Value::Null, FILES), rel("v0.12.0", sha.clone(), "https://example.com/"), rel("nightly", sha, FILES)]);
        assert_eq!(newest(&l, "0.8.1").unwrap().version, "0.10.0");
        assert!(newest(&l, "0.10.0").is_none());
        assert!(newest(&json!({ "message": "rate limited" }), "0.8.1").is_none());
    }
}
