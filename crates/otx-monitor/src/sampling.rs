//! Sampling states (MASTER_PROMPT Step 2): how often OTX looks at the system depends on what the
//! user can see. Pure and unit-tested; the loops that use it live in the app and the Core.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// No window and no game: a light check every 5 s.
    Idle,
    /// The OTX window is visible.
    WindowVisible,
    /// A game session is running (window state does not matter).
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    /// Game start/exit detection.
    pub detect: Duration,
    /// System metrics pushed to the UI (`None` = nobody is looking, do not sample).
    pub ui_metrics: Option<Duration>,
    /// Processes other than the game.
    pub others: Duration,
}

pub fn load(window_visible: bool, session: bool) -> Load {
    match (session, window_visible) {
        (true, _) => Load::Session,
        (false, true) => Load::WindowVisible,
        (false, false) => Load::Idle,
    }
}

pub fn rates(load: Load) -> Rates {
    let s = Duration::from_secs;
    match load {
        Load::Idle => Rates {
            detect: s(5),
            ui_metrics: None,
            others: s(5),
        },
        Load::WindowVisible => Rates {
            detect: s(1),
            ui_metrics: Some(s(1)),
            others: s(1),
        },
        // UI updates at most once per second during a session; background processes every 2 s.
        Load::Session => Rates {
            detect: s(2),
            ui_metrics: Some(s(1)),
            others: s(2),
        },
    }
}

/// Sampling threads run below normal priority so they never compete with the game.
/// Only the calling thread of OTX's own process is changed.
pub fn below_normal_priority() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    // SAFETY: GetCurrentThread returns a pseudo handle to the calling thread; nothing to close.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_follow_what_the_user_can_see() {
        assert_eq!(load(false, false), Load::Idle);
        assert_eq!(load(true, false), Load::WindowVisible);
        assert_eq!(load(false, true), Load::Session);
        assert_eq!(load(true, true), Load::Session);
        let idle = rates(Load::Idle);
        assert_eq!(idle.detect, Duration::from_secs(5));
        assert_eq!(idle.ui_metrics, None);
        assert_eq!(rates(Load::WindowVisible).ui_metrics, Some(Duration::from_secs(1)));
        let game = rates(Load::Session);
        assert!(
            game.ui_metrics.unwrap() >= Duration::from_secs(1),
            "UI at most once per second in a session"
        );
        assert_eq!(game.others, Duration::from_secs(2));
    }

    #[test]
    fn priority_change_is_harmless_on_the_test_thread() {
        std::thread::spawn(below_normal_priority).join().unwrap();
    }
}
