//! Shared Core state.

use crate::journal::Journal;
use otx_protocol::{CoreMode, CoreStatus, SystemInfo, PROTOCOL_VERSION};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct CoreState {
    pub mode: CoreMode,
    pub dev: bool,
    pub safe_mode: bool,
    pub dry_run: bool,
    pub elevated: bool,
    /// Directory holding otx-core.exe; the UI exe must live here in service mode.
    pub core_dir: PathBuf,
    /// Logs, journal and markers.
    pub data_dir: PathBuf,
    pub started: Instant,
    pub recovered_changes: u32,
    /// Write-ahead change journal.
    pub journal: Mutex<Journal>,
    /// System info is cached briefly: it is cheap but not free (disk IOCTLs, DXGI).
    sysinfo_cache: Mutex<Option<(Instant, SystemInfo)>>,
    /// The running Game Mode session, if any.
    pub session: Mutex<Option<crate::session::Active>>,
    /// The system layer: real Windows, or a fake in tests.
    pub platform: std::sync::Arc<dyn crate::platform::Platform>,
    /// The user's "keep untouched" list (lower-case exe names, 3.3).
    pub keep: Mutex<Vec<String>>,
    /// Focus mode rules as last applied (re-applied when a game starts or ends).
    pub shaper_rules: Mutex<Vec<otx_protocol::ShaperRuleSpec>>,
    /// The game the app last reported with the Focus rules (held back like the session's game).
    pub focus_game: Mutex<Option<String>>,
    /// One shaper change at a time (apply, re-apply, restore).
    pub shaper_lock: Mutex<()>,
}

const SYSINFO_TTL: Duration = Duration::from_secs(30);

impl CoreState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mode: CoreMode,
        dev: bool,
        safe_mode: bool,
        dry_run: bool,
        elevated: bool,
        core_dir: PathBuf,
        data_dir: PathBuf,
        recovered_changes: u32,
        journal: Journal,
    ) -> Self {
        let keep = Mutex::new(crate::keep::load(&data_dir));
        let shaper_rules = Mutex::new(crate::shaper::load_rules(&data_dir));
        Self {
            mode,
            dev,
            safe_mode,
            dry_run,
            elevated,
            core_dir,
            data_dir,
            started: Instant::now(),
            recovered_changes,
            journal: Mutex::new(journal),
            sysinfo_cache: Mutex::new(None),
            session: Mutex::new(None),
            platform: std::sync::Arc::new(crate::platform::Windows),
            keep,
            shaper_rules,
            focus_game: Mutex::new(None),
            shaper_lock: Mutex::new(()),
        }
    }

    /// Tests: run against a fake system layer.
    #[cfg(test)]
    pub fn with_platform(mut self, p: std::sync::Arc<dyn crate::platform::Platform>) -> Self {
        self.platform = p;
        self
    }

    /// Undo operations run on this state's platform, honouring dry run.
    pub fn reverter(&self) -> crate::platform::PlatformReverter<'_> {
        crate::platform::PlatformReverter {
            platform: self.platform.as_ref(),
            dry_run: self.dry_run,
        }
    }

    pub fn status(&self) -> CoreStatus {
        CoreStatus {
            core_version: env!("CARGO_PKG_VERSION").into(),
            protocol: PROTOCOL_VERSION,
            mode: self.mode,
            elevated: self.elevated,
            safe_mode: self.safe_mode,
            dry_run: self.dry_run,
            recovered_changes: self.recovered_changes,
            uptime_secs: self.started.elapsed().as_secs(),
        }
    }

    pub fn system_info(&self) -> SystemInfo {
        let mut cache = self.sysinfo_cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((at, info)) = cache.as_ref() {
            if at.elapsed() < SYSINFO_TTL {
                return info.clone();
            }
        }
        let info = otx_sysinfo::collect();
        *cache = Some((Instant::now(), info.clone()));
        info
    }
}
