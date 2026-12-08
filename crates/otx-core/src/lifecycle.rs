//! Session lifecycle (MASTER_PROMPT Step 1.5).
//!
//! Session-scoped changes are reverted when the Game Mode session ends (session.rs, its watchdog
//! sees the game exit), at shutdown (`SERVICE_CONTROL_PRESHUTDOWN`) and when the service stops.
//! Start-up recovery itself is `Journal::recover` in main.rs.
//!
//! Sign-out and resume (sleep, hibernation, Fast Startup) only drop process changes whose
//! processes have exited: nothing is left to undo for them. They never revert anything that is
//! still in effect, so a laptop waking from sleep keeps its Traffic Shaper rules (persistent
//! scope) and the priority changes the user made in Usage Monitor (Step 1 review finding).

use crate::state::CoreState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The service is stopping (update, uninstall, or an administrator).
    Stop,
    /// Windows is shutting down or restarting.
    Preshutdown,
    /// A user signed out.
    SignOut,
    /// The PC resumed from sleep or hibernation (including Fast Startup).
    Resume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// End the active session (if any) and revert every session-scope change.
    RevertSessionChanges,
    /// Drop session-scope process changes whose processes have exited; revert nothing.
    PruneExited,
}

/// Pure decision table (tested below).
pub fn plan(ev: Event) -> Plan {
    match ev {
        Event::Stop | Event::Preshutdown => Plan::RevertSessionChanges,
        // A running game keeps its session; the session watchdog ends it when the game exits.
        Event::SignOut | Event::Resume => Plan::PruneExited,
    }
}

/// Handles one event with the live process list. Returns how many entries were reverted or dropped.
pub fn handle(state: &CoreState, ev: Event) -> u32 {
    let alive: std::collections::HashSet<(u32, u64)> = otx_monitor::nt::processes()
        .map(|ps| ps.iter().map(|p| (p.pid, p.create_time)).collect())
        .unwrap_or_default();
    // If the snapshot failed, treat every process as alive: dropping nothing is the safe failure.
    let failed = alive.is_empty();
    handle_with(state, ev, &|t| failed || alive.contains(&(t.pid, t.create_time)))
}

pub fn handle_with(state: &CoreState, ev: Event, alive: &dyn Fn(&otx_protocol::ProcessRef) -> bool) -> u32 {
    match plan(ev) {
        Plan::PruneExited => {
            let n = state
                .journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .prune_exited(alive)
                .unwrap_or_else(|e| {
                    tracing::error!(error = %e, "could not save the journal while pruning");
                    0
                });
            tracing::info!(?ev, dropped = n, "lifecycle event");
            n
        }
        Plan::RevertSessionChanges => {
            let ended = crate::session::end(state);
            let leftover = state
                .journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .recover(&state.reverter())
                .unwrap_or_else(|e| {
                    tracing::error!(error = %e, "could not save the journal while reverting");
                    0
                });
            let n = ended + leftover;
            tracing::info!(?ev, reverted = n, "lifecycle event");
            n
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{ChangeScope, Entry, Journal, RevertOp};
    use otx_protocol::{CoreMode, ProcessRef};

    #[test]
    fn decision_table() {
        assert_eq!(plan(Event::Stop), Plan::RevertSessionChanges);
        assert_eq!(plan(Event::Preshutdown), Plan::RevertSessionChanges);
        assert_eq!(plan(Event::SignOut), Plan::PruneExited);
        assert_eq!(plan(Event::Resume), Plan::PruneExited);
    }

    fn proc(pid: u32) -> ProcessRef {
        ProcessRef { pid, create_time: 7 }
    }

    fn state_with(entries: Vec<(&str, ChangeScope, RevertOp)>, session: bool) -> (CoreState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut j = Journal::open(dir.path()).unwrap();
        for (id, scope, revert) in entries {
            j.record(Entry {
                id: id.into(),
                created_unix: 0,
                title: id.into(),
                detail: String::new(),
                scope,
                revert,
            })
            .unwrap();
        }
        let st = CoreState::new(
            CoreMode::Console,
            true,
            false,
            false,
            false,
            Default::default(),
            dir.path().into(),
            0,
            j,
        );
        if session {
            *st.session.lock().unwrap() = Some(crate::session::Active {
                entries: vec!["s1".into()],
                generation: 1,
                game_exe: None,
            });
        }
        (st, dir)
    }

    fn marker(id: &str) -> RevertOp {
        RevertOp::Marker { note: id.into() }
    }

    fn ids(st: &CoreState) -> Vec<String> {
        st.journal.lock().unwrap().entries().iter().map(|e| e.id.clone()).collect()
    }

    fn mixed() -> Vec<(&'static str, ChangeScope, RevertOp)> {
        vec![
            ("s1", ChangeScope::Session, marker("s1")),
            ("p1", ChangeScope::Persistent, marker("p1")),
            ("s2", ChangeScope::Session, marker("s2")),
            ("r1", ChangeScope::Repair, marker("r1")),
            ("u1", ChangeScope::UserChoice, marker("u1")),
        ]
    }

    /// Stop and shutdown revert session changes and keep tweaks, repairs and user choices.
    #[test]
    fn stop_and_shutdown_revert_session_changes_only() {
        for ev in [Event::Stop, Event::Preshutdown] {
            let (st, _d) = state_with(mixed(), true);
            assert_eq!(handle_with(&st, ev, &|_| true), 2, "{ev:?}");
            assert_eq!(ids(&st), vec!["p1", "r1", "u1"], "{ev:?}");
            assert!(st.session.lock().unwrap().is_none());
        }
    }

    /// Review finding: sleep and sign-out never undo what is still in effect. They only drop
    /// process changes whose processes are gone; a running game keeps its session.
    #[test]
    fn sign_out_and_resume_only_drop_changes_of_exited_processes() {
        let prio = |pid| RevertOp::ProcessPriority {
            target: proc(pid),
            level: otx_protocol::PriorityLevel::Normal,
        };
        for ev in [Event::SignOut, Event::Resume] {
            let mut entries = mixed();
            entries.push(("gone", ChangeScope::Session, prio(10)));
            entries.push(("running", ChangeScope::Session, prio(20)));
            entries.push((
                "mem",
                ChangeScope::Session,
                RevertOp::MemoryPriority {
                    targets: vec![(proc(10), 5), (proc(20), 5)],
                },
            ));
            entries.push((
                "rule",
                ChangeScope::Persistent,
                RevertOp::FirewallRule { name: "OTX.GNG: x".into() },
            ));
            let (st, _d) = state_with(entries, true);
            assert_eq!(handle_with(&st, ev, &|t| t.pid == 20), 1, "{ev:?}");
            assert_eq!(ids(&st), vec!["s1", "p1", "s2", "r1", "u1", "running", "mem", "rule"], "{ev:?}");
            assert!(st.session.lock().unwrap().is_some(), "the game session is left to its watchdog");
        }
    }

    /// Dry run never removes undo data (review finding).
    #[test]
    fn dry_run_recovery_keeps_the_journal() {
        let (st, dir) = state_with(mixed(), false);
        drop(st);
        let mut j = Journal::open(dir.path()).unwrap();
        assert_eq!(j.recover(&crate::journal::SystemReverter { dry_run: true }).unwrap(), 2);
        assert_eq!(j.entries().len(), 5);
    }

    /// Crash, reboot or Fast Startup: the next start reverts what was left (main.rs path).
    #[test]
    fn start_up_recovery_after_a_crash() {
        let (st, dir) = state_with(
            vec![
                ("s1", ChangeScope::Session, marker("s1")),
                ("p1", ChangeScope::Persistent, marker("p1")),
            ],
            true,
        );
        drop(st); // the Core dies without ending the session
        let mut j = Journal::open(dir.path()).unwrap();
        assert_eq!(j.recover(&crate::journal::SystemReverter { dry_run: false }).unwrap(), 1);
        assert_eq!(j.entries().len(), 1);
    }
}
