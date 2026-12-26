//! Who supports the project, for the start page: `support.json` in this repository, asked for once per start.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};

/// The same host as for updates.
const FILE: &str = "https://api.github.com/repos/artechio/vox-io/contents/support.json?ref=main";
const PEOPLE: usize = 60;

/// Amounts in toman.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal { pub title: String, pub title_fa: String, pub raised: u64, pub target: u64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person { pub name: String, pub amount: u64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Support { pub goal: Option<Goal>, pub people: Vec<Person> }

fn read(s: &str) -> Result<Support> {
    let mut v: Support = serde_json::from_str(s)?; let cut = |s: &str, n| s.trim().chars().filter(|c| !c.is_control()).take(n).collect::<String>();
    v.goal = v.goal.filter(|g| g.target > 0).map(|g| Goal { title: cut(&g.title, 60), title_fa: cut(&g.title_fa, 60), ..g });
    for p in &mut v.people { p.name = cut(&p.name, 32); }
    v.people.retain(|p| !p.name.is_empty()); v.people.truncate(PEOPLE); Ok(v)
}

pub fn get() -> Result<Support> {
    let a = ureq::AgentBuilder::new().try_proxy_from_env(true).https_only(true).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(20)).build();
    let mut s = String::new(); a.get(FILE).set("User-Agent", "vox-io").set("Accept", "application/vnd.github.raw+json").call()?.into_reader().take(64 << 10).read_to_string(&mut s)?; read(&s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_file_in_the_repository_is_readable() { read(include_str!("../../support.json")).unwrap(); }
    #[test]
    fn gaps_are_fine_and_nonsense_is_not_shown() {
        assert_eq!(read("{}").unwrap(), Support::default()); assert!(read("Not Found").is_err());
        let v = read(r#"{"goal":{"title":"x","target":0},"people":[{"name":"  "},{"name":" A\u0007li "},{"name":"B","amount":5}]}"#).unwrap();
        assert_eq!(v.goal, None); assert_eq!(v.people.iter().map(|p| (&p.name[..], p.amount)).collect::<Vec<_>>(), [("Ali", 0), ("B", 5)]);
    }
}
