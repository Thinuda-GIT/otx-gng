//! Game Mode sessions. Every step is temporary and journaled; the session ends (and everything
//! is reverted) when the UI asks, when the game process exits (Core watchdog, independent of the
//! app), or at the next Core start after a crash or reboot (journal recovery). A session started
//! without a game is owned by the app process that asked for it and reverts when that app exits,
//! so background apps are never left throttled after OTX.GNG is closed.
//!
//! The watchdog polls the process list every 2 s instead of holding a handle to the game, so the
//! game process is never opened just to wait on it.

use crate::process::ActionError;
use crate::state::CoreState;
use otx_protocol::{ErrorCode, PriorityLevel, ProcessRef, Response, SessionProfile, SessionReport, SessionStep, StepStatus};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Active {
    pub entries: Vec<String>,
    pub generation: u64,
    /// Program name of the boosted game (Traffic Shaper safeguards).
    pub game_exe: Option<String>,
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

pub fn start(
    state: &Arc<CoreState>,
    game: Option<ProcessRef>,
    profile: &SessionProfile,
    dry_run: bool,
    owner_pid: u32,
) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(ActionError {
            code: ErrorCode::SafeMode,
            message: "Safe Mode is on, so the Core makes no changes.".into(),
        });
    }
    if profile.game_priority == PriorityLevel::Idle || profile.background.len() > 100 || profile.allow.len() > 200 {
        return Err(ActionError {
            code: ErrorCode::Validation,
            message: "invalid session profile".into(),
        });
    }
    let dry = dry_run || state.dry_run;
    if !dry {
        end_inner(state, false); // one session at a time; the new one re-applies Focus rules
    }
    if let Some(g) = game {
        let alive = otx_monitor::nt::processes()
            .map(|ps| ps.iter().any(|p| p.pid == g.pid && p.create_time == g.create_time))
            .unwrap_or(false);
        if !alive {
            return Err(ActionError {
                code: ErrorCode::Validation,
                message: "The game is no longer running.".into(),
            });
        }
    }

    // Boost 2.0: the ten journaled steps (pipeline.rs).
    let env = crate::pipeline::CoreEnv { state: state.as_ref() };
    let out = crate::pipeline::Run::new(&env, profile, game, dry).owner(owner_pid).all();
    let (steps, entries, freed) = (out.steps, out.entries, out.freed_mb);
    let game_exe = game.and_then(|g| {
        otx_monitor::nt::processes()
            .ok()?
            .into_iter()
            .find(|p| p.pid == g.pid && p.create_time == g.create_time)
            .map(|p| p.name)
    });

    if !dry {
        let changes = entries.len();
        let generation = {
            let mut s = state.session.lock().unwrap_or_else(|p| p.into_inner());
            let generation = s.as_ref().map(|a| a.generation + 1).unwrap_or(1);
            *s = Some(Active {
                entries,
                generation,
                game_exe,
            });
            generation
        };
        crate::shaper::reapply(state);
        match game {
            Some(g) => {
                tracing::info!(pid = g.pid, changes, "session started for a game");
                spawn_watchdog(state.clone(), g, generation, "game exited");
            }
            None => {
                tracing::info!(owner = owner_pid, changes, "session started without a game");
                match otx_monitor::nt::processes()
                    .ok()
                    .and_then(|ps| ps.into_iter().find(|p| p.pid == owner_pid))
                {
                    Some(p) => spawn_watchdog(
                        state.clone(),
                        ProcessRef {
                            pid: p.pid,
                            create_time: p.create_time,
                        },
                        generation,
                        "OTX.GNG app exited",
                    ),
                    None => tracing::warn!(
                        owner = owner_pid,
                        "owner app not found; session ends only from Home or at the next Core start"
                    ),
                }
            }
        }
    }
    Ok(Response::Session(SessionReport {
        dry_run: dry,
        steps,
        freed_mb: freed,
        active: !dry,
    }))
}

/// Reverts everything the current session changed. Returns how many changes were reverted.
pub fn end(state: &CoreState) -> u32 {
    end_inner(state, true)
}

/// `reapply`: put Focus mode rules back for the game that just closed. Off while a session restarts,
/// so the game's rules never come back for a moment between the two sessions.
pub fn end_inner(state: &CoreState, reapply: bool) -> u32 {
    let Some(active) = state.session.lock().unwrap_or_else(|p| p.into_inner()).take() else {
        return 0;
    };
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    let (ok, failed) = j
        .revert_where(&state.reverter(), |e| active.entries.contains(&e.id))
        .unwrap_or((0, 0));
    if failed > 0 {
        tracing::warn!(failed, "some session changes could not be reverted; kept for retry");
    }
    tracing::info!(reverted = ok, "session ended");
    drop(j);
    if reapply {
        crate::shaper::reapply(state);
    }
    ok
}

/// Polls (no handle) until `watched` exits, then ends the session if it is still the same one.
fn spawn_watchdog(state: Arc<CoreState>, watched: ProcessRef, generation: u64, why: &'static str) {
    std::thread::spawn(move || loop {
        otx_monitor::sampling::below_normal_priority();
        std::thread::sleep(otx_monitor::sampling::rates(otx_monitor::sampling::Load::Session).others);
        let current = state
            .session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .map(|a| a.generation);
        if current != Some(generation) {
            return; // ended or replaced by a newer session
        }
        let t = std::time::Instant::now();
        let alive = otx_monitor::nt::snapshot(otx_monitor::nt::SHARED_MAX_AGE)
            .map(|ps| ps.iter().any(|p| p.pid == watched.pid && p.create_time == watched.create_time))
            .unwrap_or(true);
        crate::selfmetrics::record_sample(t);
        if !alive {
            tracing::info!(pid = watched.pid, why, "reverting the session");
            end(&state);
            return;
        }
    });
}

pub fn handle_end(state: &CoreState) -> Response {
    let n = end(state);
    Response::Session(SessionReport {
        dry_run: false,
        steps: vec![step("revert", "Session ended", StepStatus::Done, format!("{n} changes reverted"))],
        freed_mb: 0,
        active: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Journal;
    use otx_protocol::CoreMode;
    use std::os::windows::process::CommandExt;

    fn state() -> (Arc<CoreState>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::open(dir.path()).unwrap();
        (
            Arc::new(CoreState::new(
                CoreMode::Console,
                true,
                false,
                false,
                false,
                std::path::PathBuf::new(),
                dir.path().into(),
                0,
                j,
            )),
            dir,
        )
    }

    #[test]
    fn session_on_a_throwaway_game_reverts_when_it_exits() {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut game = std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let p = otx_monitor::nt::processes()
            .unwrap()
            .into_iter()
            .find(|p| p.pid == game.id())
            .unwrap();
        let g = ProcessRef {
            pid: p.pid,
            create_time: p.create_time,
        };
        let (st, _d) = state();
        // Power plan and RAM off: the test must not change this PC's power plan or trim real apps.
        let profile = SessionProfile {
            game_priority: PriorityLevel::AboveNormal,
            background: vec![],
            clean_memory: false,
            clean_memory_always: false,
            allow: vec![],
            high_performance_power: false,
            power_on_battery: false,
            pause_services: vec![],
            keep: vec![],
            wifi_game_mode: false,
            pause_network: vec![],
        };
        let Response::Session(r) = start(&st, Some(g), &profile, false, std::process::id())
            .map_err(|e| e.message)
            .unwrap()
        else {
            panic!()
        };
        assert!(r.active);
        assert_eq!(r.steps.iter().find(|s| s.id == "cpu-game").unwrap().status, StepStatus::Done);
        let t = crate::process::open(g, crate::process::RIGHTS_SET).unwrap();
        assert_eq!(crate::process::current_priority(&t), Some(PriorityLevel::AboveNormal));
        // Priority and the power-throttling opt-out.
        assert_eq!(st.journal.lock().unwrap().entries().len(), 2);

        game.kill().unwrap();
        let _ = game.wait();
        drop(t);
        // The watchdog notices within ~2 s and reverts; the journal empties.
        for _ in 0..30 {
            if st.session.lock().unwrap().is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(st.session.lock().unwrap().is_none(), "watchdog did not end the session");
        assert!(st.journal.lock().unwrap().entries().is_empty(), "session changes were not reverted");
    }

    #[test]
    fn no_game_session_reverts_when_the_owner_app_exits() {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let spawn = || {
            std::process::Command::new("ping")
                .args(["-n", "60", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .unwrap()
        };
        // `owner` stands in for the OTX.GNG app; `bg` is a background app the session calms.
        let mut owner = spawn();
        let mut bg = spawn();
        let p = otx_monitor::nt::processes()
            .unwrap()
            .into_iter()
            .find(|p| p.pid == bg.id())
            .unwrap();
        let b = ProcessRef {
            pid: p.pid,
            create_time: p.create_time,
        };
        let (st, _d) = state();
        let profile = SessionProfile {
            game_priority: PriorityLevel::High,
            background: vec![p.name.clone()],
            clean_memory: false,
            clean_memory_always: false,
            allow: vec![],
            high_performance_power: false,
            power_on_battery: false,
            pause_services: vec![],
            keep: vec![],
            wifi_game_mode: false,
            pause_network: vec![],
        };
        let Response::Session(r) = start(&st, None, &profile, false, owner.id()).map_err(|e| e.message).unwrap() else {
            panic!()
        };
        assert!(r.active);
        assert_eq!(r.steps.iter().find(|s| s.id == "watchdog").unwrap().status, StepStatus::Done);
        let t = crate::process::open(b, crate::process::RIGHTS_SET).unwrap();
        assert_eq!(crate::process::current_priority(&t), Some(PriorityLevel::BelowNormal));

        owner.kill().unwrap();
        let _ = owner.wait();
        // `end` clears the session first and then reverts, so wait for the revert itself.
        // Up to 15 s: shared CI runners can be slow.
        for _ in 0..75 {
            if st.session.lock().unwrap().is_none() && crate::process::current_priority(&t) == Some(PriorityLevel::Normal) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert!(st.session.lock().unwrap().is_none(), "session outlived the app that started it");
        if crate::process::current_priority(&t) != Some(PriorityLevel::Normal) {
            // Say why before failing: what is still journaled (a failed revert is kept for retry),
            // and what reverting the priority by hand reports.
            for e in st.journal.lock().unwrap().entries() {
                eprintln!("still journaled: {} ({}) {:?}", e.title, e.detail, e.revert);
            }
            eprintln!("manual revert: {:?}", crate::process::revert_priority(b, PriorityLevel::Normal));
            eprintln!("priority after manual revert: {:?}", crate::process::current_priority(&t));
        }
        assert_eq!(
            crate::process::current_priority(&t),
            Some(PriorityLevel::Normal),
            "background app was left throttled"
        );
        drop(t);
        let _ = bg.kill();
        let _ = bg.wait();
    }

    #[test]
    fn dry_run_session_changes_nothing() {
        let (st, _d) = state();
        let profile = SessionProfile {
            game_priority: PriorityLevel::High,
            background: vec!["notepad.exe".into()],
            clean_memory: true,
            clean_memory_always: false,
            allow: vec![],
            high_performance_power: true,
            power_on_battery: false,
            pause_services: vec![],
            keep: vec![],
            wifi_game_mode: false,
            pause_network: vec![],
        };
        let Response::Session(r) = start(&st, None, &profile, true, std::process::id()).map_err(|e| e.message).unwrap() else {
            panic!()
        };
        assert!(r.dry_run && !r.active);
        assert!(st.journal.lock().unwrap().entries().is_empty());
        assert!(st.session.lock().unwrap().is_none());
    }
}
