//! Tray icon and menu (Step 14): Boost / End boost, Mini HUD, Revert everything, Open, Quit.
//! Boost, the Mini HUD and Revert everything work from the tray without opening the window; Quit
//! asks to end an active boost first. Clicking the tray is the user asking, so the window may come
//! to the front.

use crate::{AppState, BRAND_LINE};
use otx_protocol::{ProcessRef, Request, Response};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

/// Menu items whose text or check mark follows the state. Cheap handles (cloned out of the lock
/// before use, so the lock is never held across a call that waits for the main thread).
#[derive(Clone)]
pub struct Items {
    boost: MenuItem<Wry>,
    hud: CheckMenuItem<Wry>,
}

/// What the app knows about the Core's Boost session.
#[derive(Default)]
pub struct Boost {
    /// The Core reported an active (not dry-run) session.
    pub active: AtomicBool,
    /// The game that session watches; None for a boost without a game (owned by this app).
    pub game: Mutex<Option<ProcessRef>>,
    /// A start or end is in flight (tray clicks are ignored meanwhile).
    busy: AtomicBool,
    /// The Quit dialog is open.
    quitting: AtomicBool,
}

/// The Boost item's text.
pub fn boost_label(active: bool, busy: bool) -> &'static str {
    match (busy, active) {
        (true, _) => "Working…",
        (false, true) => "End boost",
        (false, false) => "Boost now",
    }
}

/// The tooltip fits Windows' 128-character limit: the brand line, then as much of `text` as fits.
pub fn tooltip(text: Option<&str>) -> String {
    match text {
        None => BRAND_LINE.to_string(),
        Some(t) => {
            let room = 127usize.saturating_sub(BRAND_LINE.chars().count() + 1);
            let mut s: String = t.chars().take(room).collect();
            if t.chars().count() > room {
                s.pop();
                s.push('…');
            }
            format!("{BRAND_LINE}\n{s}")
        }
    }
}

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let open = item("open", "Open OTX.GNG")?;
    let boost = item("boost", boost_label(false, false))?;
    let hud = CheckMenuItem::with_id(app, "hud", "Mini HUD", false, false, None::<&str>)?;
    let revert = item("revertAll", "Revert everything")?;
    let quit_item = item("quit", "Quit")?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&boost, &hud, &revert, &sep1, &open, &sep2, &quit_item])?;
    *app.state::<AppState>().tray.lock().unwrap_or_else(|p| p.into_inner()) = Some(Items { boost, hud });

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip(BRAND_LINE)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => crate::show_main(app, true),
            "boost" => toggle_boost(app.clone()),
            "hud" => crate::hud::toggle(app), // refreshes the check mark
            "revertAll" => revert_all(app.clone()),
            "quit" => quit(app.clone()),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                set_attention(tray.app_handle(), None);
                crate::show_main(tray.app_handle(), true);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Brings the menu in line with the boost and Mini HUD state. Safe from any thread: the items are
/// cloned out of the lock first (their setters wait for the main thread).
pub fn refresh(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let label = boost_label(st.boost.active.load(Ordering::Acquire), st.boost.busy.load(Ordering::Acquire));
    let (allowed, shown) = crate::hud::tray_state(app);
    let items = st.tray.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if let Some(items) = items {
        let _ = items.boost.set_text(label);
        let _ = items.hud.set_enabled(allowed);
        let _ = items.hud.set_checked(allowed && shown);
    }
}

/// The Core answered a session start (`active`: not a dry run) or an end.
pub fn set_boost(app: &AppHandle, active: bool, game: Option<ProcessRef>) {
    if let Some(st) = app.try_state::<AppState>() {
        *st.boost.game.lock().unwrap_or_else(|p| p.into_inner()) = if active { game } else { None };
        st.boost.active.store(active, Ordering::Release);
    }
    refresh(app);
}

/// A detected game closed: its session (if the boost was for it) was ended by the Core's watchdog.
/// A boost for another game, or without a game, stays.
pub fn game_closed(app: &AppHandle, game: ProcessRef) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let mine = *st.boost.game.lock().unwrap_or_else(|p| p.into_inner()) == Some(game);
    if mine {
        set_boost(app, false, None);
    }
}

/// The boosted process exited without being detected as a game (a Home boost for any process):
/// the Core's watchdog ends that session, so stop showing it as active. Process list only.
pub fn check_boost_game(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let Some(g) = *st.boost.game.lock().unwrap_or_else(|p| p.into_inner()) else {
        return;
    };
    let alive = otx_monitor::nt::snapshot(otx_monitor::nt::SHARED_MAX_AGE)
        .map(|ps| ps.iter().any(|p| p.pid == g.pid && p.create_time == g.create_time))
        .unwrap_or(true);
    if !alive {
        set_boost(app, false, None);
        let _ = app.emit("boost-ended", Vec::<String>::new());
    }
}

/// A critical message waiting in the tooltip until the user clicks the tray icon.
pub fn set_attention(app: &AppHandle, text: Option<String>) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(tooltip(text.as_deref())));
    }
}

/// Runs `f` on its own thread unless a start or end is already in flight.
fn exclusive(app: AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let Some(st) = app.try_state::<AppState>() else { return };
    if st
        .boost
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    std::thread::spawn(move || {
        refresh(&app);
        f(&app);
        if let Some(st) = app.try_state::<AppState>() {
            st.boost.busy.store(false, Ordering::Release);
        }
        refresh(&app);
    });
}

/// Boost now / End boost, from the tray. Like automatic Game Mode: the running game's profile (or
/// the default one), its "close during play" apps, the keep-untouched list and the Dry run switch.
fn toggle_boost(app: AppHandle) {
    exclusive(app, |app| {
        let Some(st) = app.try_state::<AppState>() else { return };
        if st.boost.active.load(Ordering::Acquire) {
            end_boost(app);
            return;
        }
        let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let id = game.as_ref().map(|g| g.game_id.as_str()).unwrap_or("default");
        let profile = cfg
            .profiles
            .get(id)
            .or_else(|| cfg.profiles.get("default"))
            .cloned()
            .unwrap_or_else(crate::automation::default_profile);
        let close = cfg
            .extras
            .get(id)
            .or_else(|| cfg.extras.get("default"))
            .map(|e| e.close.clone())
            .unwrap_or_default();
        if !close.is_empty() {
            let exe = game.as_ref().map(|g| g.exe.clone());
            let r = tauri::async_runtime::block_on(crate::background::close_list(&st, close, cfg.keep.clone(), exe, cfg.dry_run));
            for c in r.unwrap_or_default() {
                tracing::info!(?c, "tray boost: closed");
            }
        }
        let process = game.as_ref().map(|g| g.process);
        let r = tauri::async_runtime::block_on(st.core.call(Request::StartSession {
            game: process,
            profile,
            dry_run: cfg.dry_run,
        }));
        match r {
            Ok(Response::Session(report)) => {
                set_boost(app, report.active, process);
                let exe = game.map(|g| g.exe).unwrap_or_default();
                let _ = app.emit("game-mode-started", (exe, report));
            }
            Ok(_) => {}
            Err(e) => crate::etiquette::critical(app, "Boost didn't start", &e.message),
        }
    });
}

/// Ends the boost and reopens apps it closed; false if the Core couldn't (the user is told quietly).
fn end_boost(app: &AppHandle) -> bool {
    let Some(st) = app.try_state::<AppState>() else { return false };
    match tauri::async_runtime::block_on(st.core.call(Request::EndSession)) {
        Ok(_) => {
            set_boost(app, false, None);
            let reopened = crate::background::relaunch_closed();
            let _ = app.emit("boost-ended", reopened);
            true
        }
        Err(e) => {
            crate::etiquette::critical(app, "Boost couldn't be ended", &e.message);
            false
        }
    }
}

/// Revert everything, done here so it works with the window closed (no web view to ask).
fn revert_all(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(st) = app.try_state::<AppState>() else { return };
        let mut errors = Vec::new();
        if let Err(e) = tauri::async_runtime::block_on(st.core.call(Request::RevertAll)) {
            errors.push(e.message);
        }
        if let Err(e) = tauri::async_runtime::block_on(crate::boost::user_revert(None)) {
            errors.push(e);
        }
        set_boost(&app, false, None);
        if errors.is_empty() {
            let _ = app.emit("reverted-all", ());
        } else {
            let all = errors.join("; ");
            crate::etiquette::critical(&app, "Revert everything didn't finish", &all);
            let _ = app.emit("reverted-all-failed", all);
        }
    });
}

fn ask(text: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONQUESTION, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST};
    // SAFETY: a plain message box; the user clicked Quit in the tray, so it may come to the front.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from("OTX.GNG"),
            MB_OKCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST,
        ) == IDOK
    }
}

/// Quit: with a boost active, ask first. If the Core can't end it, offer to quit anyway (the Core
/// reverts a session by itself when its owner app is gone or the service stops).
fn quit(app: AppHandle) {
    let Some(st) = app.try_state::<AppState>() else {
        return app.exit(0);
    };
    if !st.boost.active.load(Ordering::Acquire) && !st.boost.busy.load(Ordering::Acquire) {
        app.exit(0);
        return;
    }
    if st.boost.quitting.swap(true, Ordering::AcqRel) {
        return; // the dialog is already open
    }
    std::thread::spawn(move || {
        let ended = ask("A boost is active. End it and quit OTX.GNG?\n\nOK ends the boost (everything it changed is put back) and quits. Cancel keeps OTX.GNG running.")
            .then(|| {
                end_boost(&app)
                    || ask("OTX.GNG couldn't reach its Core service to end the boost.\n\nQuit anyway? The Core still puts the changes back by itself when the boosted game closes (or OTX.GNG, for a boost without a game) or the service stops.")
            });
        if let Some(st) = app.try_state::<AppState>() {
            st.boost.quitting.store(false, Ordering::Release);
        }
        if ended == Some(true) {
            app.exit(0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boost_item_text() {
        assert_eq!(boost_label(false, false), "Boost now");
        assert_eq!(boost_label(true, false), "End boost");
        assert_eq!(boost_label(true, true), "Working…");
    }

    #[test]
    fn tooltip_fits_windows_limit() {
        let long = "x".repeat(300);
        let t = tooltip(Some(&long));
        assert!(t.chars().count() <= 127, "{}", t.chars().count());
        assert!(t.ends_with('…'));
        assert_eq!(tooltip(Some("short")), format!("{BRAND_LINE}\nshort"));
        assert_eq!(tooltip(None), BRAND_LINE);
    }
}
