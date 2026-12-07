//! PC Boost handlers in the Core: machine-scope tweaks (with a System Restore point before the
//! first change of the day), RAM cleaning and DNS.

use crate::journal::{Entry, RevertOp};
use crate::platform::RestorePoint;
use crate::process::ActionError;
use crate::state::CoreState;
use otx_protocol::{ActionResult, ErrorCode, RamMethod, Response, TweakState, TweakStatus};
use otx_tweaks::{Scope, State};
use windows::Win32::System::Restore::{
    SRSetRestorePointW, BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW, STATEMGRSTATUS,
};

pub(crate) fn err(code: ErrorCode, m: impl Into<String>) -> ActionError {
    ActionError { code, message: m.into() }
}

/// Runs `f` against the platform's tweak system (Windows, or the fake in tests).
fn on_tweaks<T>(state: &CoreState, f: impl FnOnce(&dyn otx_tweaks::Sys) -> Result<T, String>) -> Result<T, String> {
    let mut f = Some(f);
    let mut out = None;
    state.platform.with_tweaks(&mut |sys| {
        out = Some((f.take().expect("called once"))(sys));
        Ok(())
    })?;
    out.expect("with_tweaks ran the closure")
}

fn state_of(s: State) -> TweakState {
    match s {
        State::Applied => TweakState::Applied,
        State::NotApplied => TweakState::NotApplied,
        State::Partial => TweakState::Partial,
        State::Unsupported => TweakState::Unsupported,
    }
}

pub fn list_tweaks(state: &CoreState) -> Response {
    let j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    Response::Tweaks(
        otx_tweaks::manifests()
            .into_iter()
            .filter(|m| m.scope == Scope::Machine)
            .map(|m| {
                let st = on_tweaks(state, |sys| Ok(otx_tweaks::check(&m, sys))).unwrap_or(otx_tweaks::Status {
                    state: State::Unsupported,
                    reason: Some("could not read this setting".into()),
                });
                let by_otx = j
                    .entries()
                    .iter()
                    .any(|e| matches!(&e.revert, RevertOp::Tweak { id, .. } if *id == m.id));
                TweakStatus {
                    id: m.id,
                    state: state_of(st.state),
                    reason: st.reason,
                    by_otx,
                }
            })
            .collect(),
    )
}

/// Asks System Restore for a restore point. Reports honestly when System Protection is off.
pub fn create_restore_point(description: &str) -> RestorePoint {
    let mut desc = [0u16; 256];
    for (i, c) in description.encode_utf16().take(255).enumerate() {
        desc[i] = c;
    }
    let mut info = RESTOREPOINTINFOW {
        dwEventType: BEGIN_SYSTEM_CHANGE,
        dwRestorePtType: MODIFY_SETTINGS,
        llSequenceNumber: 0,
        szDescription: desc,
    };
    let mut st = STATEMGRSTATUS::default();
    if !unsafe { SRSetRestorePointW(&info, &mut st) }.as_bool() {
        const ERROR_SERVICE_DISABLED: u32 = 1058;
        let code = { st.nStatus }.0;
        return if code == ERROR_SERVICE_DISABLED {
            RestorePoint::ProtectionOff
        } else {
            RestorePoint::Failed(format!("System Restore error {code}"))
        };
    }
    info.dwEventType = END_SYSTEM_CHANGE;
    info.llSequenceNumber = st.llSequenceNumber;
    let _ = unsafe { SRSetRestorePointW(&info, &mut st) };
    RestorePoint::Created
}

/// The user-facing line for a restore-point outcome (Step 1.10).
pub fn restore_point_message(r: &RestorePoint) -> String {
    const JOURNAL: &str = "OTX.GNG's own journal still records this change and can undo it.";
    match r {
        // SRSetRestorePointW also reports success when Windows skips the point because another
        // one was made in the last 24 hours, so OTX says "requested", never more (3.6).
        // https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointw
        RestorePoint::Created => format!(
            "System Restore point requested. Windows skips it if another restore point was made in the last 24 hours. {JOURNAL}"
        ),
        RestorePoint::ProtectionOff => format!(
            "No restore point: System Protection is off for the system drive. You can turn it on in System Properties › System Protection (your choice). {JOURNAL}"
        ),
        RestorePoint::TooSoon => format!(
            "No new restore point: OTX.GNG already requested one today, and Windows makes at most one every 24 hours. {JOURNAL}"
        ),
        RestorePoint::Failed(e) => format!("No restore point ({e}). {JOURNAL}"),
    }
}

/// One restore point per day at most (Windows itself also limits them to one per 24 h).
fn restore_point(state: &CoreState) -> String {
    let marker = state.data_dir.join("last-restore-point");
    let today = crate::process::now_unix() / 86_400;
    if std::fs::read_to_string(&marker).ok().and_then(|s| s.trim().parse::<u64>().ok()) == Some(today) {
        return restore_point_message(&RestorePoint::TooSoon);
    }
    let r = state.platform.restore_point("OTX.GNG: before changes");
    if r == RestorePoint::Created {
        let _ = std::fs::write(&marker, today.to_string());
    }
    restore_point_message(&r)
}

pub fn set_tweak(state: &CoreState, id: &str, on: bool, dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let m = otx_tweaks::find(id).ok_or_else(|| err(ErrorCode::NotAllowed, "unknown tweak"))?;
    if m.scope != Scope::Machine {
        return Err(err(ErrorCode::NotAllowed, "this tweak is applied by the app, not the Core"));
    }
    let dry = dry_run || state.dry_run;
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    if !on {
        // Revert only what OTX.GNG changed, from its snapshot.
        let Some(entry) = j
            .entries()
            .iter()
            .rev()
            .find(|e| matches!(&e.revert, RevertOp::Tweak { id: t, .. } if t == id))
            .cloned()
        else {
            return Err(err(
                ErrorCode::Validation,
                "OTX.GNG did not make this change, so there is no snapshot to restore. Windows or another app set it.",
            ));
        };
        if dry {
            return Ok(Response::Action(ActionResult {
                dry_run: true,
                changes: vec![format!("Would revert: {}", entry.title)],
                change_id: None,
            }));
        }
        let (ok, failed) = j
            .revert_where(&state.reverter(), |e| e.id == entry.id)
            .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
        if failed > 0 || ok == 0 {
            return Err(err(
                ErrorCode::Internal,
                "The revert did not complete; it is kept for retry (see the Core log).",
            ));
        }
        return Ok(Response::Action(ActionResult {
            dry_run: false,
            changes: vec![format!("Reverted: {}", m.title)],
            change_id: None,
        }));
    }

    apply_manifest(state, &m, &mut j, crate::journal::ChangeScope::Persistent, dry)
}

/// Snapshot, journal, then apply a tweak or repair manifest (shared by PC Boost and PC Checkup).
pub fn apply_manifest(
    state: &CoreState,
    m: &otx_tweaks::Manifest,
    j: &mut crate::journal::Journal,
    scope: crate::journal::ChangeScope,
    dry: bool,
) -> Result<Response, ActionError> {
    if dry {
        let a = on_tweaks(state, |sys| otx_tweaks::apply(m, sys, true)).map_err(|e| err(ErrorCode::Unsupported, e))?;
        return Ok(Response::Action(ActionResult {
            dry_run: true,
            changes: a.changes,
            change_id: None,
        }));
    }
    let note = restore_point(state);
    // Snapshot first (dry run), journal it, then apply for real.
    let snap = on_tweaks(state, |sys| otx_tweaks::apply(m, sys, true)).map_err(|e| err(ErrorCode::Unsupported, e))?;
    let entry_id = crate::server::random_hex(8);
    j.record(Entry {
        id: entry_id.clone(),
        created_unix: crate::process::now_unix(),
        title: m.title.clone(),
        detail: snap.changes.join("; "),
        scope,
        revert: RevertOp::Tweak {
            id: m.id.clone(),
            prev: snap.prev,
        },
    })
    .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
    match on_tweaks(state, |sys| otx_tweaks::apply(m, sys, false)) {
        Ok(a) => {
            let mut changes = a.changes;
            changes.push(note);
            if m.requires_reboot {
                changes.push("Takes effect after a restart".into());
            }
            tracing::info!(tweak = %m.id, "applied");
            Ok(Response::Action(ActionResult {
                dry_run: false,
                changes,
                change_id: Some(entry_id),
            }))
        }
        Err(e) => {
            let _ = j.forget(&entry_id);
            Err(err(ErrorCode::Internal, e))
        }
    }
}

pub fn clean_memory(
    state: &CoreState,
    methods: &[RamMethod],
    allow: &[String],
    skip: &[String],
    dry_run: bool,
) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let names_ok = |v: &[String]| {
        v.iter()
            .all(|n| n.len() < 128 && n.to_ascii_lowercase().ends_with(".exe") && !n.contains(['\\', '/', ':']))
    };
    if !names_ok(allow) || !names_ok(skip) || allow.len() > 200 || skip.len() > 20 {
        return Err(err(ErrorCode::Validation, "allow and skip lists must be plain exe names"));
    }
    // Apps the user keeps untouched are never trimmed.
    let mut allow = allow.to_vec();
    allow.extend(state.keep.lock().unwrap_or_else(|p| p.into_inner()).iter().cloned());
    let o = crate::ram::clean(methods, &allow, skip, dry_run || state.dry_run);
    tracing::info!(
        dry_run = o.report.dry_run,
        before_mb = o.report.available_before_mb,
        after_mb = o.report.available_after_mb,
        freed_mb = o.report.freed_mb,
        done = o.report.done.len(),
        skipped = o.report.skipped.len(),
        "memory cleaned"
    );
    if let Some(e) = o.journal {
        let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
        let _ = j.record(e);
    }
    Ok(Response::RamClean(o.report))
}

pub fn set_dns(state: &CoreState, servers: &[String], dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let (v4, v6) = crate::dns::split_servers(servers).map_err(|e| err(ErrorCode::Validation, e))?;
    let adapter = otx_sysinfo::primary_adapter_guid().ok_or_else(|| err(ErrorCode::Unsupported, "no connected network adapter"))?;
    let prev4 = state
        .platform
        .dns_get(&adapter, false)
        .map_err(|e| err(ErrorCode::Unsupported, e))?;
    let prev6 = state.platform.dns_get(&adapter, true).unwrap_or_default();
    let (new4, new6) = (v4.join(","), v6.join(","));
    let show = |s: &str| if s.is_empty() { "automatic".to_string() } else { s.to_string() };
    let mut changes = vec![format!("IPv4 DNS: {} → {}", show(&prev4), show(&new4))];
    if !v6.is_empty() || !prev6.is_empty() {
        changes.push(format!("IPv6 DNS: {} → {}", show(&prev6), show(&new6)));
    }
    if dry_run || state.dry_run {
        return Ok(Response::Action(ActionResult {
            dry_run: true,
            changes,
            change_id: None,
        }));
    }
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    // Replace any earlier DNS entry: the oldest snapshot is the true original.
    let original = j.entries().iter().find_map(|e| match &e.revert {
        RevertOp::Dns { adapter: a, v4, v6 } if *a == adapter => Some((v4.clone(), v6.clone())),
        _ => None,
    });
    let (orig4, orig6) = original.unwrap_or((prev4.clone(), prev6.clone()));
    let old: Vec<String> = j
        .entries()
        .iter()
        .filter(|e| matches!(e.revert, RevertOp::Dns { .. }))
        .map(|e| e.id.clone())
        .collect();
    for id in old {
        let _ = j.forget(&id);
    }
    let id = crate::server::random_hex(8);
    if !servers.is_empty() {
        j.record(Entry {
            id: id.clone(),
            created_unix: crate::process::now_unix(),
            title: format!("DNS set to {}", if new4.is_empty() { &new6 } else { &new4 }),
            detail: format!("previous: {}", show(&orig4)),
            scope: crate::journal::ChangeScope::Persistent,
            revert: RevertOp::Dns {
                adapter: adapter.clone(),
                v4: orig4,
                v6: orig6,
            },
        })
        .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
    }
    let r = state.platform.dns_set(&adapter, false, &new4).and_then(|_| {
        if v6.is_empty() && prev6.is_empty() {
            Ok(())
        } else {
            state.platform.dns_set(&adapter, true, &new6)
        }
    });
    if let Err(e) = r {
        let _ = state.platform.dns_set(&adapter, false, &prev4);
        let _ = j.forget(&id);
        return Err(err(ErrorCode::Internal, e));
    }
    changes.push(if state.platform.dns_flush() {
        "DNS cache flushed".into()
    } else {
        "DNS cache flush failed (it refreshes on its own)".into()
    });
    Ok(Response::Action(ActionResult {
        dry_run: false,
        changes,
        change_id: Some(id),
    }))
}
