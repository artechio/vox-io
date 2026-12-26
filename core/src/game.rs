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

const ME: &str = "vox-io";
/// What a Vox I/O client tells about itself. Other clients never show this field.
pub fn tag(game: &str) -> String { if game.is_empty() { ME.into() } else { format!("{ME} game={game}") } }
pub fn is_vox(meta: &str) -> bool { meta == ME || meta.starts_with("vox-io ") }
pub fn read(meta: &str) -> Option<String> { tidy(meta.strip_prefix("vox-io game=")?) }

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
        assert_eq!(read(&tag("Dota 2")).unwrap(), "Dota 2");
        assert!(is_vox(&tag("")) && is_vox(&tag("Dota 2")) && read(&tag("")).is_none());
        assert!(!is_vox("") && !is_vox("vox-iox") && read("game=x").is_none());
        assert_eq!(read(&tag(&"a\n".repeat(90))).unwrap().len(), 40);
    }
}
