//! OTX.GNG desktop shell.
//!
//! Runs as the normal user (never elevated). Privileged work goes to the Core service over the
//! named pipe (`core_client`). This process also hosts the tray, global hotkeys, autostart and
//! "close to tray", and collects system facts itself when the Core is not running.

mod automation;
mod background;
mod bench;
mod boost;
mod checkup;
mod community;
mod core_client;
mod diagnostics;
mod etiquette;
mod foreground;
mod games;
mod geo;
mod hud;
mod net;
mod quality;
mod recorder;
mod startup;
mod tray;
mod updater;
mod webview_memory;

use core_client::CoreClient;
use otx_protocol::{
    ActionResult, ChangeEntry, CoreConnection, InfoSource, PriorityLevel, ProcessDetails, ProcessGroup, ProcessRef, Request, Response,
    SignatureState, SystemMetrics, SystemSnapshot,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub const BRAND_LINE: &str = "OTX.GNG — Built and performed by Thinuda";

#[derive(Default)]
pub struct AppState {
    pub core: CoreClient,
    pub library: games::Library,
    pub traffic: net::TrafficState,
    pub automation: automation::Automation,
    pub recorder: recorder::Recorder,
    pub bench: bench::Bench,
    pub hud: hud::HudState,
    /// The Boost session as the Core last reported it (started from the UI, the tray or
    /// automatic Game Mode).
    pub boost: tray::Boost,
    tray: Mutex<Option<tray::Items>>,
    /// Unprivileged live monitor (no handles to other processes are opened).
    monitor: std::sync::Arc<Mutex<Option<otx_monitor::Monitor>>>,
    close_to_tray: AtomicBool,
    /// Set when the window closes to the tray, so the app does not exit with it.
    keep_running: AtomicBool,
    /// Shortcut string → action id, so the global handler knows what was pressed.
    shortcuts: Mutex<Vec<(Shortcut, String)>>,
    /// The window is open and not minimized (sent by the UI); drives the sampling rates.
    pub ui_visible: AtomicBool,
}

/// The UI reports when it becomes hidden or visible: sampling slows down and WebView2 is asked to
/// keep its memory low while hidden.
#[tauri::command]
fn ui_visibility(app: AppHandle, state: tauri::State<'_, AppState>, visible: bool) {
    state.ui_visible.store(visible, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("main") {
        webview_memory::set_low(&w, !visible);
    }
}

/// Shows the main window, recreating it (and its web view) if it was closed to the tray.
/// `user_asked`: the tray icon or menu. Anything else never brings the window to the front while
/// a game or a full-screen app is in front (Step 14).
fn show_main(app: &AppHandle, user_asked: bool) {
    if !etiquette::may_activate(user_asked, etiquette::user_state(), etiquette::game_in_front(app)) {
        tracing::info!("not showing the window: a game or full-screen app is in front");
        return;
    }
    if app.get_webview_window("main").is_none() {
        if let Some(cfg) = app.config().app.windows.first().cloned() {
            if let Ok(w) = tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
                attach_close_handler(app, &w);
            }
        }
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        app.state::<AppState>().ui_visible.store(true, Ordering::Relaxed);
    }
}

/// Closing the window with "minimize to tray" on destroys the window and its web view (freeing
/// its memory); the app keeps running in the tray and the Rust-side automation keeps working.
fn attach_close_handler(app: &AppHandle, w: &tauri::WebviewWindow) {
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Destroyed = e {
            handle.state::<AppState>().ui_visible.store(false, Ordering::Relaxed);
        }
        if let WindowEvent::CloseRequested { .. } = e {
            if handle.state::<AppState>().close_to_tray.load(Ordering::Relaxed) {
                handle.state::<AppState>().keep_running.store(true, Ordering::Relaxed);
            }
        }
    });
}

/// System facts: from the Core when it is reachable, otherwise collected locally (read-only,
/// no elevation needed). HKCU startup entries are always counted here, in the user's process.
#[tauri::command]
async fn get_system_info(state: tauri::State<'_, AppState>) -> Result<SystemSnapshot, String> {
    let (source, info) = match state.core.call(Request::GetSystemInfo).await {
        Ok(Response::SystemInfo(i)) => (InfoSource::Core, *i),
        _ => {
            let i = tokio::task::spawn_blocking(otx_sysinfo::collect).await.map_err(|e| e.to_string())?;
            (InfoSource::Local, i)
        }
    };
    let user_startup = tokio::task::spawn_blocking(otx_sysinfo::startup_apps_current_user)
        .await
        .unwrap_or(0);
    Ok(SystemSnapshot {
        source,
        startup_apps: info.startup_apps_machine + user_startup,
        info,
    })
}

/// "Restart OTX.GNG" from the repair notice (protocol mismatch after a partial update).
#[tauri::command]
fn app_restart(app: tauri::AppHandle) {
    app.restart();
}

#[tauri::command]
async fn core_connection(state: tauri::State<'_, AppState>) -> Result<CoreConnection, String> {
    Ok(state.core.connection().await)
}

/// Runs a closure on the shared monitor off the async runtime (Win32 calls block).
async fn with_monitor<T: Send + 'static>(
    state: &AppState,
    f: impl FnOnce(&mut otx_monitor::Monitor) -> T + Send + 'static,
) -> Result<T, String> {
    let m = state.monitor.clone();
    tokio::task::spawn_blocking(move || {
        let mut g = m.lock().unwrap_or_else(|p| p.into_inner());
        let mon = g.get_or_insert_with(otx_monitor::Monitor::new);
        f(mon)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn monitor_system(state: tauri::State<'_, AppState>) -> Result<SystemMetrics, String> {
    with_monitor(&state, |m| m.system()).await
}

/// GPU and CPU sensors without drivers (Step 9). Read-only.
#[tauri::command]
async fn monitor_sensors(state: tauri::State<'_, AppState>, bridge_port: Option<u16>) -> Result<otx_protocol::Sensors, String> {
    // The bridge only ever talks to 127.0.0.1 on a user-chosen port above 1023.
    let port = bridge_port.filter(|p| *p > 1023);
    with_monitor(&state, move |m| m.sensors(port)).await
}

#[tauri::command]
async fn monitor_processes(state: tauri::State<'_, AppState>) -> Result<Vec<ProcessGroup>, String> {
    with_monitor(&state, |m| m.processes()).await
}

/// File facts for the "What is this process?" panel. Reads the exe file only.
#[tauri::command]
async fn process_details(path: Option<String>) -> Result<ProcessDetails, String> {
    let Some(path) = path.filter(|p| p.len() < 1024 && p.to_ascii_lowercase().ends_with(".exe") && std::path::Path::new(p).is_file())
    else {
        return Ok(ProcessDetails {
            path: None,
            signer: None,
            signature: SignatureState::Unknown,
            startup: false,
            efficiency_mode: None,
        });
    };
    tokio::task::spawn_blocking(move || {
        let (signature, signer) = otx_monitor::details::signature(&path);
        let startup = otx_monitor::details::registered_at_startup(&path);
        ProcessDetails {
            path: Some(path),
            signer,
            signature,
            startup,
            efficiency_mode: None,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

fn action(r: Result<Response, core_client::ClientError>) -> Result<ActionResult, String> {
    match r {
        Ok(Response::Action(a)) => Ok(a),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) => Err(e.message),
    }
}

#[tauri::command]
async fn core_set_priority(
    state: tauri::State<'_, AppState>,
    target: ProcessRef,
    level: PriorityLevel,
    dry_run: bool,
) -> Result<ActionResult, String> {
    action(state.core.call(Request::SetProcessPriority { target, level, dry_run }).await)
}

#[tauri::command]
async fn core_set_efficiency(
    state: tauri::State<'_, AppState>,
    target: ProcessRef,
    on: bool,
    dry_run: bool,
) -> Result<ActionResult, String> {
    action(state.core.call(Request::SetEfficiencyMode { target, on, dry_run }).await)
}

#[tauri::command]
async fn core_end_process(state: tauri::State<'_, AppState>, target: ProcessRef, dry_run: bool) -> Result<ActionResult, String> {
    action(state.core.call(Request::EndProcess { target, dry_run }).await)
}

#[tauri::command]
async fn core_list_changes(state: tauri::State<'_, AppState>) -> Result<Vec<ChangeEntry>, String> {
    match state.core.call(Request::ListChanges).await {
        Ok(Response::Changes(c)) => Ok(c),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) => Err(e.message),
    }
}

/// The Core's own CPU, memory and ETW sessions (Settings → Core service).
#[tauri::command]
async fn core_metrics(state: tauri::State<'_, AppState>) -> Result<otx_protocol::CoreMetrics, String> {
    match state.core.call(Request::GetCoreMetrics).await {
        Ok(Response::CoreMetrics(m)) => Ok(m),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) => Err(e.message),
    }
}

#[tauri::command]
async fn core_revert(state: tauri::State<'_, AppState>, id: Option<String>) -> Result<ActionResult, String> {
    let req = match id {
        Some(id) => Request::RevertChange { id },
        None => Request::RevertAll,
    };
    action(state.core.call(req).await)
}

#[tauri::command]
fn set_close_to_tray(state: tauri::State<'_, AppState>, enabled: bool) {
    state.close_to_tray.store(enabled, Ordering::Relaxed);
}

fn hotkeys_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("OTX.GNG");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("hotkeys.json"))
}

/// Registers the global hotkeys the user turned on (Step 14; `RegisterHotKey` through the
/// global-shortcut plugin). `bindings` maps an action id to an accelerator such as
/// "Shift+Ctrl+Alt+Q". Returns the accelerators Windows refused (in use by another app, or not a
/// valid combination). Kept on disk, so they work after an autostart into the tray.
#[tauri::command]
fn set_shortcuts(app: AppHandle, bindings: Vec<(String, String)>) -> Vec<String> {
    if let Some(p) = hotkeys_path() {
        let _ = std::fs::write(p, serde_json::to_vec(&bindings).unwrap_or_default());
    }
    register_shortcuts(&app, bindings)
}

fn register_shortcuts(app: &AppHandle, bindings: Vec<(String, String)>) -> Vec<String> {
    let state = app.state::<AppState>();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut registered = Vec::new();
    let mut failed = Vec::new();
    for (action, accel) in bindings {
        match accel.parse::<Shortcut>() {
            Ok(sc) if gs.register(sc).is_ok() => registered.push((sc, action)),
            _ => failed.push(accel),
        }
    }
    *state.shortcuts.lock().unwrap_or_else(|p| p.into_inner()) = registered;
    failed
}

/// The restore hotkey, handled here so it works with the window closed.
fn restore_internet(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(st) = app.try_state::<AppState>() else { return };
        match tauri::async_runtime::block_on(st.core.call(Request::RestoreInternet)) {
            Ok(_) => {
                let _ = app.emit("internet-restored", ());
            }
            Err(e) => etiquette::critical(&app, "Normal internet couldn't be restored", &e.message),
        }
    });
}

pub fn run() {
    // Before any window exists: toasts are attributed by this id (Step 14).
    etiquette::set_app_id();
    diagnostics::install_crash_hook();
    tauri::Builder::default()
        // Must be first: a second launch focuses the running window instead of starting again.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app, false)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let st = app.state::<AppState>();
                    let action = st
                        .shortcuts
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .iter()
                        .find(|(s, _)| s == shortcut)
                        .map(|(_, a)| a.clone());
                    if let Some(a) = action {
                        // Handled here, so it works while the window is closed to the tray.
                        match a.as_str() {
                            "hudToggle" => hud::toggle(app),
                            "restoreInternet" => restore_internet(app.clone()),
                            _ => {}
                        }
                        let _ = app.emit("shortcut", a);
                    }
                })
                .build(),
        )
        // Used only by the app's own update commands (updater.rs); the webview has no updater permission.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Pending::default())
        .manage(AppState {
            close_to_tray: AtomicBool::new(true),
            ..Default::default()
        })
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            core_connection,
            app_restart,
            set_close_to_tray,
            set_shortcuts,
            etiquette::notify_gate,
            updater::update_status,
            updater::update_check,
            updater::update_install,
            bench::bench_run_start,
            bench::bench_run_stop,
            bench::bench_run_cancel,
            monitor_system,
            monitor_processes,
            process_details,
            core_set_priority,
            core_set_efficiency,
            core_end_process,
            core_list_changes,
            core_metrics,
            core_revert,
            boost::tweaks_status,
            boost::tweak_set,
            checkup::checkup_run,
            monitor_sensors,
            startup::startup_list,
            background::close_apps,
            background::relaunch_closed,
            background::keep_set,
            startup::startup_set,
            startup::startup_delay,
            checkup::checkup_repair,
            checkup::display_refresh_set,
            boost::user_changes,
            boost::user_revert,
            boost::ram_clean,
            boost::dns_benchmark,
            boost::dns_current,
            boost::dns_set,
            games::games_scan,
            games::game_launch,
            games::games_add_manual,
            games::games_remove_manual,
            games::game_art,
            games::profile_vet,
            games::shape_vet,
            games::games_running,
            games::game_settings,
            games::session_start,
            games::session_end,
            games::capture_start,
            games::capture_stop,
            net::net_traffic,
            net::net_connections,
            net::shaper_apply,
            net::net_restore,
            quality::net_probe,
            quality::net_traceroute,
            quality::net_mtu,
            quality::net_adapters,
            quality::net_vpn,
            quality::net_wifi,
            geo::geo_status,
            geo::geo_download,
            geo::geo_remove,
            geo::geo_lookup,
            quality::net_prefer,
            quality::relay_ping,
            quality::relay_probe,
            community::community_list,
            diagnostics::diagnostics_context,
            diagnostics::diagnostics_save,
            diagnostics::set_crash_reports,
            community::community_update,
            ui_visibility,
            automation::set_automation,
            automation::running_game,
            recorder::sessions_list,
            recorder::session_get,
            recorder::session_delete,
            recorder::session_export
        ])
        .setup(|app| {
            automation::load_saved(&app.state::<AppState>());
            tray::build(app)?;
            let saved: Vec<(String, String)> = hotkeys_path()
                .and_then(|p| std::fs::read(p).ok())
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            let refused = register_shortcuts(app.handle(), saved);
            if !refused.is_empty() {
                tracing::warn!(?refused, "hotkeys refused at start");
            }
            // Started by autostart with --minimized: stay in the tray.
            let minimized = std::env::args().any(|a| a == "--minimized");
            if let Some(w) = app.get_webview_window("main") {
                if minimized {
                    // Autostart: start in the tray without a web view at all.
                    app.state::<AppState>().keep_running.store(true, Ordering::Relaxed);
                    let _ = w.destroy();
                } else {
                    let _ = w.show();
                    attach_close_handler(app.handle(), &w);
                    app.state::<AppState>().ui_visible.store(true, Ordering::Relaxed);
                }
            }
            automation::spawn(app.handle().clone());
            hud::spawn(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("OTX.GNG failed to start the Tauri runtime")
        .run(|app, event| {
            // Keep running in the tray when the last window closes (unless Quit was chosen).
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                if app.state::<AppState>().keep_running.swap(false, Ordering::Relaxed) {
                    api.prevent_exit();
                }
            }
        });
}
