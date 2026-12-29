//! Identities: the keys a server knows you by. Several can be kept, one is the default.
//! Import and export use the file format of the official client, so rights on a server come along.
use crate::net;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tsclientlib::Identity;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Id { pub id: String, pub name: String, pub data: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ids { pub default: String, pub list: Vec<Id> }

impl Ids {
    /// `old` is the single identity kept before 0.10.
    pub fn load(text: &str, old: &str) -> Self {
        if let Ok(i) = serde_json::from_str::<Ids>(text) { if !i.list.is_empty() { return i; } }
        let mut i = Ids::default();
        i.add("Default", net::identity(old).1);
        i
    }
    fn add(&mut self, name: &str, data: String) -> &Id {
        let n = self.list.iter().filter_map(|i| i.id.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        self.list.push(Id { id: n.to_string(), name: if name.is_empty() { format!("Identity {n}") } else { name }, data });
        if self.default.is_empty() { self.default = n.to_string(); }
        self.list.last().unwrap()
    }
    pub fn create(&mut self, name: &str) { self.add(name, net::identity("").1); }
    /// The one asked for, or the default when it is gone.
    pub fn get(&self, id: Option<&str>) -> Option<&Id> { self.list.iter().find(|i| Some(i.id.as_str()) == id).or_else(|| self.list.iter().find(|i| i.id == self.default)).or(self.list.first()) }
    pub fn rename(&mut self, id: &str, name: &str) { if let Some(i) = self.list.iter_mut().find(|i| i.id == id) { if !name.trim().is_empty() { i.name = name.trim().chars().take(40).collect(); } } }
    pub fn set_default(&mut self, id: &str) { if self.list.iter().any(|i| i.id == id) { self.default = id.into(); } }
    /// The last one always stays.
    pub fn remove(&mut self, id: &str) { if self.list.len() > 1 { self.list.retain(|i| i.id != id); if self.default == id { self.default = self.list[0].id.clone(); } } }

    /// Takes an exported .ini file or the bare key.
    pub fn import(&mut self, text: &str, file: &str) -> Result<(), String> {
        let field = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k)?.trim_start().strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string()));
        let key = field("identity").unwrap_or_else(|| text.trim().to_string());
        let id = Identity::new_from_ts_str(&key).map_err(|_| "not an identity".to_string())?;
        let uid = id.key().to_pub().get_uid();
        if self.list.iter().any(|i| net::identity(&i.data).0.key().to_pub().get_uid() == uid) { return Err("already here".into()); }
        let data = serde_json::to_string(&id).map_err(|e| e.to_string())?;
        self.add(&field("id").filter(|n| !n.is_empty()).unwrap_or_else(|| file.into()), data);
        Ok(())
    }
    pub fn export(&self, id: &str) -> Option<String> {
        let i = self.list.iter().find(|i| i.id == id)?;
        let k = net::identity(&i.data).0;
        Some(format!("[Identity]\nid={}\nidentity=\"{}V{}\"\nnickname=\nphonetic_nickname=\n", i.name, k.counter(), k.key().to_ts_obfuscated()))
    }
    /// Without the keys themselves.
    pub fn view(&self) -> Value {
        json!({ "default": self.default, "list": self.list.iter().map(|i| { let k = net::identity(&i.data).0; json!({ "id": i.id, "name": i.name, "uid": k.key().to_pub().get_uid(), "level": k.level() }) }).collect::<Vec<_>>() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// One key in 256 begins with a zero; its file could not be read again.
    #[test]
    fn a_key_with_zeros_in_front_survives_the_trip() {
        for zeros in [0, 1, 2] {
            let mut b = [7u8; 32]; b[..zeros].fill(0); let k = tsproto_types::crypto::EccKeyPrivP256::from_short(&b).unwrap();
            let back = Identity::new_from_ts_str(&format!("5V{}", k.to_ts_obfuscated())).unwrap(); assert_eq!(back.key().to_short(), k.to_short(), "{zeros}");
        }
    }
    #[test]
    fn the_old_identity_stays_the_default_and_files_survive_the_trip() {
        let old = net::identity("").1;
        let uid = net::identity(&old).0.key().to_pub().get_uid();
        let mut a = Ids::load("", &old);
        assert_eq!(a.view()["list"][0]["uid"], uid.as_str());
        a.create("Second");
        let file = a.export("2").unwrap();
        assert_eq!(a.import(&file, "x").unwrap_err(), "already here");
        let mut b = Ids::load("", "");
        b.import(&file, "x").unwrap();
        assert_eq!((b.list[1].name.as_str(), &b.view()["list"][1]["uid"], &b.view()["list"][1]["level"]), ("Second", &a.view()["list"][1]["uid"], &a.view()["list"][1]["level"]));
        assert!(b.import("hello", "x").is_err() && b.import("[Identity]\nidentity=\"5Vxx\"", "x").is_err());
        let again = Ids::load(&serde_json::to_string(&a).unwrap(), "");
        assert_eq!(again.get(Some("2")).unwrap().name, "Second");
        assert_eq!(again.get(Some("99")).unwrap().id, "1");
        a.remove("1"); a.remove("2");
        assert_eq!((a.list.len(), a.default.as_str()), (1, "2"));
    }
}
