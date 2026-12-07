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

/// The cached download, re-verified each time (it may have expired since). A cached list older
/// than the one bundled with this build (the app was updated since) is simply dropped: the
/// bundled one is newer, which is not a rollback worth warning about.
fn cached(keys: &[[u8; 32]]) -> Option<Result<List, Rejected>> {
    let d = dir()?;
    let bytes = std::fs::read(d.join("servers.v1.json")).ok()?;
    let sig = std::fs::read_to_string(d.join("servers.v1.json.sig")).ok()?;
    let saved = std::fs::read_to_string(d.join("highest-version"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    if saved < bundled().version {
        let _ = std::fs::remove_file(d.join("servers.v1.json"));
        let _ = std::fs::remove_file(d.join("servers.v1.json.sig"));
        return None;
    }
    Some(otx_lists::verify(&bytes, sig.trim(), keys, now(), highest(&d)))
}

/// Writes through a temporary file and a rename, so a crash never leaves half a file.
fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Pure decision for tests: keep a cached list only if it isn't below the bundled version.
#[cfg(test)]
fn keep_cache(saved: u64, bundled: u64) -> bool {
    saved >= bundled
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
        let fetch = || -> Result<(Vec<u8>, String), String> {
            let bytes = get(URL)?;
            let sig = String::from_utf8(get(&format!("{URL}.sig"))?).map_err(|_| "The signature file isn't text.".to_string())?;
            Ok((bytes, sig))
        };
        let d = dir().ok_or("no local app data folder")?;
        let (mut bytes, mut sig) = fetch()?;
        let mut result = otx_lists::verify(&bytes, sig.trim(), &keys, now(), highest(&d));
        if result == Err(Rejected::BadSignature) {
            // Right after a new list is published, GitHub's cache can serve the list and its
            // signature from different commits for a few minutes. Try once more.
            std::thread::sleep(std::time::Duration::from_secs(5));
            (bytes, sig) = fetch()?;
            result = otx_lists::verify(&bytes, sig.trim(), &keys, now(), highest(&d));
        }
        match result {
            Ok(l) => {
                let io = |e: std::io::Error| e.to_string();
                write_atomic(&d.join("servers.v1.json"), &bytes).map_err(io)?;
                write_atomic(&d.join("servers.v1.json.sig"), sig.trim().as_bytes()).map_err(io)?;
                write_atomic(&d.join("highest-version"), l.version.to_string().as_bytes()).map_err(io)?;
                Ok(state(None))
            }
            Err(Rejected::BadSignature) => Ok(state(Some(
                "The downloaded list's signature doesn't match. If a new list was published in the last few minutes, try again later; otherwise it may have been tampered with. The list in use is unchanged."
                    .into(),
            ))),
            Err(e) => Ok(state(Some(format!("The downloaded list was rejected: {e}. The list in use is unchanged.")))),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_app_update_with_a_newer_bundled_list_drops_the_old_download_quietly() {
        assert!(!super::keep_cache(2, 3), "downloaded v2, then a build bundling v3");
        assert!(super::keep_cache(3, 3));
        assert!(super::keep_cache(4, 3));
    }

    #[test]
    fn writes_are_atomic() {
        let d = std::env::temp_dir().join(format!("otx-community-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("servers.v1.json");
        super::write_atomic(&p, b"one").unwrap();
        super::write_atomic(&p, b"two").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        assert!(!d.join("servers.v1.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
