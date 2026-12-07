//! Pause during play (MASTER_PROMPT 8.5): services on the curated `data/services_pausable.json`
//! list are stopped for a Game Mode session and started again when it ends. A service is only
//! touched when its name is on the list *and* its program file is signed by the listed publisher;
//! the start type is never changed. Off by default; the user picks services in PC Boost.

use crate::journal::{ChangeScope, Entry, RevertOp};
use crate::state::CoreState;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pausable {
    pub name: String,
    /// Matches versioned names such as `GoogleUpdaterService159.0.8140.0`.
    #[serde(default)]
    pub prefix: bool,
    pub display_name: String,
    pub signers: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    services: Vec<Pausable>,
}

pub fn curated() -> &'static [Pausable] {
    static C: OnceLock<Vec<Pausable>> = OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str::<File>(include_str!("../../../data/services_pausable.json"))
            .map(|f| f.services)
            .expect("data/services_pausable.json is valid (checked by tests)")
    })
}

/// The curated entry a concrete service name belongs to.
pub fn entry_for(name: &str) -> Option<&'static Pausable> {
    if !otx_startup::item_name_valid(name) {
        return None;
    }
    curated().iter().find(|p| {
        if p.prefix {
            name.get(..p.name.len()).is_some_and(|h| h.eq_ignore_ascii_case(&p.name))
                && name[p.name.len()..].chars().all(|c| c.is_ascii_digit() || c == '.')
        } else {
            name.eq_ignore_ascii_case(&p.name)
        }
    })
}

/// The program file is signed by the publisher the list names. Windows' own services in
/// System32 are catalog-signed (no signature inside the file), so for those the location counts.
fn signed_by(state: &CoreState, p: &Pausable, exe: Option<&str>) -> bool {
    let Some(exe) = exe else { return false };
    if let Some(s) = state.platform.file_signer(exe) {
        if p.signers.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
            return true;
        }
    }
    let sys32 = format!(
        r"{}\system32\",
        std::env::var("SystemRoot")
            .unwrap_or_else(|_| r"C:\Windows".into())
            .to_ascii_lowercase()
    );
    p.signers.iter().any(|s| s == "Microsoft Windows") && exe.to_ascii_lowercase().starts_with(&sys32) && !exe.contains("..")
}

pub const MAX_SERVICES: usize = 12;

#[derive(Debug, Default, PartialEq)]
pub struct Paused {
    /// Display names of the services stopped (or that would be, in dry run).
    pub paused: Vec<String>,
    pub ids: Vec<String>,
    /// Chosen but not installed or not running: nothing to do.
    pub idle: usize,
    /// Refused (not on the list, wrong signer) or failed, with the reason.
    pub refused: Vec<String>,
}

/// Stops each chosen service that is running, journaling a session-scoped "start it again".
pub fn pause_all(state: &CoreState, names: &[String], dry: bool) -> Paused {
    let mut out = Paused::default();
    // Each stop can take up to 15 s and the session waits for them: keep the list short.
    for asked in names.iter().take(MAX_SERVICES) {
        let Some(p) = entry_for(asked) else {
            out.refused
                .push(format!("{asked}: not on OTX.GNG's list of services that may be paused"));
            continue;
        };
        let concrete = if p.prefix && asked.eq_ignore_ascii_case(&p.name) {
            state.platform.service_names(&p.name)
        } else {
            vec![asked.clone()]
        };
        if concrete.is_empty() {
            out.idle += 1;
        }
        let before = concrete.len();
        let concrete: Vec<String> = concrete.into_iter().filter(|n| entry_for(n).is_some()).collect();
        out.idle += before - concrete.len();
        for name in concrete {
            match state.platform.service_query(&name) {
                Ok(Some(s)) if s.running => {
                    if !signed_by(state, p, s.exe.as_deref()) {
                        out.refused.push(format!(
                            "{}: its program isn't signed by {}",
                            p.display_name,
                            p.signers.join(" or ")
                        ));
                        continue;
                    }
                    if dry || state.dry_run {
                        out.paused.push(p.display_name.clone());
                        continue;
                    }
                    let id = crate::server::random_hex(8);
                    let rec = state.journal.lock().unwrap_or_else(|e| e.into_inner()).record(Entry {
                        id: id.clone(),
                        created_unix: crate::process::now_unix(),
                        title: format!("Paused {} (session)", p.display_name),
                        detail: format!("service {name} stopped; it starts again when the session ends"),
                        scope: ChangeScope::Session,
                        revert: RevertOp::ServiceRunning {
                            name: name.clone(),
                            running: true,
                        },
                    });
                    if let Err(e) = rec {
                        out.refused
                            .push(format!("{}: could not write the change journal: {e}", p.display_name));
                        continue;
                    }
                    match state.platform.service_run(&name, false) {
                        Ok(()) => {
                            out.paused.push(p.display_name.clone());
                            out.ids.push(id);
                        }
                        Err(e) => {
                            // Start it again if the stop half-happened. Only drop the journal entry
                            // once it runs again; otherwise the session's undo starts it later.
                            if state.platform.service_run(&name, true).is_ok() {
                                let _ = state.journal.lock().unwrap_or_else(|e| e.into_inner()).forget(&id);
                            } else {
                                out.ids.push(id);
                            }
                            out.refused.push(format!("{}: {e}", p.display_name));
                        }
                    }
                }
                Ok(_) => out.idle += 1,
                Err(e) => out.refused.push(format!("{}: {e}", p.display_name)),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::FakePlatform;
    use otx_startup::win::svc::Svc;

    fn state() -> (CoreState, std::sync::Arc<FakePlatform>, tempfile::TempDir) {
        let p = FakePlatform::default();
        {
            let mut s = p.state.lock().unwrap();
            for (name, exe, signer) in [
                (
                    "AdobeARMservice",
                    r"c:\program files (x86)\common files\adobe\arm\1.0\armsvc.exe",
                    "Adobe Inc.",
                ),
                (
                    "edgeupdate",
                    r"c:\program files (x86)\microsoft\edgeupdate\microsoftedgeupdate.exe",
                    "Microsoft Corporation",
                ),
                (
                    "GoogleUpdaterService159.0.8140.0",
                    r"c:\program files (x86)\google\googleupdater\updater.exe",
                    "Google LLC",
                ),
                ("MozillaMaintenance", r"c:\evil\maintenanceservice.exe", "Someone Else"),
                (
                    "WinDefend",
                    r"c:\programdata\microsoft\windows defender\msmpeng.exe",
                    "Microsoft Windows",
                ),
            ] {
                s.services.insert(
                    name.into(),
                    Svc {
                        name: name.into(),
                        running: name != "edgeupdate",
                        exe: Some(exe.into()),
                    },
                );
                s.signers.insert(exe.into(), signer.into());
            }
        }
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

    #[test]
    fn the_curated_list_matches_names_and_prefixes_only() {
        assert!(entry_for("WSearch").is_some() && entry_for("wsearch").is_some());
        assert!(entry_for("GoogleUpdaterService159.0.8140.0").is_some());
        assert!(entry_for("GoogleUpdaterServiceX").is_none(), "only version digits after a prefix");
        for never in [
            "wuauserv",
            "WinDefend",
            "mpssvc",
            "BITS",
            "Audiosrv",
            "XblAuthManager",
            "BEService",
            "EasyAntiCheat",
            "vgc",
        ] {
            assert!(entry_for(never).is_none(), "{never}");
        }
    }

    /// Pause, then the session's undo starts exactly those services again (Step 8.5).
    #[test]
    fn pauses_listed_signed_services_and_restores_them() {
        let (st, p, _d) = state();
        let ask: Vec<String> = [
            "AdobeARMservice",
            "edgeupdate",
            "GoogleUpdaterService",
            "MozillaMaintenance",
            "WinDefend",
            "WSearchX",
        ]
        .map(String::from)
        .into();
        let dry = pause_all(&st, &ask, true);
        assert!(
            p.snapshot().services.values().filter(|s| s.running).count() == 4,
            "dry run stopped something"
        );
        assert_eq!(dry.paused, ["Adobe Acrobat Update", "Google Updater"]);

        let r = pause_all(&st, &ask, false);
        assert_eq!(r.paused, ["Adobe Acrobat Update", "Google Updater"]);
        assert_eq!(r.idle, 1, "edgeupdate wasn't running");
        assert_eq!(r.refused.len(), 3, "{:?}", r.refused); // wrong signer, not listed ×2
        let s = p.snapshot();
        assert!(!s.services["AdobeARMservice"].running && !s.services["GoogleUpdaterService159.0.8140.0"].running);
        assert!(s.services["MozillaMaintenance"].running && s.services["WinDefend"].running);

        let mut j = st.journal.lock().unwrap();
        assert!(j.entries().iter().all(|e| e.scope == ChangeScope::Session));
        assert_eq!(j.revert_where(&st.reverter(), |e| r.ids.contains(&e.id)).unwrap(), (2, 0));
        drop(j);
        assert!(p.snapshot().services.values().filter(|s| s.name != "edgeupdate").all(|s| s.running));
    }

    /// A stop that fails and can't be undone right away stays journaled, so the session's
    /// undo starts the service later (Step 8 review S2).
    #[test]
    fn a_failed_stop_stays_in_the_journal_when_it_cant_be_started_again() {
        let (st, p, _d) = state();
        p.state
            .lock()
            .unwrap()
            .fail_on
            .extend(["service_stop".to_string(), "service_start".to_string()]);
        let r = pause_all(&st, &["AdobeARMservice".to_string()], false);
        assert!(r.paused.is_empty());
        assert_eq!(r.ids.len(), 1);
        assert_eq!(st.journal.lock().unwrap().entries().len(), 1);
        p.state.lock().unwrap().fail_on.clear();
        let mut j = st.journal.lock().unwrap();
        assert_eq!(j.revert_where(&st.reverter(), |_| true).unwrap(), (1, 0));
    }

    #[test]
    fn a_tampered_journal_cannot_stop_or_start_other_services() {
        let (st, _p, _d) = state();
        use crate::journal::Reverter;
        for name in ["WinDefend", r"..\x", "wuauserv"] {
            let op = RevertOp::ServiceRunning {
                name: name.into(),
                running: false,
            };
            assert!(st.reverter().revert(&op).is_err(), "{name}");
        }
    }
}
