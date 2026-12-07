//! The user's "keep untouched" list (MASTER_PROMPT 3.3 and 8.5): plain exe names that OTX.GNG
//! never calms, trims, re-prioritises or ends. The Core stores it (`keep_untouched.json` in its
//! data folder) and checks it in every process action, so the UI can't get around it.

use crate::process::ActionError;
use crate::state::CoreState;
use otx_protocol::{ActionResult, ErrorCode, Response};

const FILE: &str = "keep_untouched.json";
pub const MAX: usize = 200;

pub fn name_ok(n: &str) -> bool {
    n.len() < 128
        && n.to_ascii_lowercase().ends_with(".exe")
        && !n.contains(['\\', '/', ':', '"', '*', '?', '<', '>', '|'])
        && !n.starts_with('.')
}

/// Reads the stored list; a missing or broken file is an empty list.
pub fn load(dir: &std::path::Path) -> Vec<String> {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .map(|v| {
            v.into_iter()
                .filter(|n| name_ok(n))
                .take(MAX)
                .map(|n| n.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

pub fn set(state: &CoreState, exes: &[String]) -> Result<Response, ActionError> {
    if exes.len() > MAX || !exes.iter().all(|n| name_ok(n)) {
        return Err(crate::boost::err(
            ErrorCode::Validation,
            "the keep-untouched list must be plain exe names",
        ));
    }
    let mut v: Vec<String> = exes.iter().map(|n| n.to_ascii_lowercase()).collect();
    v.sort();
    v.dedup();
    let tmp = state.data_dir.join(format!("{FILE}.tmp"));
    let body = serde_json::to_vec_pretty(&v).map_err(|e| crate::boost::err(ErrorCode::Internal, e.to_string()))?;
    std::fs::write(&tmp, body)
        .and_then(|_| std::fs::rename(&tmp, state.data_dir.join(FILE)))
        .map_err(|e| crate::boost::err(ErrorCode::Internal, format!("could not save the keep-untouched list: {e}")))?;
    let n = v.len();
    *state.keep.lock().unwrap_or_else(|p| p.into_inner()) = v;
    tracing::info!(apps = n, "keep-untouched list saved");
    crate::shaper::reapply(state);
    Ok(Response::Action(ActionResult {
        dry_run: false,
        changes: vec![format!("Keep untouched: {n} apps")],
        change_id: None,
    }))
}

pub fn is_kept(state: &CoreState, exe: &str) -> bool {
    let e = exe.to_ascii_lowercase();
    state.keep.lock().unwrap_or_else(|p| p.into_inner()).contains(&e)
}

/// Refuses a process action on an app the user keeps untouched.
pub fn check(state: &CoreState, exe: &str) -> Result<(), ActionError> {
    if is_kept(state, exe) {
        return Err(crate::boost::err(
            ErrorCode::ProtectedProcess,
            format!("{exe} is on your Keep untouched list, so OTX.GNG leaves it alone."),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_and_checks_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let j = crate::journal::Journal::open(dir.path()).unwrap();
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
        );
        assert!(check(&st, "OBS64.exe").is_ok());
        set(&st, &["obs64.exe".into(), "Spotify.exe".into(), "OBS64.EXE".into()]).unwrap();
        assert_eq!(check(&st, "OBS64.exe").unwrap_err().code, ErrorCode::ProtectedProcess);
        assert!(is_kept(&st, "spotify.exe"));
        assert_eq!(load(dir.path()), ["obs64.exe", "spotify.exe"], "saved, sorted, without duplicates");
        for bad in [r"..\x.exe", "C:\\x.exe", "notepad", "a*.exe"] {
            assert!(set(&st, &[bad.into()]).is_err(), "{bad}");
        }
        assert!(is_kept(&st, "obs64.exe"), "a refused list leaves the old one in place");
    }
}
