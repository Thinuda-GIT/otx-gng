//! Request handlers for privileged actions and the change journal.

use crate::process::{self, ActionError};
use crate::server::random_hex;
use crate::state::CoreState;
use otx_protocol::{ActionResult, ChangeEntry, ErrorCode, PriorityLevel, ProcessRef, Response};

fn guard(state: &CoreState) -> Result<(), ActionError> {
    if state.safe_mode {
        return Err(ActionError {
            code: ErrorCode::SafeMode,
            message: "Safe Mode is on, so the Core makes no changes.".into(),
        });
    }
    Ok(())
}

fn journal_err(e: std::io::Error) -> ActionError {
    ActionError {
        code: ErrorCode::Internal,
        message: format!("could not write the change journal: {e}"),
    }
}

pub fn set_priority(state: &CoreState, target: ProcessRef, level: PriorityLevel, dry_run: bool) -> Result<Response, ActionError> {
    guard(state)?;
    let t = process::open(target, process::RIGHTS_SET)?;
    crate::keep::check(state, &t.exe)?;
    let previous = process::current_priority(&t).unwrap_or(PriorityLevel::Normal);
    let desc = format!(
        "{}: priority {} → {}",
        t.exe,
        otx_monitor::priority_class_name(previous),
        otx_monitor::priority_class_name(level)
    );
    if dry_run || state.dry_run {
        return Ok(Response::Action(ActionResult {
            dry_run: true,
            changes: vec![desc],
            change_id: None,
        }));
    }
    let id = random_hex(8);
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    j.record(process::priority_entry(id.clone(), target, &t.exe, previous, level))
        .map_err(journal_err)?;
    if let Err(e) = process::set_priority(&t, level) {
        let _ = j.forget(&id);
        return Err(e);
    }
    tracing::info!(%desc, "applied");
    Ok(Response::Action(ActionResult {
        dry_run: false,
        changes: vec![desc],
        change_id: Some(id),
    }))
}

pub fn set_efficiency(state: &CoreState, target: ProcessRef, on: bool, dry_run: bool) -> Result<Response, ActionError> {
    let masks = process::efficiency_masks(on);
    set_throttling(
        state,
        target,
        masks,
        &format!("efficiency mode {}", if on { "on" } else { "off" }),
        dry_run,
    )
}

/// Boost step 3: keep the game at full speed even when Windows would throttle it.
pub fn opt_out_throttling(state: &CoreState, target: ProcessRef, dry_run: bool) -> Result<Response, ActionError> {
    set_throttling(state, target, process::opt_out_masks(), "power throttling off", dry_run)
}

fn set_throttling(state: &CoreState, target: ProcessRef, masks: (u32, u32), what: &str, dry_run: bool) -> Result<Response, ActionError> {
    guard(state)?;
    let t = process::open(target, process::RIGHTS_SET)?;
    crate::keep::check(state, &t.exe)?;
    let previous = process::throttling(&t).unwrap_or((0, 0));
    let desc = format!("{}: {what}", t.exe);
    if dry_run || state.dry_run {
        return Ok(Response::Action(ActionResult {
            dry_run: true,
            changes: vec![desc],
            change_id: None,
        }));
    }
    let id = random_hex(8);
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    let mut entry = process::efficiency_entry(id.clone(), target, &t.exe, masks.1 != 0, previous);
    entry.title = desc.clone();
    j.record(entry).map_err(journal_err)?;
    if let Err(e) = process::set_throttling(&t, masks.0, masks.1) {
        let _ = j.forget(&id);
        return Err(e);
    }
    tracing::info!(%desc, "applied");
    Ok(Response::Action(ActionResult {
        dry_run: false,
        changes: vec![desc],
        change_id: Some(id),
    }))
}

pub fn end_process(state: &CoreState, target: ProcessRef, dry_run: bool) -> Result<Response, ActionError> {
    guard(state)?;
    let t = process::open(target, process::RIGHTS_END)?;
    crate::keep::check(state, &t.exe)?;
    let desc = format!("{} (PID {}) ended", t.exe, target.pid);
    if dry_run || state.dry_run {
        return Ok(Response::Action(ActionResult {
            dry_run: true,
            changes: vec![desc],
            change_id: None,
        }));
    }
    process::terminate(&t)?;
    tracing::info!(%desc, "applied (not reversible)");
    Ok(Response::Action(ActionResult {
        dry_run: false,
        changes: vec![desc],
        change_id: None,
    }))
}

pub fn list_changes(state: &CoreState) -> Response {
    let j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    Response::Changes(
        j.entries()
            .iter()
            .rev()
            .map(|e| ChangeEntry {
                id: e.id.clone(),
                created_unix: e.created_unix,
                title: e.title.clone(),
                detail: e.detail.clone(),
                temporary: e.is_session(),
            })
            .collect(),
    )
}

pub fn revert(state: &CoreState, id: Option<&str>) -> Result<Response, ActionError> {
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    let titles: Vec<String> = j
        .entries()
        .iter()
        .filter(|e| id.map_or(e.scope.reverted_by_default(), |i| e.id == i))
        .map(|e| e.title.clone())
        .collect();
    if id.is_some() && titles.is_empty() {
        return Err(ActionError {
            code: ErrorCode::Validation,
            message: "That change is no longer in the journal.".into(),
        });
    }
    let r = state.reverter();
    // "Revert everything" keeps repairs and user choices (they are reverted one by one, by choice).
    let pick = |e: &crate::journal::Entry| id.map_or(e.scope.reverted_by_default(), |i| e.id == i);
    let (ok, failed) = j.revert_where(&r, pick).map_err(journal_err)?;
    if failed > 0 {
        return Err(ActionError {
            code: ErrorCode::Internal,
            message: format!("{ok} reverted, {failed} could not be reverted (kept for retry; see the Core log)."),
        });
    }
    Ok(Response::Action(ActionResult {
        dry_run: state.dry_run,
        changes: titles.into_iter().map(|t| format!("Reverted: {t}")).collect(),
        change_id: None,
    }))
}
