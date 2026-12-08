//! Library 2.0 launchers (MASTER_PROMPT Step 10): GOG Galaxy, EA app, Ubisoft Connect,
//! Battle.net, Xbox / Microsoft Store, Rockstar Games Launcher, Amazon Games and itch.io, plus
//! manually added games. Each reader is split into a pure parser (fixture-tested) and a small
//! Windows reader. Everything here only reads; a reader that fails returns no games for its own
//! launcher and never affects the others. Formats, launch commands and sources:
//! `docs/LAUNCHERS.md`.

use crate::{DetectedGame, Launch};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

/* --------------------------- Uninstall entries --------------------------- */

/// One "Apps & features" record (HKLM/HKCU `...\CurrentVersion\Uninstall\<key>`), as read.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct UninstallEntry {
    pub key: String,
    pub display_name: String,
    pub publisher: String,
    pub install_location: String,
    pub uninstall_string: String,
    /// KB, as Windows stores it.
    pub estimated_size: Option<u32>,
}

/// Battle.net games: (uid in the uninstall command, product code for `--exec="launch <code>"`,
/// name). From Playnite's BattleNetLibrary product table (see docs/LAUNCHERS.md).
const BATTLENET: &[(&str, &str, &str)] = &[
    ("wow", "WoW", "World of Warcraft"),
    ("diablo3", "D3", "Diablo III"),
    ("s2", "S2", "StarCraft II"),
    ("s1", "S1", "StarCraft"),
    ("hs_beta", "WTCG", "Hearthstone"),
    ("heroes", "Hero", "Heroes of the Storm"),
    ("prometheus", "Pro", "Overwatch 2"),
    ("viper", "VIPR", "Call of Duty: Black Ops 4"),
    ("odin", "ODIN", "Call of Duty: Modern Warfare"),
    ("w3", "W3", "Warcraft III: Reforged"),
    ("lazarus", "LAZR", "Call of Duty: MW2 Campaign Remastered"),
    ("zeus", "ZEUS", "Call of Duty: Black Ops Cold War"),
    ("wlby", "WLBY", "Crash Bandicoot 4"),
    ("osi", "OSI", "Diablo II: Resurrected"),
    ("rtro", "RTRO", "Blizzard Arcade Collection"),
    ("fore", "FORE", "Call of Duty: Vanguard"),
    ("anbs", "ANBS", "Diablo Immortal"),
    ("auks", "AUKS", "Call of Duty: Modern Warfare II"),
    ("fen", "Fen", "Diablo IV"),
    ("gryphon", "GRY", "Warcraft Rumble"),
    ("pinta", "PNTA", "Call of Duty: Modern Warfare III"),
];

/// Rockstar titles: (title id in the uninstall command, exe, name). From Playnite's
/// RockstarLibrary title table.
const ROCKSTAR: &[(&str, &str, &str)] = &[
    ("gta5", "PlayGTAV.exe", "Grand Theft Auto V"),
    ("gta5_gen9", "GTA5_Enhanced_BE.exe", "Grand Theft Auto V Enhanced"),
    ("rdr", "RDR.exe", "Red Dead Redemption"),
    ("rdr2", "RDR2.exe", "Red Dead Redemption 2"),
    ("lanoire", "LANoire.exe", "L.A. Noire"),
    ("mp3", "MaxPayne3.exe", "Max Payne 3"),
    ("lanoirevr", "LANoireVR.exe", "L.A. Noire: The VR Case Files"),
    ("gtasa", "gta_sa.exe", "Grand Theft Auto: San Andreas"),
    ("gta3", "gta3.exe", "Grand Theft Auto III"),
    ("gtavc", "gta-vc.exe", "Grand Theft Auto: Vice City"),
    ("bully", "Bully.exe", "Bully: Scholarship Edition"),
    ("gta4", "GTAIV.exe", "Grand Theft Auto IV"),
    ("gta3unreal", "LibertyCity.exe", "Grand Theft Auto III – The Definitive Edition"),
    (
        "gtavcunreal",
        "ViceCity.exe",
        "Grand Theft Auto: Vice City – The Definitive Edition",
    ),
    (
        "gtasaunreal",
        "SanAndreas.exe",
        "Grand Theft Auto: San Andreas – The Definitive Edition",
    ),
];

/// Without quotes or a trailing backslash (which would escape a closing quote in an argument).
fn unquote(s: &str) -> String {
    let t = s.trim().trim_matches('"').trim();
    let t = t.trim_end_matches(['\\', '/']);
    if t.ends_with(':') {
        format!("{t}\\")
    } else {
        t.to_string()
    }
}

/// The value after `flag` in a command line, up to the next space (or the end).
fn arg_after<'a>(cmd: &'a str, flag: &str) -> Option<&'a str> {
    let lower = cmd.to_ascii_lowercase();
    let i = lower.find(&flag.to_ascii_lowercase())? + flag.len();
    let rest = &cmd[i..];
    let v = rest.split(char::is_whitespace).next().unwrap_or("").trim_matches('"');
    (!v.is_empty()).then_some(v)
}

/// A launcher-safe id: letters, digits and `_ . -` only (it ends up in a URI or argument).
fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

fn entry_game(e: &UninstallEntry, launcher: &str, id: &str) -> DetectedGame {
    DetectedGame {
        id: format!("{launcher}:{id}"),
        name: e.display_name.clone(),
        launcher: launcher.into(),
        install_path: unquote(&e.install_location),
        size_gb: e.estimated_size.map(|kb| kb as f64 / 1_048_576.0),
        ..Default::default()
    }
}

/// Games from "Apps & features" records: GOG Galaxy, Battle.net, Rockstar, EA app and Ubisoft.
/// `gog_client` is GalaxyClient.exe when GOG Galaxy is installed (games then start through it).
pub fn from_uninstall(entries: &[UninstallEntry], gog_client: Option<&str>) -> Vec<DetectedGame> {
    let bnet_client = entries
        .iter()
        .find(|e| e.uninstall_string.to_ascii_lowercase().contains("-uid=battle.net"))
        .map(|e| {
            Path::new(&unquote(&e.install_location))
                .join("Battle.net.exe")
                .to_string_lossy()
                .into_owned()
        });
    let rockstar_client = entries.iter().find(|e| e.display_name == "Rockstar Games Launcher").map(|e| {
        Path::new(&unquote(&e.install_location))
            .join("Launcher.exe")
            .to_string_lossy()
            .into_owned()
    });
    let mut out = Vec::new();
    for e in entries {
        if e.display_name.is_empty() || unquote(&e.install_location).is_empty() {
            continue;
        }
        let publisher = e.publisher.to_ascii_lowercase();
        let lname = e.display_name.to_ascii_lowercase();
        let un = e.uninstall_string.to_ascii_lowercase();
        // GOG: "<numeric id>_is1" records published by GOG.com (Playnite's GogLibrary rule).
        if let Some(id) = e
            .key
            .strip_suffix("_is1")
            .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            if e.publisher == "GOG.com" && !e.display_name.starts_with("GOGPACK") {
                let mut g = entry_game(e, "gog", id);
                match gog_client {
                    Some(c) => {
                        g.launch = Some(Launch::Client {
                            exe: c.into(),
                            args: format!("/launchViaAutostart /gameId={id} /command=runGame /path=\"{}\"", g.install_path),
                        })
                    }
                    None => g.launch_note = Some("Install GOG Galaxy to start it from OTX.GNG, or start it from its own shortcut.".into()),
                }
                out.push(g);
            }
            continue;
        }
        // Battle.net: the Blizzard uninstaller names the product with --uid=<uid>.
        if un.contains("battle.net") && un.contains("--uid=") {
            let uid = arg_after(&e.uninstall_string, "--uid=").unwrap_or("").to_ascii_lowercase();
            if uid == "battle.net" || lname.ends_with("test") || lname.ends_with("beta") || !safe_id(&uid) {
                continue;
            }
            let mut g = entry_game(e, "battlenet", &uid);
            match (BATTLENET.iter().find(|(u, _, _)| *u == uid), &bnet_client) {
                (Some((_, code, _)), Some(c)) => {
                    g.launch = Some(Launch::Client {
                        exe: c.clone(),
                        args: format!("--exec=\"launch {code}\""),
                    })
                }
                _ => g.launch_note = Some("Start it from Battle.net.".into()),
            }
            out.push(g);
            continue;
        }
        // Rockstar: "...Launcher.exe ... -uninstall=<titleId>".
        if (un.contains("launcher.exe") || un.contains("uninstall.exe")) && un.contains("uninstall=") {
            let title = arg_after(&e.uninstall_string, "uninstall=").unwrap_or("").to_ascii_lowercase();
            if let Some((tid, exe, name)) = ROCKSTAR.iter().find(|(t, _, _)| *t == title) {
                let mut g = entry_game(e, "rockstar", tid);
                g.name = (*name).into();
                g.exe = Some((*exe).into());
                match &rockstar_client {
                    Some(c) => {
                        g.launch = Some(Launch::Client {
                            exe: c.clone(),
                            args: format!("-launchTitleInFolder \"{}\"", g.install_path),
                        })
                    }
                    None => g.launch_note = Some("Start it from the Rockstar Games Launcher.".into()),
                }
                out.push(g);
                continue;
            }
        }
        // The launchers themselves are not games.
        if [
            "battle.net",
            "ea app",
            "origin",
            "ubisoft connect",
            "uplay",
            "rockstar games launcher",
            "gog galaxy",
            "amazon games",
            "itch",
        ]
        .iter()
        .any(|x| lname == *x || lname.starts_with(&format!("{x} ")))
        {
            continue;
        }
        if publisher.contains("electronic arts") {
            let mut g = entry_game(e, "ea", &e.key);
            g.launch_note = Some("Start it from the EA app: it has no documented launch command.".into());
            out.push(g);
        } else if publisher.contains("ubisoft") {
            let mut g = entry_game(e, "ubisoft", &e.key);
            g.launch_note = Some("Start it from Ubisoft Connect.".into());
            out.push(g);
        }
    }
    out
}

fn uninstall_entries() -> Vec<UninstallEntry> {
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (hive, path) in roots {
        let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) else {
            continue;
        };
        for key in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey_with_flags(&key, KEY_READ) else {
                continue;
            };
            let s = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            out.push(UninstallEntry {
                display_name: s("DisplayName"),
                publisher: s("Publisher"),
                install_location: s("InstallLocation"),
                uninstall_string: s("UninstallString"),
                estimated_size: k.get_value::<u32, _>("EstimatedSize").ok(),
                key,
            });
        }
    }
    out
}

/// GalaxyClient.exe from `HKLM\SOFTWARE\(WOW6432Node\)GOG.com\GalaxyClient\paths` → `client`.
fn gog_client() -> Option<String> {
    [
        r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient\paths",
        r"SOFTWARE\GOG.com\GalaxyClient\paths",
    ]
    .iter()
    .find_map(|p| {
        let dir: String = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(p, KEY_READ)
            .ok()?
            .get_value("client")
            .ok()?;
        let exe = Path::new(&dir).join("GalaxyClient.exe");
        exe.is_file().then(|| exe.to_string_lossy().into_owned())
    })
}

/* ------------------------------ GOG Galaxy ------------------------------ */

/// The primary play task's program from a `goggame-<id>.info` file (GOG's own manifest in the
/// game folder): `playTasks[] { isPrimary, type: "FileTask", path }`.
pub fn gog_primary_exe(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let tasks = v.get("playTasks")?.as_array()?;
    let t = tasks
        .iter()
        .find(|t| t.get("isPrimary").and_then(|b| b.as_bool()) == Some(true))
        .or_else(|| tasks.first())?;
    if t.get("type").and_then(|x| x.as_str()) != Some("FileTask") {
        return None;
    }
    let p = t.get("path")?.as_str()?.replace('/', "\\");
    let f = Path::new(&p).file_name()?.to_string_lossy().into_owned();
    f.to_ascii_lowercase().ends_with(".exe").then_some(f)
}

/* ---------------------------- Ubisoft Connect ---------------------------- */

/// `HKLM\SOFTWARE\(WOW6432Node\)Ubisoft\Launcher\Installs\<id>` → `InstallDir`, as (id, dir).
pub fn ubisoft_games(installs: &[(String, String)]) -> Vec<DetectedGame> {
    installs
        .iter()
        .filter(|(id, dir)| id.bytes().all(|b| b.is_ascii_digit()) && !id.is_empty() && !dir.trim().is_empty())
        .map(|(id, dir)| {
            let dir = dir.replace('/', "\\").trim_end_matches('\\').to_string();
            DetectedGame {
                id: format!("ubisoft:{id}"),
                name: Path::new(&dir)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| id.clone()),
                launcher: "ubisoft".into(),
                install_path: dir,
                launch: Some(Launch::Uri {
                    uri: format!("uplay://launch/{id}"),
                }),
                ..Default::default()
            }
        })
        .collect()
}

fn ubisoft_installs() -> Vec<(String, String)> {
    for p in [
        r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
        r"SOFTWARE\Ubisoft\Launcher\Installs",
    ] {
        if let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(p, KEY_READ) {
            return root
                .enum_keys()
                .flatten()
                .filter_map(|id| {
                    let dir: String = root.open_subkey_with_flags(&id, KEY_READ).ok()?.get_value("InstallDir").ok()?;
                    Some((id, dir))
                })
                .collect();
        }
    }
    Vec::new()
}

/* --------------------------- Xbox / Microsoft Store --------------------------- */

/// What OTX needs from a game's `MicrosoftGame.config` (Microsoft GDK format).
#[derive(Debug, Clone, PartialEq)]
pub struct XboxConfig {
    pub identity_name: String,
    pub publisher: String,
    pub display_name: Option<String>,
    pub exe: Option<String>,
    pub app_id: Option<String>,
    pub logo: Option<String>,
}

/// The attribute `name` of the first `<tag ...>` element (a tiny reader for this one format).
fn xml_attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let start = xml
        .find(&format!("<{tag} "))
        .or_else(|| xml.find(&format!("<{tag}\n")))
        .or_else(|| xml.find(&format!("<{tag}\r")))?;
    let el = &xml[start..start + xml[start..].find('>')?];
    let mut rest = el;
    while let Some(i) = rest.find(name) {
        let before = rest[..i].chars().last();
        let after = rest[i + name.len()..].trim_start();
        if before.is_some_and(char::is_whitespace) && after.starts_with('=') {
            let v = after[1..].trim_start();
            let q = v.chars().next()?;
            if q == '"' || q == '\'' {
                let end = v[1..].find(q)?;
                return Some(
                    v[1..1 + end]
                        .replace("&amp;", "&")
                        .replace("&quot;", "\"")
                        .replace("&apos;", "'")
                        .replace("&lt;", "<")
                        .replace("&gt;", ">"),
                );
            }
        }
        rest = &rest[i + name.len()..];
    }
    None
}

pub fn parse_game_config(xml: &str) -> Option<XboxConfig> {
    let identity_name = xml_attr(xml, "Identity", "Name")?;
    let publisher = xml_attr(xml, "Identity", "Publisher")?;
    let display_name =
        xml_attr(xml, "ShellVisuals", "DefaultDisplayName").filter(|n| !n.starts_with("ms-resource:") && !n.trim().is_empty());
    Some(XboxConfig {
        identity_name,
        publisher,
        display_name,
        exe: xml_attr(xml, "Executable", "Name").and_then(|p| {
            Path::new(&p.replace('/', "\\"))
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
        }),
        app_id: xml_attr(xml, "Executable", "Id").filter(|i| safe_id(i)),
        logo: xml_attr(xml, "ShellVisuals", "Square480x480Logo").or_else(|| xml_attr(xml, "ShellVisuals", "Square150x150Logo")),
    })
}

/// A detected Xbox game from its folder (`<drive>:\XboxGames\<name>`) and config. `pfn` is the
/// package family name Windows derives from the identity (PackageFamilyNameFromId).
pub fn xbox_game(folder: &Path, c: &XboxConfig, pfn: Option<&str>) -> DetectedGame {
    let content = folder.join("Content");
    let mut g = DetectedGame {
        id: format!("xbox:{}", c.identity_name),
        name: c
            .display_name
            .clone()
            .unwrap_or_else(|| folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()),
        launcher: "xbox".into(),
        install_path: content.to_string_lossy().into_owned(),
        exe: c.exe.clone(),
        art: c
            .logo
            .as_deref()
            .filter(|l| !l.contains("..") && !l.contains(':'))
            .map(|l| content.join(l.replace('/', "\\")).to_string_lossy().into_owned()),
        ..Default::default()
    };
    match (pfn, &c.app_id) {
        (Some(pfn), Some(app)) if pfn.chars().all(|ch| ch.is_ascii_alphanumeric() || "._-".contains(ch)) => {
            g.launch = Some(Launch::Uri {
                uri: format!(r"shell:AppsFolder\{pfn}!{app}"),
            })
        }
        _ => g.launch_note = Some("Start it from the Xbox app.".into()),
    }
    g
}

/// Package family name from (name, publisher) through the documented appmodel API.
fn package_family_name(name: &str, publisher: &str) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Storage::Packaging::Appx::{PackageFamilyNameFromId, PACKAGE_ID};
    let mut n: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut p: Vec<u16> = publisher.encode_utf16().chain([0]).collect();
    let id = PACKAGE_ID {
        name: PWSTR(n.as_mut_ptr()),
        publisher: PWSTR(p.as_mut_ptr()),
        ..Default::default()
    };
    let mut buf = [0u16; 128];
    let mut len = buf.len() as u32;
    let r = unsafe { PackageFamilyNameFromId(&id, &mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    (r.0 == 0 && len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
}

fn xbox_games() -> Vec<DetectedGame> {
    let mut out = Vec::new();
    for d in b'C'..=b'Z' {
        let root = PathBuf::from(format!("{}:\\XboxGames", d as char));
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let folder = e.path();
            let Ok(xml) = std::fs::read_to_string(folder.join("Content").join("MicrosoftGame.config")) else {
                continue;
            };
            if let Some(c) = parse_game_config(&xml) {
                let pfn = package_family_name(&c.identity_name, &c.publisher);
                out.push(xbox_game(&folder, &c, pfn.as_deref()));
            }
        }
    }
    out
}

/* ------------------------------ Amazon Games ------------------------------ */

fn open_read_only(db: &Path) -> Option<rusqlite::Connection> {
    use rusqlite::OpenFlags;
    rusqlite::Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()
}

/// `%LOCALAPPDATA%\Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite`, table `DbSet`
/// (`Id`, `ProductTitle`, `InstallDirectory`, `Installed`). Opened read-only.
pub fn amazon_games(db: &Path) -> Vec<DetectedGame> {
    let Some(c) = open_read_only(db) else { return Vec::new() };
    let rows = (|| -> rusqlite::Result<Vec<(String, String, String)>> {
        let mut st = c.prepare("SELECT Id, ProductTitle, InstallDirectory FROM DbSet WHERE Installed = 1")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    })()
    .unwrap_or_default();
    rows.into_iter()
        .filter(|(id, _, dir)| safe_id(id) && !dir.is_empty())
        .map(|(id, title, dir)| DetectedGame {
            id: format!("amazon:{id}"),
            name: if title.is_empty() { id.clone() } else { title },
            launcher: "amazon".into(),
            install_path: dir,
            launch: Some(Launch::Uri {
                uri: format!("amazon-games://play/{id}"),
            }),
            ..Default::default()
        })
        .collect()
}

/* ------------------------------ itch.io ------------------------------ */

/// `%APPDATA%\itch\db\butler.db` (the itch app's database), opened read-only: installed
/// "caves" joined with their install location and game title. Experimental: butler's tables are
/// generated from its Go models, so a schema change makes this return nothing.
pub fn itch_games(db: &Path) -> Vec<DetectedGame> {
    let Some(c) = open_read_only(db) else { return Vec::new() };
    /// cave id, game title, install location, folder name.
    type Row = (String, Option<String>, String, String);
    let rows = (|| -> rusqlite::Result<Vec<Row>> {
        let mut st = c.prepare(
            "SELECT c.id, g.title, l.path, c.install_folder_name FROM caves c \
             JOIN install_locations l ON l.id = c.install_location_id \
             LEFT JOIN games g ON g.id = c.game_id",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.collect()
    })()
    .unwrap_or_default();
    rows.into_iter()
        .filter(|(_, _, path, folder)| !path.is_empty() && !folder.is_empty() && !folder.contains(['\\', '/']) && folder != "..")
        .map(|(id, title, path, folder)| DetectedGame {
            id: format!("itch:{id}"),
            name: title.unwrap_or_else(|| folder.clone()),
            launcher: "itch".into(),
            install_path: Path::new(&path).join(&folder).to_string_lossy().into_owned(),
            launch_note: Some("Start it from the itch app.".into()),
            ..Default::default()
        })
        .collect()
}

/* ------------------------------ Manual ------------------------------ */

/// A game the user added by its program file. Played by starting that file directly.
pub fn manual_game(exe_path: &str, name: Option<&str>) -> Option<DetectedGame> {
    let p = Path::new(exe_path);
    let file = p.file_name()?.to_string_lossy().into_owned();
    if !p.is_absolute() || !file.to_ascii_lowercase().ends_with(".exe") || exe_path.starts_with(r"\\") {
        return None;
    }
    // FNV-1a of the lower-cased path: a stable id that doesn't reveal the path.
    let h = crate::norm(exe_path)
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    Some(DetectedGame {
        id: format!("manual:{h:016x}"),
        name: name
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()),
        launcher: "manual".into(),
        install_path: p.parent()?.to_string_lossy().into_owned(),
        exe: Some(file),
        launch: Some(Launch::Exe { path: exe_path.into() }),
        ..Default::default()
    })
}

/* ------------------------------ Anti-cheat and art ------------------------------ */

/// Anti-cheat whose own folder ships inside the game folder (names only; nothing is opened).
pub fn anti_cheat_in_folder(install: &Path) -> Option<&'static str> {
    const MARKERS: &[(&str, &str)] = &[("easyanticheat", "eac"), ("easyanticheat_eos", "eac"), ("battleye", "battleye")];
    fn walk(dir: &Path, depth: u32) -> Option<&'static str> {
        let rd = std::fs::read_dir(dir).ok()?;
        let mut subs = Vec::new();
        for e in rd.flatten().take(400) {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            if let Some((_, id)) = MARKERS.iter().find(|(m, _)| *m == n) {
                return otx_monitor::policy::anticheat_products()
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| p.name.as_str());
            }
            subs.push(e.path());
        }
        if depth < 2 {
            return subs.iter().take(40).find_map(|s| walk(s, depth + 1));
        }
        None
    }
    walk(install, 0)
}

/// Steam's own cached library art for an app id, if it has a named file for it (newer Steam
/// versions also keep hash-named files, which aren't used).
pub fn steam_art(steam_root: &Path, appid: &str) -> Option<PathBuf> {
    let cache = steam_root.join("appcache").join("librarycache");
    let flat = ["library_600x900.jpg", "header.jpg"].map(|n| cache.join(format!("{appid}_{n}")));
    if let Some(p) = flat.into_iter().find(|p| p.is_file()) {
        return Some(p);
    }
    let dir = cache.join(appid);
    for name in ["library_600x900.jpg", "library_capsule.jpg", "header.jpg"] {
        if dir.join(name).is_file() {
            return Some(dir.join(name));
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten().take(50) {
                if e.path().join(name).is_file() {
                    return Some(e.path().join(name));
                }
            }
        }
    }
    None
}

/// A local picture for the game, if its launcher keeps one (no download).
pub fn local_art(g: &DetectedGame) -> Option<String> {
    let appid = g.id.strip_prefix("steam:")?;
    steam_art(&crate::steam_root()?, appid).map(|p| p.to_string_lossy().into_owned())
}

/* ------------------------------ All of them ------------------------------ */

/// Every launcher in this module, each isolated: a panic or error in one returns nothing for it.
pub fn installed() -> Vec<DetectedGame> {
    fn quietly(name: &str, f: impl FnOnce() -> Vec<DetectedGame> + std::panic::UnwindSafe) -> Vec<DetectedGame> {
        std::panic::catch_unwind(f).unwrap_or_else(|_| {
            eprintln!("otx-games: the {name} reader failed; its games are skipped");
            Vec::new()
        })
    }
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).ok();
    let roaming = std::env::var("APPDATA").map(PathBuf::from).ok();
    let mut out = Vec::new();
    out.extend(quietly("Ubisoft Connect", || ubisoft_games(&ubisoft_installs())));
    out.extend(quietly("Apps & features", || {
        from_uninstall(&uninstall_entries(), gog_client().as_deref())
    }));
    out.extend(quietly("Xbox", xbox_games));
    out.extend(quietly("Amazon Games", move || {
        local
            .map(|l| amazon_games(&l.join(r"Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite")))
            .unwrap_or_default()
    }));
    out.extend(quietly("itch", move || {
        roaming.map(|r| itch_games(&r.join(r"itch\db\butler.db"))).unwrap_or_default()
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

    fn fixture(rel: &str) -> String {
        std::fs::read_to_string(Path::new(FIX).join(rel)).unwrap()
    }

    fn db_from(sql_fixture: &str) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("db.sqlite");
        rusqlite::Connection::open(&p)
            .unwrap()
            .execute_batch(&fixture(sql_fixture))
            .unwrap();
        (d, p)
    }

    #[test]
    fn uninstall_records_find_gog_battlenet_rockstar_ea_and_ubisoft() {
        let entries: Vec<UninstallEntry> = serde_json::from_str(&fixture("uninstall/entries.json")).unwrap();
        let games = from_uninstall(&entries, Some(r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe"));
        let by = |id: &str| {
            games
                .iter()
                .find(|g| g.id == id)
                .unwrap_or_else(|| panic!("{id} missing: {games:#?}"))
        };

        let gog = by("gog:1207658924");
        assert_eq!(gog.name, "Example Quest");
        assert_eq!(
            gog.launch,
            Some(Launch::Client {
                exe: r"C:\Program Files (x86)\GOG Galaxy\GalaxyClient.exe".into(),
                args: r#"/launchViaAutostart /gameId=1207658924 /command=runGame /path="D:\GOG Games\Example Quest""#.into()
            })
        );
        let ow = by("battlenet:prometheus");
        assert_eq!(
            ow.launch,
            Some(Launch::Client {
                exe: r"C:\Program Files (x86)\Battle.net\Battle.net.exe".into(),
                args: r#"--exec="launch Pro""#.into()
            })
        );
        assert!(
            by("battlenet:unknownprod").launch.is_none(),
            "unknown products start from Battle.net"
        );
        let r = by("rockstar:rdr2");
        assert_eq!(r.exe.as_deref(), Some("RDR2.exe"));
        assert_eq!(
            r.launch,
            Some(Launch::Client {
                exe: r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe".into(),
                args: r#"-launchTitleInFolder "D:\Rockstar\Red Dead Redemption 2""#.into()
            })
        );
        let ea = by("ea:{11111111-2222-3333-4444-555555555555}");
        assert!(ea.launch.is_none() && ea.launch_note.as_deref().unwrap().contains("EA app"));
        assert!(by("ubisoft:Uplay Install 5595").launch.is_none());
        // Launchers, betas, packs and other programs are not games.
        for not in [
            "Battle.net",
            "EA app",
            "Rockstar Games Launcher",
            "Some Beta",
            "GOGPACK",
            "Notepad++",
        ] {
            assert!(!games.iter().any(|g| g.name.starts_with(not)), "{not} listed");
        }
        assert_eq!(games.len(), 6, "{games:#?}");
        // Without GOG Galaxy the game is still listed, with a note.
        let no_client = from_uninstall(&entries, None);
        assert!(no_client
            .iter()
            .any(|g| g.id == "gog:1207658924" && g.launch.is_none() && g.launch_note.is_some()));
    }

    #[test]
    fn gog_manifest_gives_the_primary_program() {
        assert_eq!(
            gog_primary_exe(&fixture("gog/goggame-1207658924.info")).as_deref(),
            Some("ExampleQuest.exe")
        );
        assert_eq!(
            gog_primary_exe(r#"{"playTasks":[{"isPrimary":true,"type":"URLTask","link":"https://x"}]}"#),
            None
        );
        assert_eq!(gog_primary_exe("not json"), None);
    }

    #[test]
    fn ubisoft_installs_become_uplay_launches() {
        let v: Vec<(String, String)> = serde_json::from_str(&fixture("ubisoft/installs.json")).unwrap();
        let g = ubisoft_games(&v);
        assert_eq!(g.len(), 1, "non-numeric ids and empty folders are skipped");
        assert_eq!(g[0].name, "Example Siege");
        assert_eq!(g[0].install_path, r"D:\Ubisoft Game Launcher\games\Example Siege");
        assert_eq!(
            g[0].launch,
            Some(Launch::Uri {
                uri: "uplay://launch/635".into()
            })
        );
    }

    #[test]
    fn xbox_game_config_parses() {
        let c = parse_game_config(&fixture("xbox/MicrosoftGame.config")).unwrap();
        assert_eq!(c.identity_name, "ExampleStudio.ExampleRacer");
        assert_eq!(c.publisher, "CN=00000000-1111-2222-3333-444444444444");
        assert_eq!(c.display_name.as_deref(), Some("Example Racer & Friends"));
        assert_eq!(c.exe.as_deref(), Some("ExampleRacer.exe"));
        assert_eq!(c.app_id.as_deref(), Some("Game"));
        let g = xbox_game(
            Path::new(r"E:\XboxGames\Example Racer"),
            &c,
            Some("ExampleStudio.ExampleRacer_abcdefghjkmnp"),
        );
        assert_eq!(
            g.launch,
            Some(Launch::Uri {
                uri: r"shell:AppsFolder\ExampleStudio.ExampleRacer_abcdefghjkmnp!Game".into()
            })
        );
        assert_eq!(g.art.as_deref(), Some(r"E:\XboxGames\Example Racer\Content\Assets\LargeLogo.png"));
        assert!(xbox_game(Path::new(r"E:\XboxGames\x"), &c, None).launch.is_none());
        assert!(parse_game_config("<Game></Game>").is_none());
    }

    /// Read-only: the documented API derives a family name in the 13-character publisher-id form.
    #[test]
    fn package_family_name_comes_from_windows() {
        let pfn = package_family_name("ExampleStudio.ExampleRacer", "CN=00000000-1111-2222-3333-444444444444").unwrap();
        let (name, id) = pfn.split_once('_').unwrap();
        assert_eq!(name, "ExampleStudio.ExampleRacer");
        assert_eq!(id.len(), 13);
    }

    #[test]
    fn amazon_database_is_read_only_and_parsed() {
        let (_d, p) = db_from("amazon/GameInstallInfo.sql");
        let before = std::fs::read(&p).unwrap();
        let g = amazon_games(&p);
        assert_eq!(g.len(), 1, "uninstalled rows are skipped: {g:#?}");
        assert_eq!(g[0].name, "Example Galaxy");
        assert_eq!(
            g[0].launch,
            Some(Launch::Uri {
                uri: "amazon-games://play/amzn1.adg.product.0000-example".into()
            })
        );
        assert_eq!(std::fs::read(&p).unwrap(), before, "the launcher's database is never written");
        assert!(amazon_games(Path::new(r"C:\does\not\exist.sqlite")).is_empty());
    }

    #[test]
    fn itch_database_is_parsed_and_bad_folders_are_skipped() {
        let (_d, p) = db_from("itch/butler.sql");
        let g = itch_games(&p);
        assert_eq!(g.len(), 1, "{g:#?}");
        assert_eq!(g[0].name, "Example Jam Game");
        assert_eq!(g[0].install_path, r"C:\Users\Player\AppData\Roaming\itch\apps\example-jam-game");
        assert!(g[0].launch.is_none());
        // A different schema fails quietly.
        let (_d2, p2) = db_from("amazon/GameInstallInfo.sql");
        assert!(itch_games(&p2).is_empty());
    }

    #[test]
    fn manual_games_start_their_own_program() {
        let g = manual_game(r"D:\Games\Indie\Indie.exe", Some("  My Indie  ")).unwrap();
        assert_eq!(g.name, "My Indie");
        assert_eq!(g.launcher, "manual");
        assert_eq!(
            g.launch,
            Some(Launch::Exe {
                path: r"D:\Games\Indie\Indie.exe".into()
            })
        );
        assert_eq!(g.id, manual_game(r"d:\games\indie\INDIE.EXE", None).unwrap().id);
        for bad in [r"Indie.exe", r"D:\Games\readme.txt", r"\\server\share\x.exe"] {
            assert!(manual_game(bad, None).is_none(), "{bad}");
        }
    }

    #[test]
    fn anti_cheat_folders_and_steam_art_are_found() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Game/EasyAntiCheat")).unwrap();
        assert_eq!(anti_cheat_in_folder(d.path()), Some("Easy Anti-Cheat"));
        let e = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(e.path().join("BattlEye")).unwrap();
        assert!(anti_cheat_in_folder(e.path()).is_some_and(|n| n.contains("BattlEye")));
        assert_eq!(anti_cheat_in_folder(d.path().join("Game/EasyAntiCheat").as_path()), None);

        let s = tempfile::tempdir().unwrap();
        let cache = s.path().join("appcache/librarycache");
        std::fs::create_dir_all(cache.join("730/abc")).unwrap();
        assert_eq!(steam_art(s.path(), "730"), None);
        std::fs::write(cache.join("730/abc/library_600x900.jpg"), b"x").unwrap();
        assert!(steam_art(s.path(), "730").unwrap().ends_with("library_600x900.jpg"));
        std::fs::write(cache.join("730_header.jpg"), b"x").unwrap();
        assert!(steam_art(s.path(), "730").unwrap().ends_with("730_header.jpg"));
    }

    #[test]
    fn xml_attr_handles_spacing_and_lookalike_names() {
        let x = "<Root><Executable\n   TargetName=\"no\" Name='bin/a.exe' Id=\"G\" /></Root>";
        assert_eq!(xml_attr(x, "Executable", "Name").as_deref(), Some("bin/a.exe"));
        assert_eq!(xml_attr(x, "Executable", "Id").as_deref(), Some("G"));
        assert_eq!(xml_attr(x, "Missing", "Name"), None);
    }
}
