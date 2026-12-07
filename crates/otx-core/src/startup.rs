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

/// A local drive path (`C:\...`). The SYSTEM Core never opens UNC or device paths, which
/// would make the machine account authenticate to another host.
pub fn local_path(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' && !p.contains("..")
}

fn signer_of(exe: &str) -> Option<String> {
    (local_path(exe) && std::path::Path::new(exe).is_file())
        .then(|| otx_monitor::details::signature(exe).1)
        .flatten()
}

/// Anti-cheat and security items are listed but can't be turned off or delayed (3.1.7, 3.3).
pub fn guard(i: &mut StartupItem) {
    if otx_monitor::policy::startup_protected(&i.name, i.exe.as_deref(), i.signer.as_deref()) {
        i.control = StartupControl::ViewOnly;
    }
}

/// Machine items with the signer of each program file; protected items become view-only.
pub fn list(state: &CoreState) -> Vec<StartupItem> {
    let mut items = state.platform.startup_list();
    let real = crate::checkup::real_sources();
    let mut cache = std::collections::HashMap::<String, Option<String>>::new();
    for i in &mut items {
        if real {
            if let Some(exe) = i.exe.clone() {
                i.signer = cache.entry(exe.to_ascii_lowercase()).or_insert_with(|| signer_of(&exe)).clone();
            }
        }
        guard(i);
    }
    items
}

/// Journal undo of a startup change: refused for items that are protected now.
pub fn revert_allowed(p: &dyn crate::platform::Platform, location: StartupLocation, name: &str) -> Result<(), String> {
    let found = p
        .startup_list()
        .into_iter()
        .find(|i| i.location == location && i.name.eq_ignore_ascii_case(name));
    if let Some(mut i) = found {
        if crate::checkup::real_sources() {
            i.signer = i.exe.as_deref().and_then(signer_of);
        }
        guard(&mut i);
        if i.control == StartupControl::ViewOnly {
            return Err(format!("{name} is anti-cheat or security software, so OTX.GNG doesn't change it"));
        }
    }
    Ok(())
}

fn find(state: &CoreState, location: StartupLocation, name: &str) -> Result<StartupItem, ActionError> {
    if location.per_user() {
        return Err(err(
            ErrorCode::NotAllowed,
            "per-user startup items are changed by the app in your session",
        ));
    }
    list(state)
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
    refuse_view_only(&item)?;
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
        StartupControl::DelayedStart | StartupControl::ViewOnly => unreachable!("refused above"),
    }
}

/// Run-once entries, Store apps, services and protected software can't be switched here.
fn refuse_view_only(item: &StartupItem) -> Result<(), ActionError> {
    match item.control {
        StartupControl::ViewOnly => Err(err(
            ErrorCode::NotAllowed,
            format!(
                "{} is view-only: run-once entries, Store apps, and anti-cheat or security software aren't changed here",
                item.display
            ),
        )),
        StartupControl::DelayedStart => Err(err(
            ErrorCode::NotAllowed,
            "services can't be turned off here (they can be delayed instead)",
        )),
        _ => Ok(()),
    }
}

pub fn delay(state: &CoreState, name: &str, delayed: bool, dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let item = find(state, StartupLocation::Service, name)?;
    if item.control != StartupControl::DelayedStart {
        return Err(err(
            ErrorCode::NotAllowed,
            format!("{} is anti-cheat or security software, so OTX.GNG doesn't change it", item.display),
        ));
    }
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
            // Protected: an anti-cheat service, an anti-cheat program's task, an antivirus tray.
            item(StartupLocation::Service, "FACEIT", StartupControl::DelayedStart),
            StartupItem {
                exe: Some(r"C:\Program Files\EasyAntiCheat\EasyAntiCheat.exe".into()),
                ..item(StartupLocation::Task, r"\EacUpdate", StartupControl::Task)
            },
            StartupItem {
                signer: Some("ESET, spol. s r.o.".into()),
                ..item(StartupLocation::RunMachine, "EsetTray", StartupControl::Approved)
            },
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
        // Anti-cheat and security software: listed, view-only, refused (Step 8 review B1).
        let l = list(&st);
        for n in ["FACEIT", r"\EacUpdate", "EsetTray"] {
            assert_eq!(l.iter().find(|i| i.name == n).unwrap().control, StartupControl::ViewOnly, "{n}");
        }
        assert_eq!(delay(&st, "FACEIT", true, false).unwrap_err().code, ErrorCode::NotAllowed);
        assert_eq!(
            set(&st, StartupLocation::Task, r"\EacUpdate", false, false).unwrap_err().code,
            ErrorCode::NotAllowed
        );
        assert_eq!(
            set(&st, StartupLocation::RunMachine, "EsetTray", false, false).unwrap_err().code,
            ErrorCode::NotAllowed
        );
        assert!(st.journal.lock().unwrap().entries().is_empty());
        assert!(!local_path(r"\\host\share\x.exe") && !local_path(r"\\?\C:\x.exe") && local_path(r"C:\x.exe"));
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
            RevertOp::StartupTask {
                path: r"\EacUpdate".into(),
                enabled: false,
            },
            RevertOp::ServiceDelayed {
                name: "FACEIT".into(),
                delayed: true,
            },
        ] {
            assert!(r.revert(&bad).is_err(), "{bad:?}");
        }
    }
}
