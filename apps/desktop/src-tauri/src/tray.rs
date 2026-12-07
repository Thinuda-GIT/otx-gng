//! Tray icon and menu (Step 14): Boost / End boost, Mini HUD, Revert everything, Open, Quit.
//! Boost and the Mini HUD work from the tray without opening the window; Quit asks to end an
//! active boost first. Clicking the tray is the user asking, so the window may come to the front.

use crate::{AppState, BRAND_LINE};
use otx_protocol::{Request, Response};
use std::sync::atomic::Ordering;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub struct Items {
    boost: MenuItem<Wry>,
    hud: CheckMenuItem<Wry>,
}

/// The Boost item's text.
pub fn boost_label(active: bool) -> &'static str {
    if active {
        "End boost"
    } else {
        "Boost now"
    }
}

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let open = item("open", "Open OTX.GNG")?;
    let boost = item("boost", boost_label(false))?;
    let hud = CheckMenuItem::with_id(app, "hud", "Mini HUD", true, true, None::<&str>)?;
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
            "quit" => quit(app.clone()),
            other => {
                // Revert everything: the UI owns it (and shows what was reverted).
                crate::show_main(app, true);
                let _ = app.emit("tray-action", other.to_string());
            }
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

/// Brings the menu in line with the boost and Mini HUD state.
pub fn refresh(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let active = st.boost_active.load(Ordering::Acquire);
    let shown = crate::hud::shown(app);
    let guard = st.tray.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(items) = guard.as_ref() {
        let _ = items.boost.set_text(boost_label(active));
        let _ = items.hud.set_checked(shown);
    }
}

/// The boost state changed (UI, automatic Game Mode, tray, or the game closed).
pub fn set_boost(app: &AppHandle, active: bool) {
    if let Some(st) = app.try_state::<AppState>() {
        st.boost_active.store(active, Ordering::Release);
    }
    refresh(app);
}

/// A critical message waiting in the tooltip until the user clicks the tray icon.
pub fn set_attention(app: &AppHandle, text: Option<String>) {
    if let Some(tray) = app.tray_by_id("main") {
        let tip = match text {
            Some(t) => format!("{BRAND_LINE}\n{}", t.chars().take(100).collect::<String>()),
            None => BRAND_LINE.to_string(),
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn toggle_boost(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(st) = app.try_state::<AppState>() else { return };
        if st.boost_active.load(Ordering::Acquire) {
            end_boost(&app);
            return;
        }
        let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let profile = {
            let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner());
            game.as_ref()
                .and_then(|g| cfg.profiles.get(&g.game_id))
                .or_else(|| cfg.profiles.get("default"))
                .cloned()
                .unwrap_or_else(crate::automation::default_profile)
        };
        let r = tauri::async_runtime::block_on(st.core.call(Request::StartSession {
            game: game.as_ref().map(|g| g.process),
            profile,
            dry_run: false,
        }));
        match r {
            Ok(Response::Session(report)) => {
                set_boost(&app, true);
                let exe = game.map(|g| g.exe).unwrap_or_default();
                let _ = app.emit("game-mode-started", (exe, report));
            }
            Ok(_) => {}
            Err(e) => crate::etiquette::critical(&app, "Boost didn't start", &e.message),
        }
    });
}

/// Ends the boost; false if the Core couldn't (the user is told quietly).
fn end_boost(app: &AppHandle) -> bool {
    let Some(st) = app.try_state::<AppState>() else { return false };
    match tauri::async_runtime::block_on(st.core.call(Request::EndSession)) {
        Ok(_) => {
            set_boost(app, false);
            let _ = app.emit("boost-ended", ());
            true
        }
        Err(e) => {
            crate::etiquette::critical(app, "Boost couldn't be ended", &e.message);
            false
        }
    }
}

/// Quit: with a boost active, ask first (the user clicked the tray, so a dialog is fine).
fn quit(app: AppHandle) {
    let active = app
        .try_state::<AppState>()
        .is_some_and(|st| st.boost_active.load(Ordering::Acquire));
    if !active {
        app.exit(0);
        return;
    }
    std::thread::spawn(move || {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONQUESTION, MB_OKCANCEL};
        // SAFETY: a plain message box with static strings.
        let answer = unsafe {
            MessageBoxW(
                None,
                w!("A boost is active. End it and quit OTX.GNG?\n\nOK ends the boost (everything it changed is put back) and quits. Cancel keeps OTX.GNG running."),
                w!("OTX.GNG"),
                MB_OKCANCEL | MB_ICONQUESTION,
            )
        };
        if answer == IDOK && end_boost(&app) {
            app.exit(0);
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn boost_item_text() {
        assert_eq!(super::boost_label(false), "Boost now");
        assert_eq!(super::boost_label(true), "End boost");
    }
}
