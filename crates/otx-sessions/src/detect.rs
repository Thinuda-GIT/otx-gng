//! Game detection 2.0: how the signals combine. No signal needs a handle to the game.
//!
//! Order (first match wins):
//! 1. the user's own mark ("This is a game" / "Not a game");
//! 2. a library match (the exe is in a scanned install folder) — the strongest automatic signal;
//! 3. the deny list of known non-games (browsers, video players, launchers, OBS, Discord…);
//! 4. a known game from the offline knowledge file;
//! 5. frame presentation: in the foreground, fullscreen or borderless, presenting at least
//!    [`MIN_PRESENT_FPS`] for [`PROBE_SECONDS`] seconds.

/// Present rate that counts as "game-like". Video players also present frames, which is why the
/// deny list runs first.
pub const MIN_PRESENT_FPS: f32 = 30.0;
pub const PROBE_SECONDS: u64 = 3;

/// Knowledge-file categories that are never games, plus the deny list below.
pub const NON_GAME_CATEGORIES: &[&str] = &[
    "system",
    "launcher",
    "browser",
    "voice",
    "streaming",
    "security",
    "peripheral",
    "anticheat",
    "audio",
    "updater",
    "accessibility",
];

/// Common fullscreen apps that present frames but are not games (lower-case exe names).
pub const DENY: &[&str] = &[
    "vlc.exe",
    "mpc-hc64.exe",
    "mpc-be64.exe",
    "potplayermini64.exe",
    "mpv.exe",
    "wmplayer.exe",
    "video.ui.exe",
    "microsoft.media.player.exe",
    "applicationframehost.exe",
    "obs64.exe",
    "obs32.exe",
    "discord.exe",
    "spotify.exe",
    "netflix.exe",
    "powerpnt.exe",
    "photos.exe",
    "msedgewebview2.exe",
    "explorer.exe",
    "otx.gng.exe",
    "otx-gng.exe",
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signals {
    pub user_mark: Option<bool>,
    pub library: bool,
    /// Category from the offline knowledge file, if the exe is listed.
    pub category: Option<String>,
    pub foreground_fullscreen: bool,
    /// Measured present rate of the foreground process (None = not probed).
    pub present_fps: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Game(&'static str),
    NotGame(&'static str),
    /// Foreground and fullscreen, not decided yet: probe its present rate.
    Probe,
}

pub fn is_denied(exe: &str, category: Option<&str>) -> bool {
    let e = exe.to_ascii_lowercase();
    DENY.contains(&e.as_str()) || category.is_some_and(|c| NON_GAME_CATEGORIES.contains(&c))
}

pub fn decide(exe: &str, s: &Signals) -> Verdict {
    match s.user_mark {
        Some(true) => return Verdict::Game("you marked it as a game"),
        Some(false) => return Verdict::NotGame("you marked it as not a game"),
        None => {}
    }
    if s.library {
        return Verdict::Game("in your game library");
    }
    if is_denied(exe, s.category.as_deref()) {
        return Verdict::NotGame("on the list of apps that are not games");
    }
    if s.category.as_deref() == Some("game") {
        return Verdict::Game("a known game");
    }
    if !s.foreground_fullscreen {
        return Verdict::NotGame("not a fullscreen app in the foreground");
    }
    match s.present_fps {
        None => Verdict::Probe,
        Some(f) if f >= MIN_PRESENT_FPS => Verdict::Game("fullscreen and drawing frames like a game"),
        Some(_) => Verdict::NotGame("fullscreen but not drawing frames like a game"),
    }
}

/// Is a window covering its whole monitor (fullscreen or borderless)? Rects are (left, top, right, bottom).
pub fn covers_monitor(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    window.0 <= monitor.0 && window.1 <= monitor.1 && window.2 >= monitor.2 && window.3 >= monitor.3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> Signals {
        Signals::default()
    }

    #[test]
    fn user_mark_wins_over_everything() {
        let sig = Signals {
            library: true,
            user_mark: Some(false),
            ..s()
        };
        assert!(matches!(decide("game.exe", &sig), Verdict::NotGame(_)));
        let sig = Signals {
            user_mark: Some(true),
            ..s()
        };
        assert!(matches!(decide("vlc.exe", &sig), Verdict::Game(_)));
    }

    #[test]
    fn library_beats_the_deny_list() {
        let sig = Signals { library: true, ..s() };
        assert!(matches!(decide("explorer.exe", &sig), Verdict::Game(_)));
    }

    #[test]
    fn fullscreen_video_is_not_a_game() {
        let sig = Signals {
            foreground_fullscreen: true,
            present_fps: Some(60.0),
            ..s()
        };
        assert!(matches!(decide("vlc.exe", &sig), Verdict::NotGame(_)));
        let browser = Signals {
            category: Some("browser".into()),
            ..sig.clone()
        };
        assert!(matches!(decide("chrome.exe", &browser), Verdict::NotGame(_)));
    }

    #[test]
    fn unknown_fullscreen_app_is_probed_then_decided() {
        let mut sig = Signals {
            foreground_fullscreen: true,
            ..s()
        };
        assert_eq!(decide("indie.exe", &sig), Verdict::Probe);
        sig.present_fps = Some(144.0);
        assert!(matches!(decide("indie.exe", &sig), Verdict::Game(_)));
        sig.present_fps = Some(2.0);
        assert!(matches!(decide("indie.exe", &sig), Verdict::NotGame(_)));
    }

    #[test]
    fn windowed_unknown_app_is_not_a_game() {
        assert!(matches!(decide("indie.exe", &s()), Verdict::NotGame(_)));
    }

    #[test]
    fn known_game_needs_no_probe() {
        let sig = Signals {
            category: Some("game".into()),
            ..s()
        };
        assert!(matches!(decide("cs2.exe", &sig), Verdict::Game(_)));
    }

    #[test]
    fn borderless_covers_the_monitor() {
        assert!(covers_monitor((0, 0, 1920, 1080), (0, 0, 1920, 1080)));
        assert!(covers_monitor((-8, -8, 1928, 1088), (0, 0, 1920, 1080)));
        assert!(!covers_monitor((0, 0, 1920, 1040), (0, 0, 1920, 1080)));
        assert!(covers_monitor((1920, 0, 4480, 1440), (1920, 0, 4480, 1440)));
    }
}
