//! PC Boost → Startup, machine side (MASTER_PROMPT 8.4): HKLM Run keys, the common Startup
//! folder, third-party sign-in tasks and automatic third-party services. Changes go through the
//! same mechanisms Task Manager and Services use, are journaled as `user_choice` (kept on
//! uninstall unless the user asks), and only touch items that exist right now.

use crate::boost::err;
use crate::journal::{ChangeScope, Entry, RevertOp};
use crate::process::ActionError;
use crate::state::CoreState;
use otx_protocol::{ActionResult, ErrorCode, Response};
use otx_startup::{StartupControl, StartupItem, StartupLocation};

/// Machine items with the signer of each program file.
pub fn list(state: &CoreState) -> Vec<StartupItem> {
    let mut items = state.platform.startup_list();
    if crate::checkup::real_sources() {
        let mut cache = std::collections::HashMap::<String, Option<String>>::new();
        for i in &mut items {
            if let Some(exe) = i.exe.clone().filter(|e| std::path::Path::new(e).is_file()) {
                i.signer = cache
                    .entry(exe.to_ascii_lowercase())
                    .or_insert_with(|| otx_monitor::details::signature(&exe).1)
                    .clone();
            }
        }
    }
    items
}

fn find(state: &CoreState, location: StartupLocation, name: &str) -> Result<StartupItem, ActionError> {
    if location.per_user() {
        return Err(err(
            ErrorCode::NotAllowed,
            "per-user startup items are changed by the app in your session",
        ));
    }
    state
        .platform
        .startup_list()
        .into_iter()
        .find(|i| i.location == location && i.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| err(ErrorCode::Validation, format!("{name} is no longer in {}", location.label())))
}

fn record(state: &CoreState, title: String, changes: &[String], revert: RevertOp) -> Result<String, ActionError> {
    let id = crate::server::random_hex(8);
    state
        .journal
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .record(Entry {
            id: id.clone(),
            created_unix: crate::process::now_unix(),
            title,
            detail: changes.join("; "),
            scope: ChangeScope::UserChoice,
            revert,
        })
        .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
    Ok(id)
}

fn finish(state: &CoreState, entry: String, changes: Vec<String>, r: Result<(), String>) -> Result<Response, ActionError> {
    match r {
        Ok(()) => Ok(Response::Action(ActionResult {
            dry_run: false,
            changes,
            change_id: Some(entry),
        })),
        Err(e) => {
            let _ = state.journal.lock().unwrap_or_else(|p| p.into_inner()).forget(&entry);
            Err(err(ErrorCode::Internal, e))
        }
    }
}

fn dry(changes: Vec<String>) -> Result<Response, ActionError> {
    Ok(Response::Action(ActionResult {
        dry_run: true,
        changes,
        change_id: None,
    }))
}

pub fn set(state: &CoreState, location: StartupLocation, name: &str, enable: bool, dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let item = find(state, location, name)?;
    let word = if enable { "on" } else { "off" };
    let changes = vec![format!("Startup: {} ({}) → {word}", item.display, location.label())];
    if item.enabled == enable {
        return dry(vec![format!("Startup: {} is already {word}", item.display)]);
    }
    let dry_run = dry_run || state.dry_run;
    match item.control {
        StartupControl::Approved => {
            let prev = state.platform.startup_flag(location, &item.name);
            let Some(next) = otx_startup::approved_value(prev.as_deref(), enable, otx_startup::win::now_filetime()) else {
                return dry(changes);
            };
            if dry_run {
                return dry(changes);
            }
            let entry = record(
                state,
                format!("Startup: {} {word}", item.display),
                &changes,
                RevertOp::StartupApproved {
                    location,
                    name: item.name.clone(),
                    value: prev,
                },
            )?;
            let r = state.platform.startup_flag_set(location, &item.name, Some(&next));
            finish(state, entry, changes, r)
        }
        StartupControl::Task => {
            if dry_run {
                return dry(changes);
            }
            let entry = record(
                state,
                format!("Startup task: {} {word}", item.display),
                &changes,
                RevertOp::StartupTask {
                    path: item.name.clone(),
                    enabled: item.enabled,
                },
            )?;
            let r = state.platform.startup_task_set(&item.name, enable);
            finish(state, entry, changes, r)
        }
        StartupControl::DelayedStart | StartupControl::ViewOnly => Err(err(
            ErrorCode::NotAllowed,
            "this item can't be turned off here (services can be delayed instead)",
        )),
    }
}

pub fn delay(state: &CoreState, name: &str, delayed: bool, dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let item = find(state, StartupLocation::Service, name)?;
    let prev = item.delayed.unwrap_or(false);
    let what = if delayed { "Automatic (Delayed Start)" } else { "Automatic" };
    let changes = vec![format!("Service {}: start type → {what}", item.display)];
    if prev == delayed {
        return dry(vec![format!("Service {} is already {what}", item.display)]);
    }
    if dry_run || state.dry_run {
        return dry(changes);
    }
    let entry = record(
        state,
        format!(
            "Service {}: {}",
            item.display,
            if delayed { "delayed start" } else { "normal start" }
        ),
        &changes,
        RevertOp::ServiceDelayed {
            name: item.name.clone(),
            delayed: prev,
        },
    )?;
    let r = state.platform.service_delayed_set(&item.name, delayed);
    finish(state, entry, changes, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::FakePlatform;

    fn item(location: StartupLocation, name: &str, control: StartupControl) -> StartupItem {
        StartupItem {
            location,
            name: name.into(),
            display: name.into(),
            command: format!(r"C:\Vendor\{name}.exe"),
            exe: None,
            enabled: true,
            control,
            signer: None,
            delayed: (control == StartupControl::DelayedStart).then_some(false),
        }
    }

    fn state() -> (CoreState, std::sync::Arc<FakePlatform>, tempfile::TempDir) {
        let p = FakePlatform::default();
        p.state.lock().unwrap().startup = vec![
            item(StartupLocation::RunMachine, "VendorTray", StartupControl::Approved),
            item(StartupLocation::Task, r"\VendorUpdate", StartupControl::Task),
            item(StartupLocation::Service, "VendorSvc", StartupControl::DelayedStart),
            item(StartupLocation::RunOnceMachine, "Once", StartupControl::ViewOnly),
        ];
        let dir = tempfile::tempdir().unwrap();
        let j = crate::journal::Journal::open(dir.path()).unwrap();
        let p = std::sync::Arc::new(p);
        let st = CoreState::new(
            otx_protocol::CoreMode::Console,
            true,
            false,
            false,
            false,
            Default::default(),
            dir.path().into(),
            0,
            j,
        )
        .with_platform(p.clone());
        (st, p, dir)
    }

    /// Disable and enable round-trip, through the journal's undo too (Step 8.4 "done when").
    #[test]
    fn startup_items_round_trip() {
        let (st, p, _d) = state();
        let before = p.snapshot();
        set(&st, StartupLocation::RunMachine, "VendorTray", false, true).unwrap();
        set(&st, StartupLocation::Task, r"\VendorUpdate", false, true).unwrap();
        delay(&st, "VendorSvc", true, true).unwrap();
        assert_eq!(p.snapshot(), before, "dry run changed something");

        set(&st, StartupLocation::RunMachine, "VendorTray", false, false).unwrap();
        set(&st, StartupLocation::Task, r"\VendorUpdate", false, false).unwrap();
        delay(&st, "VendorSvc", true, false).unwrap();
        let now = list(&st);
        let get = |n: &str| now.iter().find(|i| i.name == n).unwrap().clone();
        assert!(!get("VendorTray").enabled);
        assert_eq!(
            p.snapshot().startup_flags.values().next().unwrap()[0],
            3,
            "Task Manager's 'disabled' flag"
        );
        assert!(!get(r"\VendorUpdate").enabled);
        assert_eq!(get("VendorSvc").delayed, Some(true));
        {
            let j = st.journal.lock().unwrap();
            assert_eq!(j.entries().len(), 3);
            assert!(j.entries().iter().all(|e| e.scope == ChangeScope::UserChoice));
        }
        // Turning it back on writes the enabled flag.
        set(&st, StartupLocation::RunMachine, "VendorTray", true, false).unwrap();
        assert!(list(&st).iter().find(|i| i.name == "VendorTray").unwrap().enabled);

        // Undo everything from the journal: back to the exact start.
        let mut j = st.journal.lock().unwrap();
        let (ok, failed) = j.revert_where(&st.reverter(), |_| true).unwrap();
        assert_eq!((ok, failed), (4, 0));
        drop(j);
        let s = p.snapshot();
        assert!(s.startup_flags.is_empty(), "the flag that wasn't there is deleted again");
        assert_eq!(s.tasks_enabled.get(r"\VendorUpdate"), Some(&true));
        assert_eq!(s.services_delayed.get("VendorSvc"), Some(&false));
    }

    #[test]
    fn refuses_what_it_must_not_change() {
        let (st, _p, _d) = state();
        assert_eq!(
            set(&st, StartupLocation::RunUser, "x", false, false).unwrap_err().code,
            ErrorCode::NotAllowed
        );
        assert_eq!(
            set(&st, StartupLocation::RunMachine, "Gone", false, false).unwrap_err().code,
            ErrorCode::Validation
        );
        assert_eq!(
            set(&st, StartupLocation::RunOnceMachine, "Once", false, false).unwrap_err().code,
            ErrorCode::NotAllowed
        );
        assert_eq!(
            set(&st, StartupLocation::Service, "VendorSvc", false, false).unwrap_err().code,
            ErrorCode::NotAllowed
        );
        // Tampered journal data is refused by the reverter.
        let r = st.reverter();
        use crate::journal::Reverter;
        for bad in [
            RevertOp::StartupApproved {
                location: StartupLocation::RunMachine,
                name: r"..\Run".into(),
                value: None,
            },
            RevertOp::StartupApproved {
                location: StartupLocation::RunMachine,
                name: "VendorTray".into(),
                value: Some(vec![9; 12]),
            },
            RevertOp::StartupTask {
                path: r"\Microsoft\Windows\Defrag\ScheduledDefrag".into(),
                enabled: false,
            },
        ] {
            assert!(r.revert(&bad).is_err(), "{bad:?}");
        }
    }
}
