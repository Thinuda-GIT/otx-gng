//! Community lists (Step 15): the signed list of public DNS resolvers and community relays.
//!
//! The list in use is, in order: the last downloaded list that still verifies (signature with a
//! key built into the app, schema, not expired, no rollback), else the list bundled with the app.
//! Downloading happens only when the user asks (Community Servers → Check for a newer list) and
//! only from the official repository (`otx_net::http` allow-list).

use otx_lists::{List, Rejected};
use std::path::PathBuf;

const URL: &str = "https://raw.githubusercontent.com/Thinuda-GIT/otx-gng/main/community/servers.v1.json";
const MAX_BYTES: usize = 256 * 1024;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityState {
    /// "bundled" or "downloaded"
    pub source: &'static str,
    pub list: List,
    /// A signing key is built into this version (until the maintainer creates one, downloads are off).
    pub key_configured: bool,
    /// Why the last download (or the cached copy) wasn't used.
    pub rejected: Option<String>,
}

fn dir() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("OTX.GNG").join("community");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn bundled() -> List {
    otx_lists::parse(otx_lists::BUNDLED.as_bytes()).expect("the bundled list is checked by tests")
}

/// The highest version accepted on this PC (rollback protection); never below the bundled one.
fn highest(d: &std::path::Path) -> u64 {
    let saved = std::fs::read_to_string(d.join("highest-version"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    saved.max(bundled().version)
}

/// The cached download, re-verified each time (it may have expired since).
fn cached(keys: &[[u8; 32]]) -> Option<Result<List, Rejected>> {
    let d = dir()?;
    let bytes = std::fs::read(d.join("servers.v1.json")).ok()?;
    let sig = std::fs::read_to_string(d.join("servers.v1.json.sig")).ok()?;
    Some(otx_lists::verify(&bytes, sig.trim(), keys, now(), highest(&d)))
}

fn state(rejected: Option<String>) -> CommunityState {
    let keys = otx_lists::trusted_keys();
    let mut rejected = rejected;
    let (source, list) = match cached(&keys) {
        Some(Ok(l)) => ("downloaded", l),
        Some(Err(e)) => {
            rejected.get_or_insert_with(|| format!("Saved list not used: {e}"));
            ("bundled", bundled())
        }
        None => ("bundled", bundled()),
    };
    CommunityState {
        source,
        list,
        key_configured: !keys.is_empty(),
        rejected,
    }
}

#[tauri::command]
pub async fn community_list() -> CommunityState {
    tokio::task::spawn_blocking(|| state(None)).await.unwrap_or_else(|_| state(None))
}

/// Downloads the list and its signature, verifies them and keeps them only if they pass.
#[tauri::command]
pub async fn community_update() -> Result<CommunityState, String> {
    tokio::task::spawn_blocking(|| {
        let keys = otx_lists::trusted_keys();
        if keys.is_empty() {
            return Ok(state(Some(
                "This version has no list-signing key yet, so lists aren't downloaded. The bundled list is used.".into(),
            )));
        }
        let get = |u: &str| otx_net::http::get(u, MAX_BYTES, &mut |_| {}).map_err(|e| format!("Download failed: {e}"));
        let bytes = get(URL)?;
        let sig = String::from_utf8(get(&format!("{URL}.sig"))?).map_err(|_| "The signature file isn't text.".to_string())?;
        let d = dir().ok_or("no local app data folder")?;
        match otx_lists::verify(&bytes, sig.trim(), &keys, now(), highest(&d)) {
            Ok(l) => {
                std::fs::write(d.join("servers.v1.json"), &bytes).map_err(|e| e.to_string())?;
                std::fs::write(d.join("servers.v1.json.sig"), sig.trim()).map_err(|e| e.to_string())?;
                std::fs::write(d.join("highest-version"), l.version.to_string()).map_err(|e| e.to_string())?;
                Ok(state(None))
            }
            Err(e) => Ok(state(Some(format!("The downloaded list was rejected: {e}.")))),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
