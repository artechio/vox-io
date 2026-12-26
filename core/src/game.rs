//! Which game a program belongs to, judged by where it is installed. Nothing inside the game is touched.

/// Programs whose folder has another name than the game, or that live outside the usual places.
const KNOWN: &[(&str, &str)] = &[
    ("cs2.exe", "Counter-Strike 2"), ("csgo.exe", "CS:GO"), ("hl.exe", "Counter-Strike 1.6"), ("dota2.exe", "Dota 2"), ("tslgame.exe", "PUBG"), ("r5apex.exe", "Apex Legends"), ("r5apex_dx12.exe", "Apex Legends"),
    ("valorant-win64-shipping.exe", "VALORANT"), ("league of legends.exe", "League of Legends"), ("fortniteclient-win64-shipping.exe", "Fortnite"), ("gta5.exe", "GTA V"), ("gta5_enhanced.exe", "GTA V"), ("rdr2.exe", "Red Dead Redemption 2"),
    ("robloxplayerbeta.exe", "Roblox"), ("minecraft.windows.exe", "Minecraft"), ("overwatch.exe", "Overwatch 2"), ("wow.exe", "World of Warcraft"), ("diablo iv.exe", "Diablo IV"), ("hearthstone.exe", "Hearthstone"), ("cod.exe", "Call of Duty"),
    ("war3.exe", "Warcraft III"), ("warcraft iii.exe", "Warcraft III"), ("sc2_x64.exe", "StarCraft II"), ("rocketleague.exe", "Rocket League"), ("genshinimpact.exe", "Genshin Impact"), ("escapefromtarkov.exe", "Escape from Tarkov"),
];
/// The folder right after one of these is the game.
const HOMES: &[&str] = &["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\ea games\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\xboxgames\\", "\\ubisoft game launcher\\games\\"];
const NOT: &[&str] = &["launcher", "riot client", "steamworks shared", "steamvr", "wallpaper_engine", "soundpad", "directxredist", "gamesave", "obs studio", "blender", "aseprite"];

/// `path` is the full path of a running program.
pub fn name(path: &str) -> Option<String> {
    let low = path.to_ascii_lowercase(); // keeps byte positions, unlike to_lowercase
    let exe = low.rsplit('\\').next()?;
    if let Some((_, n)) = KNOWN.iter().find(|(e, _)| *e == exe) { return Some(n.to_string()); }
    if exe.starts_with("fivem_") { return Some("FiveM".into()); }
    if exe == "javaw.exe" && low.contains("minecraft") { return Some("Minecraft".into()); }
    let at = HOMES.iter().find_map(|h| low.find(h).map(|i| i + h.len()))?;
    let dir = path[at..].split('\\').next().filter(|d| at + d.len() < path.len())?; // a folder, not the program itself
    let d = dir.to_ascii_lowercase();
    if NOT.iter().any(|n| d.contains(n)) { return None; }
    tidy(dir)
}

/// Others may send anything, so it is cut short and stripped before it is shown.
pub fn tidy(s: &str) -> Option<String> {
    let t: String = s.chars().filter(|c| !c.is_control()).take(40).collect();
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// `app` is the number Steam knows the game by, which lets others start it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Game { pub name: String, pub app: Option<u32> }

/// Name of a running program's game, and its Steam number if it came from there.
pub fn find(path: &str) -> Option<Game> {
    let name = name(path)?;
    let app = steam(path);
    Some(Game { name: app.as_ref().and_then(|a| tidy(&a.1)).unwrap_or(name), app: app.map(|a| a.0) })
}
/// Steam keeps a small text file per game beside the folder of the games.
fn steam(path: &str) -> Option<(u32, String)> {
    const H: &str = "\\steamapps\\common\\";
    let at = path.to_ascii_lowercase().find(H)?;
    let dir = path[at + H.len()..].split('\\').next()?;
    std::fs::read_dir(&path[..at + 10]).ok()?.flatten().filter(|f| { let n = f.file_name().to_string_lossy().to_lowercase(); n.starts_with("appmanifest_") && n.ends_with(".acf") })
        .find_map(|f| manifest(&std::fs::read_to_string(f.path()).ok()?, dir))
}
fn manifest(text: &str, dir: &str) -> Option<(u32, String)> {
    let get = |k: &str| text.lines().find_map(|l| { let mut p = l.split('"').skip(1).step_by(2); (p.next()?.eq_ignore_ascii_case(k)).then(|| p.next().map(str::to_string))? });
    get("installdir").filter(|d| d.eq_ignore_ascii_case(dir))?;
    Some((get("appid")?.parse().ok()?, get("name").unwrap_or_default()))
}
/// The only Steam links ever opened: start a game, or join a lobby. No start options, no other commands.
pub fn steam_link(u: &str) -> bool {
    let num = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    let p: Vec<&str> = u.split('/').collect();
    matches!(p[..], ["steam:", "", "run", a] if num(a)) || matches!(p[..], ["steam:", "", "joinlobby", a, b, c] if num(a) && num(b) && num(c))
}

const ME: &str = "vox-io";
/// What a Vox I/O client tells about itself. Other clients never show this field.
/// `raw`: it does not remove its own noise, so whoever listens has to. Up to 0.13 that word is unknown and hides the game.
pub fn tag(g: Option<&Game>, raw: bool) -> String {
    let me = if raw { "vox-io raw" } else { ME };
    let Some(g) = g else { return me.into() };
    match g.app { Some(a) => format!("{me} app={a} game={}", g.name), None => format!("{me} game={}", g.name) }
}
pub fn is_raw(meta: &str) -> bool { meta == "vox-io raw" || meta.starts_with("vox-io raw ") }
pub fn is_vox(meta: &str) -> bool { meta == ME || meta.starts_with("vox-io ") }
pub fn read(meta: &str) -> Option<Game> {
    let r = meta.strip_prefix("vox-io ")?; let r = r.strip_prefix("raw ").unwrap_or(r);
    let (app, r) = match r.strip_prefix("app=") { Some(x) => { let (a, r) = x.split_once(' ')?; (a.parse().ok(), r) } None => (None, r) };
    Some(Game { name: tidy(r.strip_prefix("game=")?)?, app })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn games_are_told_from_programs() {
        let n = |p: &str| name(p);
        assert_eq!(n(r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe").unwrap(), "Counter-Strike 2");
        assert_eq!(n(r"C:\Program Files (x86)\Steam\steamapps\common\Hades II\Ship\Hades2.exe").unwrap(), "Hades II");
        assert_eq!(n(r"C:\Riot Games\VALORANT\live\VALORANT.exe").unwrap(), "VALORANT");
        assert_eq!(n(r"C:\بازی\Epic Games\Rocket\x.exe").unwrap(), "Rocket");
        assert_eq!(n(r"C:\Users\a\AppData\Roaming\.minecraft\runtime\java\bin\javaw.exe").unwrap(), "Minecraft");
        for p in [r"C:\Program Files\Epic Games\Launcher\Portal\x.exe", r"C:\Riot Games\Riot Client\RiotClientUx.exe", r"C:\Windows\explorer.exe", r"C:\S\steamapps\common\wallpaper_engine\wallpaper64.exe", r"C:\S\steamapps\common\x.exe", ""] { assert!(n(p).is_none(), "{p}"); }
    }
    #[test]
    fn the_tag_survives_and_strangers_are_not_vox() {
        let g = |n: &str, app| Game { name: n.into(), app };
        for x in [g("Dota 2", Some(570)), g("Minecraft", None)] { for raw in [false, true] { let t = tag(Some(&x), raw); assert_eq!(read(&t).unwrap(), x); assert!(is_vox(&t) && is_raw(&t) == raw); } }
        for raw in [false, true] { let t = tag(None, raw); assert!(is_vox(&t) && read(&t).is_none() && is_raw(&t) == raw); }
        assert!(!is_vox("") && !is_vox("vox-iox") && !is_vox("vox-io-bot") && read("game=x").is_none());
        assert_eq!(read(&tag(Some(&g(&"a\n".repeat(90), None)), false)).unwrap().name.len(), 40);
    }
    #[test]
    fn steam_number_and_links() {
        let m = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"installdir\"\t\t\"Counter-Strike Global Offensive\"\n}";
        assert_eq!(manifest(m, "counter-strike global offensive").unwrap(), (730, "Counter-Strike 2".into()));
        assert!(manifest(m, "Dota 2").is_none());
        assert!(steam_link("steam://run/730") && steam_link("steam://joinlobby/730/109775240/7656119"));
        for u in ["steam://run/730//-evil", "steam://run/", "steam://run/7a", "steam://install/730", "steam://run/730?x", "steam://joinlobby/730/1", "file:///c:/x"] { assert!(!steam_link(u), "{u}"); }
    }
}
