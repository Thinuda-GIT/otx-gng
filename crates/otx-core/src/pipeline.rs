//! Boost 2.0 pipeline (MASTER_PROMPT Step 4). Ten steps, each journaled through the Core's
//! actions, each honouring dry run, each reporting its measured result or why it was skipped.
//! A failing step rolls back only itself (an action that fails forgets its own journal entry);
//! the other steps continue.
//!
//! Every OS effect goes through `BoostEnv`, so each step is unit-tested against `FakeEnv`.
//! `CoreEnv` is the real implementation on top of `CoreState`.

use crate::process::ActionError;
use crate::state::CoreState;
use otx_monitor::policy::ShapeVerdict;
use otx_protocol::{ErrorCode, PriorityLevel, ProcessRef, RamMethod, Response, SessionProfile, SessionStep, StepStatus};

/// Other optimizers that may fight over the same settings (warning only; OTX never touches them).
pub const OTHER_BOOSTERS: &[(&str, &str)] = &[
    ("razercortex.exe", "Razer Cortex"),
    ("processlasso.exe", "Process Lasso"),
    ("processgovernor.exe", "Process Lasso"),
    ("wisegamebooster.exe", "Wise Game Booster"),
    ("asc.exe", "Advanced SystemCare"),
    ("gamefire.exe", "GameFire"),
    ("msiafterburner.exe", "MSI Afterburner"),
];

#[derive(Debug, Clone)]
pub struct Proc {
    pub r: ProcessRef,
    pub name: String,
    pub session_id: u32,
    pub cpu_100ns: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct Memory {
    pub available_pct: f64,
    pub commit_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryLevel {
    Healthy,
    Pressure,
    Critical,
}

impl Memory {
    /// The RAM Cleaner's status rule (MASTER_PROMPT 8.2; same thresholds as the UI's `ramLevel`):
    /// Critical below 5% available or at 95%+ commit, Under pressure below 10% or at 90%+.
    pub fn level(&self) -> MemoryLevel {
        if self.available_pct < 5.0 || self.commit_pct >= 95.0 {
            MemoryLevel::Critical
        } else if self.available_pct < 10.0 || self.commit_pct >= 90.0 {
            MemoryLevel::Pressure
        } else {
            MemoryLevel::Healthy
        }
    }

    pub fn under_pressure(&self) -> bool {
        self.level() != MemoryLevel::Healthy
    }

    /// Smart mode: nothing when healthy; gentle methods under pressure; the standby list only when
    /// Critical (low-priority pages first; the Core purges the full list only if still Critical).
    pub fn smart_methods(&self) -> Vec<RamMethod> {
        let mut m = match self.level() {
            MemoryLevel::Healthy => return vec![],
            _ => vec![RamMethod::MemoryPriority, RamMethod::TrimWorkingSets, RamMethod::FlushModified],
        };
        if self.level() == MemoryLevel::Critical {
            m.extend([RamMethod::PurgeLowPriorityStandby, RamMethod::PurgeStandby]);
        }
        m
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// Windows refused access: normal for games protected by an anti-cheat.
    Denied,
    Other(String),
}

impl From<ActionError> for Fail {
    fn from(e: ActionError) -> Self {
        match e.code {
            ErrorCode::ProtectedProcess | ErrorCode::AntiCheatActive => Fail::Denied,
            _ if e.message.to_ascii_lowercase().contains("access is denied") => Fail::Denied,
            _ => Fail::Other(e.message),
        }
    }
}

/// Journal ids of what an action changed (empty in dry run).
pub type Ids = Vec<String>;

pub trait BoostEnv {
    fn processes(&self) -> Vec<Proc>;
    fn on_battery(&self) -> bool;
    fn logical_cpus(&self) -> usize;
    fn memory(&self) -> Memory;
    /// Waits between two CPU samples (a no-op in tests).
    fn pause(&self, ms: u64);
    fn set_priority(&self, p: ProcessRef, level: PriorityLevel, dry: bool) -> Result<Ids, Fail>;
    fn opt_out_throttling(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail>;
    /// Below Normal + efficiency mode (EcoQoS).
    fn calm(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail>;
    /// Windows 11 user-configured power mode; `None` on Windows 10.
    fn power_mode(&self, ac: bool) -> Option<String>;
    fn set_power_mode(&self, ac: bool, guid: &str, dry: bool) -> Result<Ids, String>;
    fn set_performance_plan(&self, dry: bool) -> Result<Ids, String>;
    /// Returns the ids and the measured MB of extra available memory.
    fn clean_memory(&self, methods: &[RamMethod], allow: &[String], skip: &[String], dry: bool) -> Result<(Ids, i64), String>;
    /// The Core's stored "keep untouched" list (lower-case exe names).
    fn kept(&self) -> Vec<String> {
        vec![]
    }
    /// Stops the chosen curated services that are running (journaled per service).
    fn pause_services(&self, names: &[String], dry: bool) -> crate::services::Paused;
    /// Blocks the internet of these apps for the session (already checked against the
    /// safeguards): temporary firewall rules, journaled per rule.
    fn pause_network(&self, exes: &[String], dry: bool) -> crate::services::Paused;
    /// Wi-Fi game mode on every connected Wi-Fi interface, journaled per setting.
    fn wifi_game_mode(&self, dry: bool) -> Result<WifiOutcome, String>;
}

#[derive(Debug, Default, PartialEq)]
pub struct WifiOutcome {
    pub ids: Ids,
    /// What changed (or would), e.g. "background scanning off".
    pub changed: Vec<String>,
    pub failed: Vec<String>,
    /// No connected Wi-Fi interface.
    pub no_wifi: bool,
}

/// What Wi-Fi game mode wants for a setting, and how to say it.
pub fn wifi_target(setting: &str) -> Option<(bool, &'static str)> {
    match setting {
        "backgroundScan" => Some((false, "background scanning off")),
        "mediaStreaming" => Some((true, "media streaming mode on")),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub steps: Vec<SessionStep>,
    pub entries: Vec<String>,
    pub freed_mb: i64,
    /// Kernel-level anti-cheat detected: strict policy (3.4).
    pub strict: bool,
}

fn step(id: &str, label: &str, status: StepStatus, detail: impl Into<String>) -> SessionStep {
    let d: String = detail.into();
    SessionStep {
        id: id.into(),
        label: label.into(),
        status,
        detail: (!d.is_empty()).then_some(d),
    }
}

/// Background CPU of `pids` in % of the whole CPU, sampled over `ms`.
fn cpu_of(env: &dyn BoostEnv, pids: &[u32], ms: u64) -> f32 {
    let sum = |ps: &[Proc]| ps.iter().filter(|p| pids.contains(&p.r.pid)).map(|p| p.cpu_100ns).sum::<u64>();
    let a = sum(&env.processes());
    env.pause(ms);
    let b = sum(&env.processes());
    otx_monitor::calc::cpu_percent(b.saturating_sub(a), ms * 10_000, env.logical_cpus())
}

pub struct Run<'a> {
    pub env: &'a dyn BoostEnv,
    pub profile: &'a SessionProfile,
    pub game: Option<ProcessRef>,
    pub dry: bool,
    /// The app that asked for the session (OTX.GNG itself): never calmed, even if listed.
    pub owner_pid: Option<u32>,
    pub out: Outcome,
}

impl<'a> Run<'a> {
    pub fn new(env: &'a dyn BoostEnv, profile: &'a SessionProfile, game: Option<ProcessRef>, dry: bool) -> Self {
        Self {
            env,
            profile,
            game,
            dry,
            owner_pid: None,
            out: Outcome::default(),
        }
    }

    pub fn owner(mut self, pid: u32) -> Self {
        self.owner_pid = Some(pid);
        self
    }

    fn push(&mut self, s: SessionStep) {
        self.out.steps.push(s);
    }

    /// The user's keep-untouched apps: the profile's list plus the one the Core stores.
    fn keep(&self) -> Vec<String> {
        let mut k: Vec<String> = self.profile.keep.iter().map(|s| s.to_ascii_lowercase()).collect();
        k.extend(self.env.kept());
        k
    }

    fn game_exe(&self, ps: &[Proc]) -> Option<String> {
        let g = self.game?;
        ps.iter().find(|p| p.r == g).map(|p| p.name.clone())
    }

    /// Runs all ten steps in order.
    pub fn all(mut self) -> Outcome {
        let ps = self.env.processes();
        let exe = self.game_exe(&ps);
        self.snapshot();
        self.preflight(&ps);
        self.prioritize(exe.as_deref());
        self.calm_background(&ps, exe.as_deref());
        self.services();
        self.network(exe.as_deref());
        self.power();
        self.memory(exe.as_deref());
        self.watchdog();
        self.summary();
        self.out
    }

    /// 1. A journal checkpoint: every change below is recorded before it is made.
    pub fn snapshot(&mut self) {
        let detail = if self.dry {
            "Dry run: nothing below is changed"
        } else {
            "Every change below is journaled before it is made"
        };
        self.push(step("snapshot", "Snapshot current state", StepStatus::Done, detail));
    }

    /// 2. Anti-cheat policy, power source, other boosters.
    pub fn preflight(&mut self, ps: &[Proc]) {
        let mut notes = Vec::new();
        let running: Vec<String> = ps.iter().map(|p| p.name.to_ascii_lowercase()).collect();
        let ac = otx_monitor::policy::anticheat_products()
            .iter()
            .find(|a| a.processes.iter().any(|n| running.contains(&n.to_ascii_lowercase())));
        match ac {
            Some(a) if a.kernel_level => {
                self.out.strict = true;
                notes.push(format!("{} running: strict policy (no affinity changes, Mini HUD off)", a.name));
            }
            Some(a) => notes.push(format!("{} running: normal policy", a.name)),
            None => notes.push("No anti-cheat detected".into()),
        }
        notes.push(if self.env.on_battery() {
            "on battery".into()
        } else {
            "plugged in".to_string()
        });
        let mut others: Vec<&str> = OTHER_BOOSTERS
            .iter()
            .filter(|(exe, _)| running.iter().any(|r| r == exe))
            .map(|(_, name)| *name)
            .collect();
        others.dedup();
        let status = if others.is_empty() {
            StepStatus::Done
        } else {
            notes.push(format!("{} is also running and may change the same settings", others.join(", ")));
            StepStatus::Done
        };
        self.push(step("preflight", "Pre-flight checks", status, notes.join("; ")));
    }

    /// 3. Game priority (Above Normal; High only if the profile says so) and throttling opt-out.
    pub fn prioritize(&mut self, exe: Option<&str>) {
        let (Some(g), Some(exe)) = (self.game, exe) else {
            return self.push(step(
                "cpu-game",
                "Prioritize the game",
                StepStatus::Skipped,
                "No game running: general tune-up",
            ));
        };
        let level = match self.profile.game_priority {
            PriorityLevel::High => PriorityLevel::High,
            _ => PriorityLevel::AboveNormal,
        };
        let mut done = Vec::new();
        match self.env.set_priority(g, level, self.dry) {
            Ok(ids) => {
                self.out.entries.extend(ids);
                done.push(format!("priority {}", otx_monitor::priority_class_name(level)));
            }
            Err(Fail::Denied) => {
                return self.push(step(
                    "cpu-game",
                    "Prioritize the game",
                    StepStatus::Skipped,
                    "Protected by anti-cheat — skipped (this is normal)",
                ));
            }
            Err(Fail::Other(e)) => {
                return self.push(step("cpu-game", "Prioritize the game", StepStatus::Failed, e));
            }
        }
        match self.env.opt_out_throttling(g, self.dry) {
            Ok(ids) => {
                self.out.entries.extend(ids);
                done.push("power throttling off".into());
            }
            Err(_) => done.push("power throttling unchanged (Windows refused)".into()),
        }
        let prefix = if self.dry { "Would set " } else { "" };
        self.push(step(
            "cpu-game",
            "Prioritize the game",
            StepStatus::Done,
            format!("{prefix}{exe}: {}", done.join(", ")),
        ));
    }

    /// 4. Efficiency mode + Below Normal for the profile's background apps.
    ///
    /// Never a protected process, a service (session 0) or the game. Their CPU is measured
    /// before and after.
    pub fn calm_background(&mut self, ps: &[Proc], exe: Option<&str>) {
        let keep = self.keep();
        let wanted: Vec<String> = self
            .profile
            .background
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .filter(|s| !keep.contains(s))
            .collect();
        if wanted.is_empty() {
            return self.push(step(
                "cpu-bg",
                "Calm background apps",
                StepStatus::Skipped,
                "No background apps listed in this profile",
            ));
        }
        let targets: Vec<&Proc> = ps
            .iter()
            .filter(|p| p.session_id != 0)
            .filter(|p| wanted.contains(&p.name.to_ascii_lowercase()))
            .filter(|p| Some(p.name.as_str()) != exe && Some(p.r) != self.game)
            .filter(|p| Some(p.r.pid) != self.owner_pid)
            .filter(|p| !otx_monitor::policy::is_protected(&p.name))
            .collect();
        if targets.is_empty() {
            return self.push(step(
                "cpu-bg",
                "Calm background apps",
                StepStatus::Skipped,
                "None of the listed apps is running",
            ));
        }
        let pids: Vec<u32> = targets.iter().map(|p| p.r.pid).collect();
        let before = (!self.dry).then(|| cpu_of(self.env, &pids, 500));
        let mut calmed = 0;
        let mut refused = 0;
        for p in &targets {
            match self.env.calm(p.r, self.dry) {
                Ok(ids) => {
                    self.out.entries.extend(ids);
                    calmed += 1;
                }
                Err(_) => refused += 1,
            }
        }
        let mut detail = if self.dry {
            format!("Would calm {calmed} apps (Below Normal + efficiency mode)")
        } else {
            format!("{calmed} apps calmed (Below Normal + efficiency mode)")
        };
        if refused > 0 {
            detail.push_str(&format!("; {refused} refused by Windows"));
        }
        if let Some(b) = before {
            let after = cpu_of(self.env, &pids, 500);
            detail.push_str(&format!("; their CPU {b:.1}% → {after:.1}% (measured)"));
        }
        let status = if calmed > 0 { StepStatus::Done } else { StepStatus::Failed };
        self.push(step("cpu-bg", "Calm background apps", status, detail));
    }

    /// 5. Services and updaters the user opted into (PC Boost → Services, Step 8).
    pub fn services(&mut self) {
        const L: &str = "Pause services and updaters";
        if self.profile.pause_services.is_empty() {
            return self.push(step(
                "services",
                L,
                StepStatus::Skipped,
                "None chosen (you pick them in PC Boost → Background)",
            ));
        }
        let r = self.env.pause_services(&self.profile.pause_services, self.dry);
        self.out.entries.extend(r.ids);
        let mut parts = Vec::new();
        if !r.paused.is_empty() {
            let verb = if self.dry { "Would pause" } else { "Paused" };
            parts.push(format!("{verb} {} until the session ends", r.paused.join(", ")));
        }
        if r.idle > 0 {
            parts.push(format!("{} not running", r.idle));
        }
        if !r.refused.is_empty() {
            parts.push(format!("left alone: {}", r.refused.join("; ")));
        }
        let status = if !r.paused.is_empty() {
            StepStatus::Done
        } else if r.refused.is_empty() {
            StepStatus::Skipped
        } else {
            StepStatus::Failed
        };
        self.push(step("services", L, status, parts.join("; ")));
    }

    /// Step 6, network: "pause during play" (temporary firewall blocks) and Wi-Fi game mode, which is
    /// Experimental. Focus mode stays a separate switch in Traffic Shaper.
    pub fn network(&mut self, game_exe: Option<&str>) {
        const L: &str = "Network";
        let mut parts: Vec<String> = Vec::new();
        let (mut did, mut failed) = (false, false);
        if !self.profile.pause_network.is_empty() {
            let keep = self.keep();
            let mut ok: Vec<String> = Vec::new();
            let mut refused: Vec<String> = Vec::new();
            for exe in self.profile.pause_network.iter().take(32) {
                if ok.iter().any(|o| o.eq_ignore_ascii_case(exe)) {
                    continue;
                }
                match otx_monitor::policy::shape_verdict(exe, game_exe) {
                    ShapeVerdict::Never(why) | ShapeVerdict::Suspended(why) => refused.push(format!("{exe} ({why})")),
                    ShapeVerdict::Allowed if keep.contains(&exe.to_ascii_lowercase()) => {
                        refused.push(format!("{exe} (on your keep-untouched list)"))
                    }
                    ShapeVerdict::Allowed => ok.push(exe.clone()),
                }
            }
            let r = if ok.is_empty() {
                crate::services::Paused::default()
            } else {
                self.env.pause_network(&ok, self.dry)
            };
            self.out.entries.extend(r.ids);
            if !r.paused.is_empty() {
                did = true;
                let verb = if self.dry { "Would pause" } else { "Paused" };
                parts.push(format!("{verb} internet for {} until the session ends", r.paused.join(", ")));
            }
            if r.idle > 0 {
                parts.push(format!("{} not running", r.idle));
            }
            refused.extend(r.refused);
            if !refused.is_empty() {
                failed |= r.paused.is_empty();
                parts.push(format!("left alone: {}", refused.join("; ")));
            }
        }
        if self.profile.wifi_game_mode {
            match self.env.wifi_game_mode(self.dry) {
                Ok(w) if w.no_wifi => parts.push("Wi-Fi game mode: no Wi-Fi connection".into()),
                Ok(w) => {
                    self.out.entries.extend(w.ids);
                    if !w.changed.is_empty() {
                        did = true;
                        let verb = if self.dry { "would turn" } else { "turned" };
                        parts.push(format!(
                            "Wi-Fi game mode (Experimental) {verb} {}; restored when the session ends",
                            w.changed.join(" and ")
                        ));
                    } else if w.failed.is_empty() {
                        parts.push("Wi-Fi game mode: already set".into());
                    }
                    if !w.failed.is_empty() {
                        failed = true;
                        parts.push(format!("Wi-Fi game mode failed: {}", w.failed.join("; ")));
                    }
                }
                Err(e) => {
                    failed = true;
                    parts.push(format!("Wi-Fi game mode unavailable: {e}"));
                }
            }
        }
        if parts.is_empty() {
            return self.push(step(
                "network",
                L,
                StepStatus::Skipped,
                "Nothing to pause in this profile; Focus mode is a separate switch in Traffic Shaper",
            ));
        }
        let status = if did {
            StepStatus::Done
        } else if failed {
            StepStatus::Failed
        } else {
            StepStatus::Skipped
        };
        self.push(step("network", L, status, parts.join("; ")));
    }

    /// 7. Windows 11: power mode Best performance. Windows 10 (no power modes): the performance plan.
    pub fn power(&mut self) {
        const L: &str = "Power";
        if !self.profile.high_performance_power {
            return self.push(step("power", L, StepStatus::Skipped, "Off in this profile"));
        }
        let battery = self.env.on_battery();
        if battery && !self.profile.power_on_battery {
            return self.push(step("power", L, StepStatus::Skipped, "On battery: left as is (your setting)"));
        }
        let ac = !battery;
        match self.env.power_mode(ac) {
            Some(cur) if cur == crate::power_mode::BEST_PERFORMANCE => {
                self.push(step("power", L, StepStatus::Skipped, "Already on Best performance"));
            }
            Some(cur) => match self.env.set_power_mode(ac, crate::power_mode::BEST_PERFORMANCE, self.dry) {
                Ok(ids) => {
                    self.out.entries.extend(ids);
                    let verb = if self.dry { "Would switch" } else { "Switched" };
                    self.push(step(
                        "power",
                        L,
                        StepStatus::Done,
                        format!(
                            "{verb} power mode {} → Best performance; restored when the session ends",
                            crate::power_mode::name(&cur)
                        ),
                    ));
                }
                Err(e) => self.push(step("power", L, StepStatus::Failed, e)),
            },
            None => match self.env.set_performance_plan(self.dry) {
                Ok(ids) => {
                    self.out.entries.extend(ids);
                    let verb = if self.dry { "Would switch" } else { "Switched" };
                    self.push(step(
                        "power",
                        L,
                        StepStatus::Done,
                        format!("{verb} to the High performance plan; restored when the session ends"),
                    ));
                }
                Err(e) => self.push(step("power", L, StepStatus::Failed, e)),
            },
        }
    }

    /// 8. Memory: only under real pressure (Step 8 rules).
    pub fn memory(&mut self, exe: Option<&str>) {
        const L: &str = "Free memory";
        if !self.profile.clean_memory {
            return self.push(step("ram", L, StepStatus::Skipped, "Off in this profile"));
        }
        let m = self.env.memory();
        let methods = if m.under_pressure() {
            m.smart_methods()
        } else if self.profile.clean_memory_always {
            // The profile asked for "always": gentle methods only. Windows' cache is never
            // purged while memory is healthy (it refills from disk, which can cost a hitch).
            vec![RamMethod::MemoryPriority, RamMethod::TrimWorkingSets, RamMethod::FlushModified]
        } else {
            vec![]
        };
        if methods.is_empty() {
            return self.push(step(
                "ram",
                L,
                StepStatus::Skipped,
                format!(
                    "Skipped — memory is healthy ({:.0}% available, commit {:.0}%; Windows' cache is helping you)",
                    m.available_pct, m.commit_pct
                ),
            ));
        }
        let skip: Vec<String> = exe.iter().map(|s| s.to_string()).collect();
        let mut allow = self.profile.allow.clone();
        allow.extend(self.keep());
        match self.env.clean_memory(&methods, &allow, &skip, self.dry) {
            Ok((ids, freed)) => {
                self.out.entries.extend(ids);
                self.out.freed_mb = freed;
                let detail = if self.dry {
                    "Would lower background memory priority and trim idle apps".to_string()
                } else {
                    format!("{} MB more available (measured)", freed.max(0))
                };
                self.push(step("ram", L, StepStatus::Done, detail));
            }
            Err(e) => self.push(step("ram", L, StepStatus::Failed, e)),
        }
    }

    /// 9. Watchdog (auto-revert). The session recorder joins with Sessions (Step 5).
    pub fn watchdog(&mut self) {
        let (status, detail) = match (self.dry, self.game.is_some()) {
            (true, _) => (StepStatus::Skipped, "Dry run: nothing to revert"),
            (false, true) => (StepStatus::Done, "Everything reverts when the game exits"),
            (false, false) => (StepStatus::Done, "Everything reverts when you end the session or close OTX.GNG"),
        };
        self.push(step("watchdog", "Auto-revert watchdog", status, detail));
    }

    /// 10. What changed, what was skipped, and what failed.
    pub fn summary(&mut self) {
        let count = |st: StepStatus| self.out.steps.iter().filter(|s| s.status == st).count();
        let (done, skipped, failed) = (count(StepStatus::Done), count(StepStatus::Skipped), count(StepStatus::Failed));
        let changes = self.out.entries.len();
        let mut d = if self.dry {
            format!("Dry run: {done} steps would act, {skipped} skipped")
        } else {
            format!("{changes} changes made in {done} steps, {skipped} skipped")
        };
        if failed > 0 {
            d.push_str(&format!(", {failed} failed (each undid itself)"));
        }
        self.push(step(
            "summary",
            "Summary",
            if failed > 0 { StepStatus::Failed } else { StepStatus::Done },
            d,
        ));
    }
}

/* ---------- Real environment ---------- */

pub struct CoreEnv<'a> {
    pub state: &'a CoreState,
}

/// True when moving from `current` to `target` lowers the priority.
fn lowers(current: PriorityLevel, target: PriorityLevel) -> bool {
    fn rank(l: PriorityLevel) -> u8 {
        match l {
            PriorityLevel::Idle => 0,
            PriorityLevel::BelowNormal => 1,
            PriorityLevel::Normal => 2,
            PriorityLevel::AboveNormal => 3,
            PriorityLevel::High => 4,
        }
    }
    rank(target) < rank(current)
}

fn ids_of(r: Result<Response, ActionError>) -> Result<Ids, Fail> {
    match r {
        Ok(Response::Action(a)) => Ok(a.change_id.into_iter().collect()),
        Ok(_) => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

impl CoreEnv<'_> {
    fn record(&self, e: crate::journal::Entry) -> Result<Ids, String> {
        let id = e.id.clone();
        self.state
            .journal
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .record(e)
            .map(|_| vec![id])
            .map_err(|e| format!("could not write the change journal: {e}"))
    }

    fn forget(&self, ids: &[String]) {
        let mut j = self.state.journal.lock().unwrap_or_else(|p| p.into_inner());
        for id in ids {
            let _ = j.forget(id);
        }
    }

    fn entry(title: String, detail: String, revert: crate::journal::RevertOp) -> crate::journal::Entry {
        crate::journal::Entry {
            id: crate::server::random_hex(8),
            created_unix: crate::process::now_unix(),
            title,
            detail,
            scope: crate::journal::ChangeScope::Session,
            revert,
        }
    }
}

impl BoostEnv for CoreEnv<'_> {
    fn processes(&self) -> Vec<Proc> {
        otx_monitor::nt::processes()
            .unwrap_or_default()
            .into_iter()
            .map(|p| Proc {
                r: ProcessRef {
                    pid: p.pid,
                    create_time: p.create_time,
                },
                name: p.name,
                session_id: p.session_id,
                cpu_100ns: p.cpu_time_100ns,
            })
            .collect()
    }
    fn on_battery(&self) -> bool {
        otx_sysinfo::power_info().map(|p| p.on_battery).unwrap_or(false)
    }
    fn logical_cpus(&self) -> usize {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
    }
    fn memory(&self) -> Memory {
        crate::ram::pressure()
    }
    fn pause(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    fn set_priority(&self, p: ProcessRef, level: PriorityLevel, dry: bool) -> Result<Ids, Fail> {
        ids_of(crate::actions::set_priority(self.state, p, level, dry))
    }
    fn opt_out_throttling(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail> {
        ids_of(crate::actions::opt_out_throttling(self.state, p, dry))
    }
    fn calm(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail> {
        // Calming only ever lowers: an app already at Low (Idle) or Below normal keeps its priority.
        let current = crate::process::open(p, crate::process::RIGHTS_SET)
            .ok()
            .and_then(|t| crate::process::current_priority(&t));
        let mut ids = if current.is_some_and(|c| !lowers(c, PriorityLevel::BelowNormal)) {
            Ids::new()
        } else {
            ids_of(crate::actions::set_priority(self.state, p, PriorityLevel::BelowNormal, dry))?
        };
        match ids_of(crate::actions::set_efficiency(self.state, p, true, dry)) {
            Ok(more) => ids.extend(more),
            Err(e) => {
                // Roll back only this app's half-done change.
                let mut j = self.state.journal.lock().unwrap_or_else(|p| p.into_inner());
                let _ = j.revert_where(&self.state.reverter(), |e| ids.contains(&e.id));
                return Err(e);
            }
        }
        Ok(ids)
    }
    fn power_mode(&self, ac: bool) -> Option<String> {
        self.state.platform.power_mode_get(ac)
    }
    fn set_power_mode(&self, ac: bool, guid: &str, dry: bool) -> Result<Ids, String> {
        let prev = self.power_mode(ac).ok_or("power modes need Windows 11")?;
        if dry || self.state.dry_run {
            return Ok(vec![]);
        }
        let ids = self.record(Self::entry(
            format!("Power mode: {} (session)", crate::power_mode::name(guid)),
            format!("was {}", crate::power_mode::name(&prev)),
            crate::journal::RevertOp::PowerMode { ac, guid: prev },
        ))?;
        if let Err(e) = self.state.platform.power_mode_set(ac, guid) {
            self.forget(&ids);
            return Err(e);
        }
        Ok(ids)
    }
    fn set_performance_plan(&self, dry: bool) -> Result<Ids, String> {
        use otx_tweaks::{win::WinSys, Prev, Scope, Sys};
        let sys = WinSys { scope: Scope::Machine };
        let prev = sys.active_scheme()?;
        if dry || self.state.dry_run {
            return Ok(vec![]);
        }
        let ids = self.record(Self::entry(
            "Power plan: high performance (session)".into(),
            format!("was {prev}"),
            crate::journal::RevertOp::Tweak {
                id: otx_tweaks::engine::SESSION_POWER.into(),
                prev: vec![Prev::Scheme { scheme: prev }],
            },
        ))?;
        if let Err(e) = sys.performance_scheme().and_then(|s| sys.set_active_scheme(&s)) {
            self.forget(&ids);
            return Err(e);
        }
        Ok(ids)
    }
    fn clean_memory(&self, methods: &[RamMethod], allow: &[String], skip: &[String], dry: bool) -> Result<(Ids, i64), String> {
        let o = crate::ram::clean(methods, allow, skip, dry || self.state.dry_run);
        let ids = match o.journal {
            Some(e) => self.record(e)?,
            None => vec![],
        };
        Ok((ids, o.report.freed_mb))
    }
    fn kept(&self) -> Vec<String> {
        self.state.keep.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
    fn pause_services(&self, names: &[String], dry: bool) -> crate::services::Paused {
        crate::services::pause_all(self.state, names, dry)
    }
    fn pause_network(&self, exes: &[String], dry: bool) -> crate::services::Paused {
        let dry = dry || self.state.dry_run;
        let mut out = crate::services::Paused::default();
        for exe in exes {
            let paths = crate::shaper::paths_of(exe);
            if paths.is_empty() {
                out.idle += 1;
                continue;
            }
            let mut ok = false;
            for (i, path) in paths.iter().enumerate() {
                if let Some(why) = crate::shaper::signer_refusal(self.state, path) {
                    out.refused.push(format!("{exe} ({why})"));
                    continue;
                }
                for inbound in [false, true] {
                    if dry {
                        ok = true;
                        continue;
                    }
                    let name = crate::shaper::pause_rule_name(exe, i, inbound);
                    let ids = match self.record(Self::entry(
                        format!("Paused internet for {exe} (session)"),
                        path.clone(),
                        crate::journal::RevertOp::FirewallRule { name: name.clone() },
                    )) {
                        Ok(ids) => ids,
                        Err(e) => {
                            out.refused.push(format!("{exe} ({e})"));
                            continue;
                        }
                    };
                    match self.state.platform.firewall_add_block(&name, path, inbound) {
                        Ok(()) => {
                            ok = true;
                            out.ids.extend(ids);
                        }
                        Err(e) => {
                            self.forget(&ids);
                            out.refused.push(format!("{exe} (firewall rule failed: {e})"));
                        }
                    }
                }
            }
            if ok {
                out.paused.push(exe.clone());
            }
        }
        out
    }
    fn wifi_game_mode(&self, dry: bool) -> Result<WifiOutcome, String> {
        let dry = dry || self.state.dry_run;
        let now = self.state.platform.wlan_settings()?;
        let mut out = WifiOutcome {
            no_wifi: now.is_empty(),
            ..Default::default()
        };
        for (interface, setting, current) in now {
            let Some((want, label)) = wifi_target(&setting) else { continue };
            if current == want {
                continue;
            }
            if dry {
                out.changed.push(label.into());
                continue;
            }
            // A journal error skips this setting only; the ones already changed keep their ids.
            let ids = match self.record(Self::entry(
                format!("Wi-Fi: {label} (session)"),
                format!("interface {interface}; was {}", if current { "on" } else { "off" }),
                crate::journal::RevertOp::WlanSetting {
                    interface: interface.clone(),
                    setting: setting.clone(),
                    value: current,
                },
            )) {
                Ok(ids) => ids,
                Err(e) => {
                    out.failed.push(format!("{label}: {e}"));
                    continue;
                }
            };
            match self.state.platform.wlan_set(&interface, &setting, want) {
                Ok(()) => {
                    out.ids.extend(ids);
                    out.changed.push(label.into());
                }
                Err(e) => {
                    self.forget(&ids);
                    out.failed.push(format!("{label}: {e}"));
                }
            }
        }
        Ok(out)
    }
}

/* ---------- Tests (fake environment; nothing touches Windows) ---------- */

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct FakeEnv {
        pub procs: Vec<Proc>,
        pub battery: bool,
        pub mem: Option<Memory>,
        pub mode: Option<String>,
        pub deny: Vec<u32>,
        pub fail_power: bool,
        pub calls: RefCell<Vec<String>>,
        pub next: RefCell<u32>,
        pub keep: Vec<String>,
        /// Connected Wi-Fi: (setting, current value); None = no Wi-Fi.
        pub wifi: Option<Vec<(String, bool)>>,
    }

    impl FakeEnv {
        fn id(&self, what: String, dry: bool) -> Ids {
            self.calls.borrow_mut().push(if dry { format!("dry {what}") } else { what });
            if dry {
                return vec![];
            }
            *self.next.borrow_mut() += 1;
            vec![format!("c{}", self.next.borrow())]
        }
    }

    impl BoostEnv for FakeEnv {
        fn processes(&self) -> Vec<Proc> {
            self.procs.clone()
        }
        fn on_battery(&self) -> bool {
            self.battery
        }
        fn logical_cpus(&self) -> usize {
            4
        }
        fn memory(&self) -> Memory {
            self.mem.unwrap_or(Memory {
                available_pct: 60.0,
                commit_pct: 40.0,
            })
        }
        fn pause(&self, _ms: u64) {}
        fn set_priority(&self, p: ProcessRef, level: PriorityLevel, dry: bool) -> Result<Ids, Fail> {
            if self.deny.contains(&p.pid) {
                return Err(Fail::Denied);
            }
            Ok(self.id(format!("priority {} {level:?}", p.pid), dry))
        }
        fn opt_out_throttling(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail> {
            Ok(self.id(format!("no-throttle {}", p.pid), dry))
        }
        fn calm(&self, p: ProcessRef, dry: bool) -> Result<Ids, Fail> {
            if self.deny.contains(&p.pid) {
                return Err(Fail::Denied);
            }
            Ok(self.id(format!("calm {}", p.pid), dry))
        }
        fn power_mode(&self, _ac: bool) -> Option<String> {
            self.mode.clone()
        }
        fn set_power_mode(&self, ac: bool, guid: &str, dry: bool) -> Result<Ids, String> {
            if self.fail_power {
                return Err("injected".into());
            }
            Ok(self.id(format!("mode {ac} {guid}"), dry))
        }
        fn set_performance_plan(&self, dry: bool) -> Result<Ids, String> {
            if self.fail_power {
                return Err("injected".into());
            }
            Ok(self.id("plan".into(), dry))
        }
        fn clean_memory(&self, methods: &[RamMethod], _a: &[String], skip: &[String], dry: bool) -> Result<(Ids, i64), String> {
            Ok((self.id(format!("ram skip={skip:?} methods={methods:?}"), dry), 512))
        }
        fn kept(&self) -> Vec<String> {
            self.keep.clone()
        }
        fn pause_network(&self, exes: &[String], dry: bool) -> crate::services::Paused {
            let mut p = crate::services::Paused::default();
            for x in exes {
                if self.procs.iter().any(|q| q.name.eq_ignore_ascii_case(x)) {
                    p.paused.push(x.clone());
                    p.ids.extend(self.id(format!("block {x}"), dry));
                } else {
                    p.idle += 1;
                }
            }
            p
        }
        fn wifi_game_mode(&self, dry: bool) -> Result<WifiOutcome, String> {
            match &self.wifi {
                None => Ok(WifiOutcome {
                    no_wifi: true,
                    ..Default::default()
                }),
                Some(now) => {
                    let mut o = WifiOutcome::default();
                    for (setting, cur) in now {
                        let (want, label) = wifi_target(setting).unwrap();
                        if *cur != want {
                            o.ids.extend(self.id(format!("wifi {setting}={want}"), dry));
                            o.changed.push(label.into());
                        }
                    }
                    Ok(o)
                }
            }
        }
        fn pause_services(&self, names: &[String], dry: bool) -> crate::services::Paused {
            let mut p = crate::services::Paused::default();
            for n in names {
                if crate::services::entry_for(n).is_some() {
                    p.paused.push(n.clone());
                    p.ids.extend(self.id(format!("pause {n}"), dry));
                } else {
                    p.refused.push(n.clone());
                }
            }
            p
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeEnv;
    use super::*;

    fn proc(pid: u32, name: &str) -> Proc {
        Proc {
            r: ProcessRef { pid, create_time: 1 },
            name: name.into(),
            session_id: 1,
            cpu_100ns: 0,
        }
    }
    fn game() -> Option<ProcessRef> {
        Some(ProcessRef { pid: 100, create_time: 1 })
    }
    fn profile() -> SessionProfile {
        SessionProfile {
            game_priority: PriorityLevel::AboveNormal,
            background: vec!["Helper.exe".into(), "MsMpEng.exe".into()],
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
    fn env() -> FakeEnv {
        FakeEnv {
            procs: vec![proc(100, "game.exe"), proc(200, "helper.exe"), proc(300, "MsMpEng.exe")],
            mode: Some(crate::power_mode::BALANCED.into()),
            ..Default::default()
        }
    }
    fn get<'a>(o: &'a Outcome, id: &str) -> &'a SessionStep {
        o.steps.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no step {id}"))
    }

    #[test]
    fn all_ten_steps_run_in_order() {
        let e = env();
        let p = profile();
        let o = Run::new(&e, &p, game(), false).all();
        let ids: Vec<&str> = o.steps.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "snapshot",
                "preflight",
                "cpu-game",
                "cpu-bg",
                "services",
                "network",
                "power",
                "ram",
                "watchdog",
                "summary"
            ]
        );
        assert_eq!(get(&o, "summary").status, StepStatus::Done);
    }

    #[test]
    fn dry_run_changes_nothing_and_journals_nothing() {
        let e = FakeEnv {
            mem: Some(Memory {
                available_pct: 10.0,
                commit_pct: 50.0,
            }),
            ..env()
        };
        let p = profile();
        let o = Run::new(&e, &p, game(), true).all();
        assert!(o.entries.is_empty());
        assert!(e.calls.borrow().iter().all(|c| c.starts_with("dry ")), "{:?}", e.calls.borrow());
        assert!(get(&o, "summary").detail.as_ref().unwrap().starts_with("Dry run"));
        assert_eq!(get(&o, "watchdog").status, StepStatus::Skipped);
    }

    #[test]
    fn game_gets_above_normal_and_no_throttling() {
        let e = env();
        let p = profile();
        let o = Run::new(&e, &p, game(), false).all();
        assert_eq!(get(&o, "cpu-game").status, StepStatus::Done);
        let calls = e.calls.borrow();
        assert!(calls.contains(&"priority 100 AboveNormal".to_string()));
        assert!(calls.contains(&"no-throttle 100".to_string()));
    }

    #[test]
    fn high_only_when_the_profile_says_so_and_never_realtime() {
        for (asked, got) in [
            (PriorityLevel::High, "High"),
            (PriorityLevel::Normal, "AboveNormal"),
            (PriorityLevel::BelowNormal, "AboveNormal"),
        ] {
            let e = env();
            let p = SessionProfile {
                game_priority: asked,
                ..profile()
            };
            Run::new(&e, &p, game(), false).prioritize(Some("game.exe"));
            assert!(e.calls.borrow().contains(&format!("priority 100 {got}")), "{asked:?}");
        }
    }

    /// The "access denied" path: anti-cheat-protected games are skipped, not failed.
    #[test]
    fn access_denied_is_a_normal_skip() {
        let e = FakeEnv { deny: vec![100], ..env() };
        let p = profile();
        let o = Run::new(&e, &p, game(), false).all();
        let s = get(&o, "cpu-game");
        assert_eq!(s.status, StepStatus::Skipped);
        assert_eq!(s.detail.as_deref(), Some("Protected by anti-cheat — skipped (this is normal)"));
        // The other steps still ran.
        assert_eq!(get(&o, "cpu-bg").status, StepStatus::Done);
        assert_eq!(get(&o, "summary").status, StepStatus::Done);
    }

    #[test]
    fn denied_error_codes_map_to_denied() {
        let e = ActionError {
            code: ErrorCode::ProtectedProcess,
            message: "x".into(),
        };
        assert_eq!(Fail::from(e), Fail::Denied);
        let e = ActionError {
            code: ErrorCode::Internal,
            message: "Access is denied. (0x80070005)".into(),
        };
        assert_eq!(Fail::from(e), Fail::Denied);
    }

    #[test]
    fn no_game_is_a_general_tune_up() {
        let e = env();
        let p = profile();
        let o = Run::new(&e, &p, None, false).all();
        assert_eq!(get(&o, "cpu-game").status, StepStatus::Skipped);
        assert!(get(&o, "watchdog").detail.as_ref().unwrap().contains("end the session"));
    }

    /// Voice chat (Discord) is in a protected category: never calmed even when listed.
    #[test]
    fn listed_but_protected_apps_are_left_alone() {
        let e = FakeEnv {
            procs: vec![proc(100, "game.exe"), proc(600, "Discord.exe")],
            ..env()
        };
        let p = SessionProfile {
            background: vec!["discord.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.calm_background(&e.processes(), Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
        assert!(e.calls.borrow().is_empty());
    }

    /// Calming lowers only: Low stays Low (a boost once raised Edge tabs from Low to Below normal).
    #[test]
    fn calming_never_raises_a_priority() {
        use PriorityLevel::*;
        assert!(!lowers(Idle, BelowNormal), "Low must stay Low");
        assert!(!lowers(BelowNormal, BelowNormal));
        assert!(lowers(Normal, BelowNormal));
        assert!(lowers(AboveNormal, BelowNormal));
        assert!(lowers(High, BelowNormal));
    }

    /// The app that started the session is never calmed, even when its exe is on the list.
    #[test]
    fn the_owner_app_is_never_calmed() {
        let e = FakeEnv {
            procs: vec![proc(100, "game.exe"), proc(700, "Helper.exe"), proc(701, "Helper.exe")],
            ..env()
        };
        let p = SessionProfile {
            background: vec!["helper.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false).owner(700);
        r.calm_background(&e.processes(), Some("game.exe"));
        let calls = e.calls.borrow();
        assert!(calls.iter().any(|c| c.contains("701")), "{calls:?}");
        assert!(!calls.iter().any(|c| c.contains("700")), "{calls:?}");
    }

    /// Keep untouched (3.3, 8.5): the profile's list and the Core's stored list both win over
    /// the calm list, and kept apps are added to the RAM cleaner's allow list.
    #[test]
    fn kept_apps_are_never_calmed_or_trimmed() {
        let e = FakeEnv {
            procs: vec![
                proc(100, "game.exe"),
                proc(200, "helper.exe"),
                proc(201, "OBS64.exe"),
                proc(202, "Spotify.exe"),
            ],
            keep: vec!["spotify.exe".into()],
            mem: Some(Memory {
                available_pct: 4.0,
                commit_pct: 50.0,
            }),
            ..env()
        };
        let p = SessionProfile {
            background: vec!["helper.exe".into(), "obs64.exe".into(), "spotify.exe".into()],
            keep: vec!["OBS64.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.calm_background(&e.processes(), Some("game.exe"));
        let calls: Vec<String> = e.calls.borrow().iter().filter(|c| c.starts_with("calm")).cloned().collect();
        assert_eq!(calls, ["calm 200"]);
        // The allow list handed to the cleaner holds both kept apps.
        let mut r = Run::new(&e, &p, game(), false);
        r.memory(Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Done);
        assert_eq!(r.keep(), ["obs64.exe", "spotify.exe"]);
    }

    #[test]
    fn services_step_pauses_only_curated_services() {
        let e = env();
        let none = profile();
        let mut r = Run::new(&e, &none, game(), false);
        r.services();
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);

        let p = SessionProfile {
            pause_services: vec!["WSearch".into(), "wuauserv".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.services();
        let s = &r.out.steps[0];
        assert_eq!(s.status, StepStatus::Done);
        let d = s.detail.as_deref().unwrap();
        assert!(d.contains("Paused WSearch") && d.contains("left alone: wuauserv"), "{d}");
        assert_eq!(r.out.entries.len(), 1);
        assert!(!e.calls.borrow().iter().any(|c| c.contains("wuauserv")));
    }

    #[test]
    fn background_never_touches_protected_services_or_the_game() {
        let mut e = env();
        e.procs.push(Proc {
            session_id: 0,
            ..proc(400, "helper.exe")
        });
        e.procs.push(proc(500, "game.exe"));
        let p = SessionProfile {
            background: vec!["helper.exe".into(), "msmpeng.exe".into(), "game.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        let ps = e.processes();
        r.calm_background(&ps, Some("game.exe"));
        let calls = e.calls.borrow();
        assert_eq!(
            calls.iter().filter(|c| c.starts_with("calm")).cloned().collect::<Vec<_>>(),
            ["calm 200"]
        );
        assert!(r.out.steps[0].detail.as_ref().unwrap().contains("1 apps calmed"));
        assert!(r.out.steps[0].detail.as_ref().unwrap().contains("(measured)"));
    }

    #[test]
    fn background_reports_refusals_and_missing_apps() {
        let e = FakeEnv { deny: vec![200], ..env() };
        let p = SessionProfile {
            background: vec!["helper.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.calm_background(&e.processes(), Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Failed);
        assert!(r.out.steps[0].detail.as_ref().unwrap().contains("1 refused"));

        let p = SessionProfile {
            background: vec!["notrunning.exe".into()],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.calm_background(&e.processes(), None);
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
    }

    #[test]
    fn services_and_network_explain_why_they_skip() {
        let e = env();
        let p = profile();
        let mut r = Run::new(&e, &p, game(), false);
        r.services();
        r.network(Some("game.exe"));
        assert!(r.out.steps.iter().all(|s| s.status == StepStatus::Skipped && s.detail.is_some()));
    }

    #[test]
    fn pause_during_play_never_touches_the_game_launchers_voice_or_anti_cheat() {
        let mut e = env();
        for n in ["OneDrive.exe", "steam.exe", "Discord.exe", "vgc.exe", "chrome.exe"] {
            e.procs.push(proc(600, n));
        }
        e.keep = vec!["chrome.exe".into()];
        let p = SessionProfile {
            pause_network: [
                "OneDrive.exe",
                "game.exe",
                "steam.exe",
                "Discord.exe",
                "vgc.exe",
                "svchost.exe",
                "chrome.exe",
                "gone.exe",
            ]
            .map(String::from)
            .to_vec(),
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.network(Some("game.exe"));
        let s = &r.out.steps[0];
        assert_eq!(s.status, StepStatus::Done);
        let d = s.detail.as_deref().unwrap();
        assert!(d.contains("Paused internet for OneDrive.exe"), "{d}");
        assert!(d.contains("1 not running"), "{d}");
        for x in [
            "game.exe (it's the game",
            "steam.exe (launchers",
            "Discord.exe (voice",
            "vgc.exe (anti-cheat",
            "svchost.exe (Windows",
            "chrome.exe (on your keep",
        ] {
            assert!(d.contains(x), "{x} in {d}");
        }
        let calls = e.calls.borrow();
        assert_eq!(
            calls.iter().filter(|c| c.starts_with("block")).cloned().collect::<Vec<_>>(),
            ["block OneDrive.exe"]
        );
        assert_eq!(r.out.entries.len(), 1);
    }

    #[test]
    fn wifi_game_mode_changes_only_what_differs_and_says_experimental() {
        let e = FakeEnv {
            wifi: Some(vec![("backgroundScan".into(), true), ("mediaStreaming".into(), true)]),
            ..env()
        };
        let p = SessionProfile {
            wifi_game_mode: true,
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.network(Some("game.exe"));
        let s = &r.out.steps[0];
        assert_eq!(s.status, StepStatus::Done);
        let d = s.detail.as_deref().unwrap();
        assert!(
            d.contains("Experimental") && d.contains("background scanning off") && !d.contains("media streaming"),
            "{d}"
        );
        assert_eq!(*e.calls.borrow(), ["wifi backgroundScan=false"]);

        let none = FakeEnv { wifi: None, ..env() };
        let mut r = Run::new(&none, &p, game(), true);
        r.network(None);
        assert!(r.out.steps[0].detail.as_deref().unwrap().contains("no Wi-Fi connection"));
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
    }

    #[test]
    fn power_uses_the_windows_11_mode_and_falls_back_to_the_plan() {
        let p = profile();
        let e = env();
        let mut r = Run::new(&e, &p, game(), false);
        r.power();
        assert!(e.calls.borrow()[0].starts_with(&format!("mode true {}", crate::power_mode::BEST_PERFORMANCE)));
        assert!(r.out.steps[0].detail.as_ref().unwrap().contains("Balanced → Best performance"));

        let e = FakeEnv { mode: None, ..env() };
        let mut r = Run::new(&e, &p, game(), false);
        r.power();
        assert_eq!(e.calls.borrow().as_slice(), ["plan"]);

        let e = FakeEnv {
            mode: Some(crate::power_mode::BEST_PERFORMANCE.into()),
            ..env()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.power();
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
        assert!(e.calls.borrow().is_empty());
    }

    #[test]
    fn power_on_battery_follows_the_user_setting() {
        let e = FakeEnv { battery: true, ..env() };
        let p = profile();
        let mut r = Run::new(&e, &p, game(), false);
        r.power();
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
        assert!(e.calls.borrow().is_empty());

        let p = SessionProfile {
            power_on_battery: true,
            pause_services: vec![],
            keep: vec![],
            wifi_game_mode: false,
            pause_network: vec![],
            ..profile()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.power();
        assert!(e.calls.borrow()[0].starts_with("mode false "), "battery uses the DC mode");
    }

    /// A failing step rolls back only itself; the rest continue and the summary says so.
    #[test]
    fn a_failing_step_does_not_stop_the_others() {
        let e = FakeEnv { fail_power: true, ..env() };
        let p = profile();
        let o = Run::new(&e, &p, game(), false).all();
        assert_eq!(get(&o, "power").status, StepStatus::Failed);
        assert_eq!(get(&o, "cpu-bg").status, StepStatus::Done);
        assert_eq!(get(&o, "watchdog").status, StepStatus::Done);
        let s = get(&o, "summary");
        assert_eq!(s.status, StepStatus::Failed);
        assert!(s.detail.as_ref().unwrap().contains("1 failed (each undid itself)"));
    }

    #[test]
    fn memory_is_cleaned_only_under_pressure() {
        let p = profile();
        let e = env();
        let mut r = Run::new(&e, &p, game(), false);
        r.memory(Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Skipped);
        assert!(r.out.steps[0].detail.as_ref().unwrap().contains("memory is healthy"));
        assert!(e.calls.borrow().is_empty());

        let e = FakeEnv {
            mem: Some(Memory {
                available_pct: 50.0,
                commit_pct: 90.0,
            }),
            ..env()
        };
        let mut r = Run::new(&e, &p, game(), false);
        r.memory(Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Done);
        assert_eq!(r.out.freed_mb, 512);
        assert!(e.calls.borrow()[0].contains("game.exe"), "the game is never trimmed");
        assert!(!e.calls.borrow()[0].contains("PurgeStandby"), "no standby purge unless Critical");

        // "Always": gentle methods even when healthy, never the standby list.
        let p = SessionProfile {
            clean_memory_always: true,
            ..profile()
        };
        let e = env();
        let mut r = Run::new(&e, &p, game(), false);
        r.memory(Some("game.exe"));
        assert_eq!(r.out.steps[0].status, StepStatus::Done);
        let call = e.calls.borrow()[0].clone();
        assert!(call.contains("TrimWorkingSets") && !call.contains("Purge"), "{call}");
    }

    #[test]
    fn memory_levels_follow_the_step_8_thresholds() {
        let m = |a: f64, c: f64| Memory {
            available_pct: a,
            commit_pct: c,
        };
        // A machine at 20% available is healthy now (Windows' cache is doing its job).
        assert_eq!(m(20.0, 60.0).level(), MemoryLevel::Healthy);
        assert!(m(20.0, 60.0).smart_methods().is_empty(), "never acts on healthy memory");
        assert_eq!(m(9.9, 60.0).level(), MemoryLevel::Pressure);
        assert_eq!(m(50.0, 90.0).level(), MemoryLevel::Pressure);
        assert_eq!(m(4.9, 60.0).level(), MemoryLevel::Critical);
        assert_eq!(m(50.0, 95.0).level(), MemoryLevel::Critical);
        let p = m(8.0, 60.0).smart_methods();
        assert!(!p.contains(&RamMethod::PurgeStandby) && !p.contains(&RamMethod::PurgeLowPriorityStandby));
        let c = m(3.0, 60.0).smart_methods();
        let low = c.iter().position(|x| *x == RamMethod::PurgeLowPriorityStandby).unwrap();
        let full = c.iter().position(|x| *x == RamMethod::PurgeStandby).unwrap();
        assert!(low < full, "low-priority standby first");
    }

    #[test]
    fn preflight_detects_kernel_anticheat_and_other_boosters() {
        let e = FakeEnv {
            procs: vec![proc(1, "vgc.exe"), proc(2, "RazerCortex.exe")],
            ..env()
        };
        let p = profile();
        let mut r = Run::new(&e, &p, None, false);
        r.preflight(&e.processes());
        let d = r.out.steps[0].detail.clone().unwrap();
        assert!(r.out.strict, "{d}");
        assert!(d.contains("strict policy"), "{d}");
        assert!(d.contains("Razer Cortex"), "{d}");
        assert!(d.contains("plugged in"), "{d}");
    }

    #[test]
    fn every_step_explains_itself() {
        let e = env();
        let p = profile();
        for dry in [false, true] {
            let o = Run::new(&e, &p, game(), dry).all();
            for s in &o.steps {
                assert!(s.detail.as_deref().is_some_and(|d| !d.is_empty()), "{} has no detail", s.id);
            }
        }
    }
}
