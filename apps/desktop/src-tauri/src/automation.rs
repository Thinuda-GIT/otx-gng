//! Background automation that must keep working while the window is closed to the tray (the
//! web view is destroyed then, to free its memory):
//! * game watcher (detection 2.0, `otx_sessions::detect`): the user's marks, library games, the deny
//!   list, known games, and fullscreen foreground apps that present frames like a game (a 3 s probe
//!   through the Core's DXGI capture, once per process). Every 5 s with no window and no game, 1 s
//!   with the window visible, 2 s during a game — `sampling::rates`;
//! * session recorder (`recorder`): records every detected game run;
//! * automatic Game Mode: starts a Core session with the game's profile when a game starts.
//!
//! The UI pushes its settings and profiles here with `set_automation`; events tell the UI (when
//! open) what happened.

use crate::AppState;
use otx_protocol::{PriorityLevel, ProcessRef, Request, Response, SessionProfile};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct Automation {
    pub config: Mutex<AutoConfig>,
    pub(crate) current: Mutex<Option<Running>>,
    /// Present-rate probes already done: (pid, create time) → FPS (None = could not measure).
    probed: Mutex<HashMap<(u32, u64), Option<f32>>>,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoConfig {
    pub auto_game_mode: bool,
    /// game id → profile; "default" is used for games without their own profile.
    pub profiles: HashMap<String, SessionProfile>,
    /// Lower-case exe → the user's own "This is a game" (true) / "Not a game" (false).
    pub user_marks: HashMap<String, bool>,
    pub record_sessions: bool,
    pub sessions_max: u32,
    pub sessions_max_mb: u32,
    /// Profiles 2.0 parts that run in the user's session: game id → apps to close, recording.
    pub extras: HashMap<String, GameExtras>,
    /// The keep-untouched list (never closed).
    pub keep: Vec<String>,
    /// Mini HUD look (Step 13); whether it shows is per game (`GameExtras::hud`).
    pub hud: HudLook,
    /// The UI's Dry run switch: automatic Game Mode and the tray Boost only simulate.
    pub dry_run: bool,
}

#[derive(Clone, Copy, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HudLook {
    pub corner: otx_hud::Corner,
    pub style: otx_hud::Style,
}

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameExtras {
    pub close: Vec<crate::background::CloseApp>,
    /// None: follow the global "Record sessions" setting.
    pub record: Option<bool>,
    /// The profile allows the Mini HUD (for strict anti-cheat games only after the notice).
    pub hud: bool,
}

impl Default for AutoConfig {
    fn default() -> Self {
        Self {
            auto_game_mode: false,
            profiles: HashMap::new(),
            user_marks: HashMap::new(),
            record_sessions: true,
            sessions_max: otx_sessions::store::DEFAULT_MAX_SESSIONS,
            sessions_max_mb: (otx_sessions::store::DEFAULT_MAX_BYTES / 1024 / 1024) as u32,
            extras: HashMap::new(),
            keep: Vec::new(),
            hud: HudLook::default(),
            dry_run: false,
        }
    }
}

#[derive(Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Running {
    pub game_id: String,
    pub exe: String,
    pub process: ProcessRef,
    /// Why it counts as a game (shown in the UI, e.g. "in your game library").
    pub reason: String,
}

/// The last settings the UI pushed, kept on disk so automation, the tray and the Mini HUD follow
/// them after an autostart into the tray (no web view runs then).
fn config_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("OTX.GNG");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("automation.json"))
}

/// Loads the saved settings (at start); defaults when there are none or they don't parse.
pub fn load_saved(state: &AppState) {
    let saved = config_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<AutoConfig>(&b).ok());
    if let Some(c) = saved {
        *state.automation.config.lock().unwrap_or_else(|p| p.into_inner()) = c;
    }
}

#[tauri::command]
pub fn set_automation(state: tauri::State<'_, AppState>, config: serde_json::Value) -> Result<(), String> {
    let parsed: AutoConfig = serde_json::from_value(config.clone()).map_err(|e| e.to_string())?;
    *state.automation.config.lock().unwrap_or_else(|p| p.into_inner()) = parsed;
    if let Some(p) = config_path() {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, config.to_string())
            .and_then(|_| std::fs::rename(&tmp, &p))
            .is_err()
        {
            tracing::warn!("couldn't save the automation settings");
        }
    }
    Ok(())
}

#[tauri::command]
pub fn running_game(state: tauri::State<'_, AppState>) -> Option<Running> {
    state.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Detection 2.0. `library` is (game id, lower-case exe). Returns the running game, if any.
/// `probe` measures a process's present rate (FPS); it is only called for a fullscreen foreground
/// app that no other signal decides.
pub fn detect(
    library: &[(String, String)],
    marks: &HashMap<String, bool>,
    current: Option<&Running>,
    probed: &Mutex<HashMap<(u32, u64), Option<f32>>>,
    probe: &dyn Fn(ProcessRef) -> Option<f32>,
) -> Option<Running> {
    use otx_sessions::detect::{decide, Signals, Verdict};
    let procs = otx_monitor::nt::snapshot(otx_monitor::nt::SHARED_MAX_AGE).ok()?;
    let r = |p: &otx_monitor::nt::RawProcess| ProcessRef {
        pid: p.pid,
        create_time: p.create_time,
    };
    // A game stays detected while it runs (alt-tab does not end it), unless the user un-marks it.
    if let Some(cur) = current {
        let alive = procs
            .iter()
            .any(|p| p.pid == cur.process.pid && p.create_time == cur.process.create_time);
        if alive && marks.get(&cur.exe.to_ascii_lowercase()) != Some(&false) {
            return Some(cur.clone());
        }
    }
    let signals = |exe: &str| {
        let lib = library.iter().find(|(_, e)| e == exe).map(|(id, _)| id.clone());
        let sig = Signals {
            user_mark: marks.get(exe).copied(),
            library: lib.is_some(),
            category: otx_monitor::policy::lookup(exe).map(|k| k.category.clone()),
            ..Default::default()
        };
        (lib, sig)
    };
    let id_for = |exe: &str, lib: Option<String>, sig: &Signals| {
        lib.unwrap_or_else(|| match (sig.user_mark, sig.category.as_deref()) {
            (Some(true), _) => format!("user:{exe}"),
            (_, Some("game")) => format!("known:{exe}"),
            _ => format!("auto:{exe}"),
        })
    };
    for p in procs.iter() {
        let exe = p.name.to_ascii_lowercase();
        let (lib, sig) = signals(&exe);
        if let Verdict::Game(why) = decide(&exe, &sig) {
            return Some(Running {
                game_id: id_for(&exe, lib, &sig),
                exe: p.name.clone(),
                process: r(p),
                reason: why.into(),
            });
        }
    }
    // Nothing named: is the foreground app a fullscreen game we don't know?
    let (pid, fullscreen) = crate::foreground::foreground()?;
    if !fullscreen || pid == std::process::id() {
        return None;
    }
    let p = procs.iter().find(|p| p.pid == pid)?;
    let exe = p.name.to_ascii_lowercase();
    let (lib, mut sig) = signals(&exe);
    sig.foreground_fullscreen = true;
    if decide(&exe, &sig) == Verdict::Probe {
        let key = (p.pid, p.create_time);
        let cached = probed.lock().unwrap_or_else(|e| e.into_inner()).get(&key).copied();
        sig.present_fps = match cached {
            Some(v) => v,
            None => {
                let v = probe(r(p));
                probed.lock().unwrap_or_else(|e| e.into_inner()).insert(key, v);
                v
            }
        };
    }
    match decide(&exe, &sig) {
        Verdict::Game(why) => Some(Running {
            game_id: id_for(&exe, lib, &sig),
            exe: p.name.clone(),
            process: r(p),
            reason: why.into(),
        }),
        _ => None,
    }
}

/// Present rate of `target` over `PROBE_SECONDS`, through the Core's DXGI capture.
fn probe_fps(st: &AppState, target: ProcessRef) -> Option<f32> {
    use otx_sessions::detect::PROBE_SECONDS;
    if st.recorder.is_recording() || st.bench.busy() {
        return None; // the capture belongs to the running session or a Benchmark Lab run
    }
    tauri::async_runtime::block_on(st.core.call(Request::StartCapture { target })).ok()?;
    std::thread::sleep(Duration::from_secs(PROBE_SECONDS));
    match tauri::async_runtime::block_on(st.core.call(Request::StopCapture)) {
        Ok(Response::Capture(ft)) => Some(ft.len() as f32 / PROBE_SECONDS as f32),
        _ => None,
    }
}

/// Display name: the library's, the knowledge file's, or the exe without ".exe".
fn display_name(st: &AppState, g: &Running) -> String {
    let lib = st.library.games.lock().unwrap_or_else(|p| p.into_inner());
    lib.iter()
        .find(|x| x.id == g.game_id)
        .map(|x| x.name.clone())
        .or_else(|| otx_monitor::policy::lookup(&g.exe.to_ascii_lowercase()).map(|k| k.name.clone()))
        .unwrap_or_else(|| g.exe.trim_end_matches(".exe").trim_end_matches(".EXE").to_string())
}

pub(crate) fn default_profile() -> SessionProfile {
    SessionProfile {
        game_priority: PriorityLevel::High,
        background: vec![],
        clean_memory: true,
        clean_memory_always: false,
        allow: vec![],
        high_performance_power: true,
        power_on_battery: false,
        pause_services: vec![],
        keep: vec![],
        wifi_game_mode: false,
        pause_network: vec![],
    }
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        otx_monitor::sampling::below_normal_priority();
        // First library scan so library games are recognised even if the UI never opens.
        if let Some(st) = app.try_state::<AppState>() {
            let games = crate::games::scan_all();
            *st.library.games.lock().unwrap_or_else(|p| p.into_inner()) = games;
        }
        loop {
            let delay = app
                .try_state::<AppState>()
                .map(|st| {
                    let visible = st.ui_visible.load(std::sync::atomic::Ordering::Relaxed);
                    let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).is_some();
                    otx_monitor::sampling::rates(otx_monitor::sampling::load(visible, game)).detect
                })
                .unwrap_or(Duration::from_secs(5));
            std::thread::sleep(delay);
            let Some(st) = app.try_state::<AppState>() else { continue };
            let library: Vec<(String, String)> = st
                .library
                .games
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .filter_map(|g| g.exe.clone().map(|e| (g.id.clone(), e.to_ascii_lowercase())))
                .collect();
            let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner()).clone();
            let prev = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
            crate::tray::check_boost_game(&app);
            let now = detect(&library, &cfg.user_marks, prev.as_ref(), &st.automation.probed, &|t| {
                probe_fps(&st, t)
            });
            if now == prev {
                continue;
            }
            *st.automation.current.lock().unwrap_or_else(|p| p.into_inner()) = now.clone();
            if let Some(old) = prev {
                crate::recorder::stop(&app);
                // The Core's own watchdog reverts the session; just tell the UI.
                crate::tray::game_closed(&app, old.process);
                let _ = app.emit("game-closed", old);
            }
            if let Some(g) = now {
                let _ = app.emit("game-started", g.clone());
                let extras = cfg.extras.get(&g.game_id).cloned().unwrap_or_default();
                if extras.record.unwrap_or(cfg.record_sessions) {
                    crate::recorder::start(&app, g.clone(), display_name(&st, &g));
                }
                if cfg.auto_game_mode && !extras.close.is_empty() {
                    let r = tauri::async_runtime::block_on(crate::background::close_list(
                        &st,
                        extras.close.clone(),
                        cfg.keep.clone(),
                        Some(g.exe.clone()),
                        cfg.dry_run,
                    ));
                    for c in r.unwrap_or_default() {
                        tracing::info!(?c, "profile: close during play");
                    }
                }
                if cfg.auto_game_mode {
                    let profile = cfg
                        .profiles
                        .get(&g.game_id)
                        .or_else(|| cfg.profiles.get("default"))
                        .cloned()
                        .unwrap_or_else(default_profile);
                    let r = tauri::async_runtime::block_on(st.core.call(Request::StartSession {
                        game: Some(g.process),
                        profile,
                        dry_run: cfg.dry_run,
                    }));
                    match r {
                        Ok(Response::Session(report)) => {
                            let done = report.steps.iter().filter(|s| {
                                s.status == otx_protocol::StepStatus::Done && s.id != "snapshot" && s.id != "summary" && s.id != "watchdog"
                            });
                            for s in done {
                                st.recorder.note_change(format!(
                                    "Game Mode: {}{}",
                                    s.label,
                                    s.detail.as_deref().map(|d| format!(" ({d})")).unwrap_or_default()
                                ));
                            }
                            let active = report.active;
                            let _ = app.emit("game-mode-started", (g.exe.clone(), report));
                            crate::tray::set_boost(&app, active, Some(g.process));
                        }
                        Ok(_) => {}
                        Err(e) => {
                            // Critical: whatever it changed was put back. Quietly, never taking focus.
                            crate::etiquette::critical(&app, "Game Mode didn't start (changes were put back)", &e.message);
                            let _ = app.emit("game-mode-failed", (g.exe.clone(), e.message));
                        }
                    }
                }
            }
        }
    });
}
