//! Game-time etiquette (Step 14): OTX.GNG never interrupts a game.
//!
//! * Before showing anything, ask Windows whether the user can be interrupted
//!   (`SHQueryUserNotificationState`), whether a game is in front and whether a game session runs.
//!   Non-critical messages wait (the UI queues them) until the session ends and nothing
//!   full-screen is in front. The UI shows its own messages anyway while the user is looking at
//!   OTX.GNG's window (feedback for what they just clicked).
//! * Critical messages (for example "Boost was reverted after an error") become a quiet Windows
//!   notification: a toast that never takes focus, sent straight to the notification centre
//!   (`SuppressPopup`) while the user is busy, plus the tray tooltip.
//! * The main window is only brought to the front when the user asked for it (tray icon or tray
//!   menu); a second launch or anything automatic never activates it while a game is in front.

use crate::AppState;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT,
    QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
};

/// The app's AppUserModelID (the bundle identifier). Windows shows a desktop app's toast only when
/// a Start menu shortcut carries the same id; that the installer's shortcut does is checked by
/// manual check E3 (D-v3-24). Without it Windows usually accepts the toast without an error but
/// shows nothing, so the tray tooltip always carries the message too.
pub const AUMID: &str = "io.github.otxgng.app";

/// Windows' answer to "may I interrupt the user?" (SHQueryUserNotificationState).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UserState {
    /// Screen saver running, the PC locked, or fast user switching.
    NotPresent,
    /// A full-screen application is running (by Windows' own heuristics).
    Busy,
    /// A Direct3D game in exclusive full screen.
    D3dFullScreen,
    /// Presentation mode is on.
    Presentation,
    AcceptsNotifications,
    /// The first hour after a new user signs in for the first time.
    QuietTime,
    /// A Windows Store app is running full screen.
    App,
    Unknown,
}

pub fn from_raw(s: QUERY_USER_NOTIFICATION_STATE) -> UserState {
    match s {
        QUNS_NOT_PRESENT => UserState::NotPresent,
        QUNS_BUSY => UserState::Busy,
        QUNS_RUNNING_D3D_FULL_SCREEN => UserState::D3dFullScreen,
        QUNS_PRESENTATION_MODE => UserState::Presentation,
        QUNS_ACCEPTS_NOTIFICATIONS => UserState::AcceptsNotifications,
        QUNS_QUIET_TIME => UserState::QuietTime,
        QUNS_APP => UserState::App,
        _ => UserState::Unknown,
    }
}

pub fn user_state() -> UserState {
    // SAFETY: a plain query.
    unsafe { SHQueryUserNotificationState() }
        .map(from_raw)
        .unwrap_or(UserState::Unknown)
}

/// Whether a message may be shown now, and why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gate {
    pub queue: bool,
    pub reason: Option<&'static str>,
    pub state: UserState,
}

/// Pure rule: show only when Windows accepts notifications (or can't say), no game is in front
/// and no game session runs.
pub fn gate(state: UserState, game_in_front: bool, in_session: bool) -> Gate {
    let reason = if game_in_front {
        Some("a game is in front")
    } else if in_session {
        Some("a game session is running")
    } else {
        match state {
            UserState::AcceptsNotifications | UserState::Unknown => None,
            UserState::NotPresent => Some("the PC is locked or the screen saver is on"),
            UserState::Busy | UserState::App => Some("a full-screen app is in front"),
            UserState::D3dFullScreen => Some("a full-screen game is running"),
            UserState::Presentation => Some("presentation mode is on"),
            UserState::QuietTime => Some("Windows' quiet time after first sign-in"),
        }
    };
    Gate {
        queue: reason.is_some(),
        reason,
        state,
    }
}

/// Pure rule: the main window may come to the front only when the user asked for it, or when
/// nothing full-screen and no game is in front.
pub fn may_activate(user_asked: bool, state: UserState, game_in_front: bool) -> bool {
    user_asked || (!game_in_front && matches!(state, UserState::AcceptsNotifications | UserState::Unknown | UserState::QuietTime))
}

/// The running game (as detected) owns the foreground window. Window-manager queries only.
pub fn game_in_front(app: &AppHandle) -> bool {
    let Some(st) = app.try_state::<AppState>() else { return false };
    let game = st
        .automation
        .current
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|g| g.process.pid);
    match (game, crate::foreground::foreground()) {
        (Some(pid), Some((fg, _))) => pid == fg,
        _ => false,
    }
}

/// A game runs (detected) or a boost is active.
pub fn in_session(app: &AppHandle) -> bool {
    app.try_state::<AppState>().is_some_and(|st| {
        st.boost.active.load(std::sync::atomic::Ordering::Acquire)
            || st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    })
}

#[tauri::command]
pub fn notify_gate(app: AppHandle) -> Gate {
    gate(user_state(), game_in_front(&app), in_session(&app))
}

/// A message that can't wait: a quiet toast (never takes focus; only the notification centre
/// while the user is busy) and the tray tooltip. The UI shows it too when its window is open.
pub fn critical(app: &AppHandle, title: &str, body: &str) {
    // A banner only when no game runs and nothing full-screen is in front (a game that just
    // started may not be in front yet); otherwise straight to the notification centre.
    let playing = app
        .try_state::<AppState>()
        .is_some_and(|st| st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).is_some());
    let g = gate(user_state(), game_in_front(app), playing);
    if let Err(e) = toast(title, body, g.queue) {
        tracing::info!("toast not shown ({e}); tray tooltip only");
    }
    crate::tray::set_attention(app, Some(format!("{title}: {body}")));
}

fn xml_escape(s: &str) -> String {
    // Characters XML 1.0 doesn't allow (control characters in an error text) would make the whole
    // toast fail to load.
    let s: String = s.chars().filter(|&c| matches!(c, '\t' | '\n' | '\r') || c >= ' ').collect();
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The toast XML: two text lines, silent.
pub fn toast_xml(title: &str, body: &str) -> String {
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><audio silent="true"/></toast>"#,
        xml_escape(title),
        xml_escape(body)
    )
}

fn toast(title: &str, body: &str, quiet: bool) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(toast_xml(title, body)))?;
    let t = ToastNotification::CreateToastNotification(&xml)?;
    // Straight to the notification centre, no banner, while the user is busy.
    t.SetSuppressPopup(quiet)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&t)
}

/// Toasts of a desktop app are attributed by its AppUserModelID; set it for this process.
pub fn set_app_id() {
    use windows::core::HSTRING;
    // SAFETY: sets this process's own id.
    let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(AUMID)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notification_state() {
        use UserState::*;
        let cases = [
            (QUNS_NOT_PRESENT, NotPresent, true),
            (QUNS_BUSY, Busy, true),
            (QUNS_RUNNING_D3D_FULL_SCREEN, D3dFullScreen, true),
            (QUNS_PRESENTATION_MODE, Presentation, true),
            (QUNS_ACCEPTS_NOTIFICATIONS, AcceptsNotifications, false),
            (QUNS_QUIET_TIME, QuietTime, true),
            (QUNS_APP, App, true),
            (QUERY_USER_NOTIFICATION_STATE(99), Unknown, false),
        ];
        for (raw, state, queued) in cases {
            assert_eq!(from_raw(raw), state);
            let g = gate(state, false, false);
            assert_eq!(g.queue, queued, "{state:?}");
            assert_eq!(g.reason.is_some(), queued);
            // A game in front, or a running session, always waits, whatever Windows says.
            assert_eq!(gate(state, true, false).reason, Some("a game is in front"));
            assert_eq!(gate(state, true, true).reason, Some("a game is in front"));
            assert_eq!(gate(state, false, true).reason, Some("a game session is running"));
            assert!(gate(state, false, true).queue);
        }
    }

    #[test]
    fn activation_only_when_asked_or_nothing_is_in_front() {
        use UserState::*;
        assert!(may_activate(true, D3dFullScreen, true), "the user clicked the tray");
        assert!(!may_activate(false, AcceptsNotifications, true));
        for s in [Busy, D3dFullScreen, App, Presentation, NotPresent] {
            assert!(!may_activate(false, s, false), "{s:?}");
        }
        assert!(may_activate(false, AcceptsNotifications, false));
        assert!(may_activate(false, QuietTime, false));
        assert!(may_activate(false, Unknown, false));
        assert!(!may_activate(false, QuietTime, true));
    }

    #[test]
    fn toast_text_is_escaped() {
        let x = toast_xml("Boost <ended>", "R&D \"lab\"");
        assert!(x.contains("Boost &lt;ended&gt;"));
        assert!(x.contains("R&amp;D &quot;lab&quot;"));
        assert!(x.contains(r#"<audio silent="true"/>"#));
        assert!(toast_xml("a\u{1b}b", "c\u{0}d").contains("<text>ab</text><text>cd</text>"));
    }
}
