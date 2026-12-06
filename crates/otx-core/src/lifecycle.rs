//! Session lifecycle (MASTER_PROMPT Step 1.5).
//!
//! Session-scoped changes are reverted when the session ends (session.rs), and here: at user
//! sign-out, at shutdown (`SERVICE_CONTROL_PRESHUTDOWN`), when the service stops, and when the
//! PC resumes with no active session. Resume covers sleep, hibernation and Fast Startup, where
//! Windows never restarts the Core and so start-up recovery would not run. Start-up recovery
//! itself is `Journal::recover` in main.rs.

use crate::journal::SystemReverter;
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
    Nothing,
}

/// Pure decision table (tested below).
pub fn plan(ev: Event, session_active: bool) -> Plan {
    match ev {
        Event::Stop | Event::Preshutdown | Event::SignOut => Plan::RevertSessionChanges,
        // A game that is still running after resume keeps its session; its watchdog ends it.
        Event::Resume if session_active => Plan::Nothing,
        Event::Resume => Plan::RevertSessionChanges,
    }
}

/// Handles one event. Returns how many changes were reverted.
pub fn handle(state: &CoreState, ev: Event) -> u32 {
    let active = state.session.lock().unwrap_or_else(|p| p.into_inner()).is_some();
    match plan(ev, active) {
        Plan::Nothing => 0,
        Plan::RevertSessionChanges => {
            let ended = crate::session::end(state);
            let leftover = state
                .journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .recover(&SystemReverter { dry_run: state.dry_run })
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
    use otx_protocol::CoreMode;

    #[test]
    fn decision_table() {
        for active in [false, true] {
            assert_eq!(plan(Event::Stop, active), Plan::RevertSessionChanges);
            assert_eq!(plan(Event::Preshutdown, active), Plan::RevertSessionChanges);
            assert_eq!(plan(Event::SignOut, active), Plan::RevertSessionChanges);
        }
        assert_eq!(plan(Event::Resume, false), Plan::RevertSessionChanges);
        assert_eq!(plan(Event::Resume, true), Plan::Nothing);
    }

    fn state_with(entries: &[(&str, ChangeScope)], session: bool) -> (CoreState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut j = Journal::open(dir.path()).unwrap();
        for (id, scope) in entries {
            j.record(Entry {
                id: (*id).into(),
                created_unix: 0,
                title: (*id).into(),
                detail: String::new(),
                scope: *scope,
                revert: RevertOp::Marker { note: (*id).into() },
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
            });
        }
        (st, dir)
    }

    fn ids(st: &CoreState) -> Vec<String> {
        st.journal.lock().unwrap().entries().iter().map(|e| e.id.clone()).collect()
    }

    /// Every path reverts session changes and keeps tweaks, repairs and user choices.
    #[test]
    fn every_lifecycle_path_reverts_session_changes_only() {
        let all = [
            ("s1", ChangeScope::Session),
            ("p1", ChangeScope::Persistent),
            ("s2", ChangeScope::Session),
            ("r1", ChangeScope::Repair),
            ("u1", ChangeScope::UserChoice),
        ];
        for ev in [Event::Stop, Event::Preshutdown, Event::SignOut, Event::Resume] {
            let (st, _d) = state_with(&all, false);
            assert_eq!(handle(&st, ev), 2, "{ev:?}");
            assert_eq!(ids(&st), vec!["p1", "r1", "u1"], "{ev:?}");
            assert!(st.session.lock().unwrap().is_none());
        }
        // Active session: sign-out and shutdown end it; resume leaves it alone.
        let (st, _d) = state_with(&all, true);
        assert_eq!(handle(&st, Event::Resume), 0);
        assert_eq!(ids(&st).len(), 5);
        assert!(st.session.lock().unwrap().is_some());
        assert_eq!(handle(&st, Event::SignOut), 2);
        assert!(st.session.lock().unwrap().is_none());
        assert_eq!(ids(&st), vec!["p1", "r1", "u1"]);
    }

    /// Crash, reboot or Fast Startup: the next start reverts what was left (main.rs path).
    #[test]
    fn start_up_recovery_after_a_crash() {
        let (st, dir) = state_with(&[("s1", ChangeScope::Session), ("p1", ChangeScope::Persistent)], true);
        drop(st); // the Core dies without ending the session
        let mut j = Journal::open(dir.path()).unwrap();
        assert_eq!(j.recover(&SystemReverter { dry_run: false }).unwrap(), 1);
        assert_eq!(j.entries().len(), 1);
    }
}
