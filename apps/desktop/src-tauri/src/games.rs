//! Library and Game Mode commands (app side). Games are launched by id only: the UI cannot pass
//! an arbitrary command line, and launch commands are built by the scanner (docs/LAUNCHERS.md). Per-game GPU preference and fullscreen-optimizations flags are
//! per-user registry values applied with a snapshot (reverted from "What OTX.GNG changed").

use crate::AppState;
use otx_games::{DetectedGame, Launch};
use otx_protocol::{ProcessRef, Request, Response, SessionProfile, SessionReport};
use otx_tweaks::model::{Op, RegValue, Root};
use std::path::Path;
use std::sync::Mutex;

#[derive(Default)]
pub struct Library {
    pub games: Mutex<Vec<DetectedGame>>,
}

/// Games the user added by hand: `%LOCALAPPDATA%\OTX.GNG\manual-games.json`.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
struct ManualEntry {
    path: String,
    name: String,
}

fn manual_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("OTX.GNG");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("manual-games.json"))
}

fn manual_load() -> Vec<ManualEntry> {
    manual_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn manual_save(v: &[ManualEntry]) -> Result<(), String> {
    let p = manual_path().ok_or("no app data folder")?;
    std::fs::write(p, serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn scan_all() -> Vec<DetectedGame> {
    let mut games = otx_games::scan();
    for m in manual_load() {
        if let Some(mut g) = otx_games::launchers::manual_game(&m.path, Some(&m.name)) {
            if Path::new(&m.path).is_file() {
                g.anti_cheat = g.exe.as_deref().and_then(otx_games::anti_cheat_for).map(str::to_string);
                // A launcher game added by hand again keeps its launcher entry.
                if !games
                    .iter()
                    .any(|x| otx_games::norm(&x.install_path) == otx_games::norm(&g.install_path))
                {
                    games.push(g);
                }
            }
        }
    }
    games
}

#[tauri::command]
pub async fn games_scan(state: tauri::State<'_, AppState>) -> Result<Vec<DetectedGame>, String> {
    let games = tokio::task::spawn_blocking(scan_all).await.map_err(|e| e.to_string())?;
    *state.library.games.lock().unwrap_or_else(|p| p.into_inner()) = games.clone();
    Ok(games)
}

/// Why a program can't be added as a game (Part 3: protected programs are never games).
fn manual_refusal(path: &str) -> Option<&'static str> {
    let p = Path::new(path);
    let lower = path.to_ascii_lowercase();
    let exe = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    if !p.is_absolute() || path.starts_with(r"\\") || !lower.ends_with(".exe") {
        Some("Choose a program file (.exe) on this PC.")
    } else if !p.is_file() {
        Some("That file doesn't exist.")
    } else if lower.contains(r"\windows\") || otx_monitor::policy::is_protected(&exe) || otx_monitor::policy::is_anticheat(&exe) {
        Some("Windows, security and anti-cheat programs can't be added as games.")
    } else {
        None
    }
}

/// Adds a game by its program file. Returns the game as the Library shows it.
#[tauri::command]
pub async fn games_add_manual(state: tauri::State<'_, AppState>, path: String, name: String) -> Result<DetectedGame, String> {
    let path = path.trim().trim_matches('"').to_string();
    if let Some(why) = manual_refusal(&path) {
        return Err(why.into());
    }
    let g = otx_games::launchers::manual_game(&path, Some(&name)).ok_or("Choose a program file (.exe) on this PC.")?;
    let mut list = manual_load();
    list.retain(|m| otx_games::norm(&m.path) != otx_games::norm(&path));
    list.push(ManualEntry {
        path,
        name: g.name.clone(),
    });
    if list.len() > 500 {
        return Err("Too many manually added games.".into());
    }
    manual_save(&list)?;
    state.library.games.lock().unwrap_or_else(|p| p.into_inner()).push(g.clone());
    Ok(g)
}

#[tauri::command]
pub async fn games_remove_manual(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    let mut list = manual_load();
    list.retain(|m| otx_games::launchers::manual_game(&m.path, None).is_none_or(|g| g.id != id));
    manual_save(&list)?;
    state.library.games.lock().unwrap_or_else(|p| p.into_inner()).retain(|g| g.id != id);
    Ok(())
}

/// The game's local picture as a data URL (from the launcher's own cache; nothing downloaded).
#[tauri::command]
pub async fn game_art(state: tauri::State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    let g = game(&state, &id)?;
    let Some(p) = g.art else { return Ok(None) };
    tokio::task::spawn_blocking(move || {
        let lower = p.to_ascii_lowercase();
        let mime = if lower.ends_with(".png") {
            "image/png"
        } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            "image/jpeg"
        } else {
            return None;
        };
        let meta = std::fs::metadata(&p).ok()?;
        if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
            return None;
        }
        Some(format!("data:{mime};base64,{}", b64(&std::fs::read(&p).ok()?)))
    })
    .await
    .map_err(|e| e.to_string())
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn game(state: &AppState, id: &str) -> Result<DetectedGame, String> {
    state
        .library
        .games
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|g| g.id == id)
        .cloned()
        .ok_or_else(|| "Unknown game; rescan the Library.".to_string())
}

/// URI schemes OTX.GNG hands to Windows, each built by the scanner from a launcher's own id.
const URI_PREFIXES: &[&str] = &[
    "steam://rungameid/",
    "com.epicgames.launcher://apps/",
    "uplay://launch/",
    "amazon-games://play/",
    r"shell:AppsFolder\",
];

/// Launcher programs OTX.GNG starts, by library launcher.
const CLIENTS: &[(&str, &str)] = &[
    ("riot", "riotclientservices.exe"),
    ("gog", "galaxyclient.exe"),
    ("battlenet", "battle.net.exe"),
    ("rockstar", "launcher.exe"),
];

/// What Play does for this game, checked again here (MASTER_PROMPT Step 10: launcher games start
/// through their launcher; only manually added games start their own program).
fn launch_check(g: &DetectedGame) -> Result<&Launch, String> {
    let not = || g.launch_note.clone().unwrap_or_else(|| "Start it from its launcher.".into());
    match &g.launch {
        Some(l @ Launch::Uri { uri }) if URI_PREFIXES.iter().any(|p| uri.starts_with(p)) && !uri.contains(['"', ' ', '\n']) => Ok(l),
        Some(l @ Launch::Client { exe, args }) => {
            let file = Path::new(exe)
                .file_name()
                .map(|f| f.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !CLIENTS.contains(&(g.launcher.as_str(), file.as_str())) || args.contains(['\n', '\r', '&', '|']) {
                return Err(not());
            }
            Ok(l)
        }
        Some(l @ Launch::Exe { .. }) if g.launcher == "manual" => Ok(l),
        _ => Err(not()),
    }
}

/// Starts a library game through its launcher (or, for games added by hand, its program). Games
/// are started by id only: the UI can't pass a command line.
#[tauri::command]
pub async fn game_launch(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    let g = game(&state, &id)?;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    match launch_check(&g)? {
        Launch::Uri { uri } => {
            // explorer.exe hands registered URI schemes (and shell:AppsFolder) to their owner.
            // Absolute path, so a planted explorer.exe in the working directory is never run.
            let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            std::process::Command::new(Path::new(&windir).join("explorer.exe"))
                .arg(uri)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Launch::Client { exe, args } => {
            if !Path::new(exe).is_file() {
                return Err(format!(
                    "{} wasn't found; start the game from its launcher.",
                    Path::new(exe).display()
                ));
            }
            std::process::Command::new(exe).raw_arg(args).spawn().map_err(|e| e.to_string())?;
        }
        Launch::Exe { path } => {
            let p = Path::new(path);
            if !p.is_file() {
                return Err("The game's program file is gone; add it again.".into());
            }
            std::process::Command::new(p)
                .current_dir(p.parent().unwrap_or(Path::new(".")))
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Part 3 check for imported profiles: why each app can't be closed or calmed (None = fine).
#[tauri::command]
pub fn profile_vet(exes: Vec<String>) -> Vec<Option<String>> {
    exes.iter()
        .take(200)
        .map(|e| crate::background::refusal_for(e).map(str::to_string))
        .collect()
}

#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShapeCheck {
    /// "allowed" | "never" | "suspended"
    kind: &'static str,
    why: Option<&'static str>,
}

/// Traffic Shaper and "pause during play" safeguards for the UI (the Core checks again).
#[tauri::command]
pub fn shape_vet(exes: Vec<String>, game: Option<String>) -> Vec<ShapeCheck> {
    use otx_monitor::policy::{shape_verdict, ShapeVerdict};
    exes.iter()
        .take(200)
        .map(|e| match shape_verdict(e, game.as_deref()) {
            ShapeVerdict::Allowed => ShapeCheck {
                kind: "allowed",
                why: None,
            },
            ShapeVerdict::Never(w) => ShapeCheck {
                kind: "never",
                why: Some(w),
            },
            ShapeVerdict::Suspended(w) => ShapeCheck {
                kind: "suspended",
                why: Some(w),
            },
        })
        .collect()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGame {
    game_id: String,
    exe: String,
    process: ProcessRef,
}

/// Which library games are running right now (by exe name; no process is opened).
#[tauri::command]
pub async fn games_running(state: tauri::State<'_, AppState>) -> Result<Vec<RunningGame>, String> {
    let lib: Vec<(String, String)> = state
        .library
        .games
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .filter_map(|g| g.exe.clone().map(|e| (g.id.clone(), e.to_ascii_lowercase())))
        .collect();
    tokio::task::spawn_blocking(move || {
        let procs = otx_monitor::nt::snapshot(otx_monitor::nt::SHARED_MAX_AGE).unwrap_or_default();
        let mut out = Vec::new();
        for p in procs.iter() {
            let n = p.name.to_ascii_lowercase();
            // Library games first, then known games from the offline knowledge file.
            let id = lib.iter().find(|(_, e)| *e == n).map(|(id, _)| id.clone()).or_else(|| {
                otx_monitor::policy::lookup(&n)
                    .filter(|k| k.category == "game")
                    .map(|_| format!("known:{n}"))
            });
            if let Some(game_id) = id {
                if !out.iter().any(|r: &RunningGame| r.game_id == game_id) {
                    out.push(RunningGame {
                        game_id,
                        exe: p.name.clone(),
                        process: ProcessRef {
                            pid: p.pid,
                            create_time: p.create_time,
                        },
                    });
                }
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// Applies per-game GPU preference (0 default, 1 power saving, 2 high performance) and the
/// fullscreen-optimizations flag. Both are per-user values keyed by the exe's full path.
#[tauri::command]
pub async fn game_settings(state: tauri::State<'_, AppState>, id: String, gpu: u32, fso_off: bool) -> Result<Vec<String>, String> {
    let g = game(&state, &id)?;
    let exe = g.exe.clone().ok_or("This game's executable was not found.")?;
    tokio::task::spawn_blocking(move || {
        let path = otx_games::find_exe_path(Path::new(&g.install_path), &exe).ok_or("Executable not found in the install folder.")?;
        let p = path.to_string_lossy().to_string();
        let mut changes = Vec::new();
        let gpu_ops = if gpu == 0 {
            vec![]
        } else {
            vec![Op::Reg {
                root: Root::Hkcu,
                key: r"Software\Microsoft\DirectX\UserGpuPreferences".into(),
                name: p.clone(),
                value: RegValue::Sz(format!("GpuPreference={};", gpu.min(2))),
            }]
        };
        changes.extend(crate::boost::set_user_ops(
            &format!("game-gpu:{id}"),
            &format!("{}: GPU preference", g.name),
            gpu_ops,
        )?);
        let fso_ops = if fso_off {
            vec![Op::Reg {
                root: Root::Hkcu,
                key: r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers".into(),
                name: p,
                value: RegValue::Sz("~ DISABLEDXMAXIMIZEDWINDOWEDMODE".into()),
            }]
        } else {
            vec![]
        };
        changes.extend(crate::boost::set_user_ops(
            &format!("game-fso:{id}"),
            &format!("{}: fullscreen optimizations off", g.name),
            fso_ops,
        )?);
        Ok(changes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn session_start(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    game: Option<ProcessRef>,
    profile: SessionProfile,
    dry_run: bool,
) -> Result<SessionReport, String> {
    match state.core.call(Request::StartSession { game, profile, dry_run }).await {
        Ok(Response::Session(r)) => {
            if !dry_run {
                crate::tray::set_boost(&app, true);
            }
            Ok(r)
        }
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) if e.link != otx_protocol::CoreLink::Connected => {
            Err("Game Mode needs the OTX.GNG Core service, which is not running.".into())
        }
        Err(e) => Err(e.message),
    }
}

#[tauri::command]
pub async fn session_end(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<SessionReport, String> {
    match state.core.call(Request::EndSession).await {
        Ok(Response::Session(r)) => {
            crate::tray::set_boost(&app, false);
            Ok(r)
        }
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) => Err(e.message),
    }
}

#[tauri::command]
pub async fn capture_start(state: tauri::State<'_, AppState>, target: ProcessRef) -> Result<(), String> {
    if state.bench.busy() {
        return Err("Benchmark Lab is measuring a run: try again when it ends.".into());
    }
    // One capture at a time: a session being recorded loses its frame data (its report says so).
    if state.recorder.is_recording() {
        state.recorder.capture_taken.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    match state.core.call(Request::StartCapture { target }).await {
        Ok(_) => Ok(()),
        Err(e) if e.link != otx_protocol::CoreLink::Connected => Err("Frame capture needs the OTX.GNG Core service.".into()),
        Err(e) => Err(e.message),
    }
}

#[tauri::command]
pub async fn capture_stop(state: tauri::State<'_, AppState>) -> Result<Vec<f32>, String> {
    match state.core.call(Request::StopCapture).await {
        Ok(Response::Capture(ft)) => Ok(ft),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) => Err(e.message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(launcher: &str, launch: Option<Launch>) -> DetectedGame {
        DetectedGame {
            id: "x".into(),
            launcher: launcher.into(),
            launch,
            ..Default::default()
        }
    }

    #[test]
    fn play_only_uses_launcher_commands_and_manual_programs() {
        let uri = |u: &str| Some(Launch::Uri { uri: u.into() });
        assert!(launch_check(&g("steam", uri("steam://rungameid/730"))).is_ok());
        assert!(launch_check(&g("xbox", uri(r"shell:AppsFolder\A.B_123!Game"))).is_ok());
        assert!(launch_check(&g("steam", uri("file:///C:/x.exe"))).is_err());
        assert!(launch_check(&g("steam", uri("steam://rungameid/1 \"x"))).is_err());
        let client = |e: &str| {
            Some(Launch::Client {
                exe: e.into(),
                args: "--exec=\"launch Pro\"".into(),
            })
        };
        assert!(launch_check(&g("battlenet", client(r"C:\B\Battle.net.exe"))).is_ok());
        assert!(launch_check(&g("battlenet", client(r"C:\B\cmd.exe"))).is_err());
        assert!(launch_check(&g("gog", client(r"C:\B\Battle.net.exe"))).is_err());
        let exe = Some(Launch::Exe {
            path: r"D:\g\g.exe".into(),
        });
        assert!(launch_check(&g("manual", exe.clone())).is_ok());
        assert!(
            launch_check(&g("steam", exe)).is_err(),
            "launcher games never start their exe directly"
        );
        let mut ea = g("ea", None);
        ea.launch_note = Some("Start it from the EA app.".into());
        assert_eq!(launch_check(&ea).unwrap_err(), "Start it from the EA app.");
    }

    #[test]
    fn manual_games_refuse_windows_and_protected_programs() {
        assert!(manual_refusal(r"C:\Windows\System32\notepad.exe").is_some());
        assert!(manual_refusal(r"relative.exe").is_some());
        assert!(manual_refusal(r"C:\nope\missing.exe").is_some());
        let me = std::env::current_exe().unwrap();
        assert_eq!(manual_refusal(&me.to_string_lossy()), None);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(b64(b""), "");
        assert_eq!(b64(b"f"), "Zg==");
        assert_eq!(b64(b"fo"), "Zm8=");
        assert_eq!(b64(b"foobar"), "Zm9vYmFy");
    }
}
