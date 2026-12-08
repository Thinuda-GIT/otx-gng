//! In-app updates (Step 17, D-v3-33) through `tauri-plugin-updater`.
//!
//! * Only the app's own commands below use the plugin; the webview gets no updater permission,
//!   so the endpoint can't be changed from the UI.
//! * Nothing is checked unless the user presses "Check for updates" or turns on automatic checks.
//! * The installer is verified against the minisign public key in `tauri.conf.json`
//!   (`plugins.updater.pubkey`), and the signature must carry the announced version
//!   (`requireSignedVersion`), so an old signed release can't be offered as a new one. Without a
//!   key, updates are Not available and nothing is contacted.
//! * Installing is refused while a game runs or a boost is active (checked before and after the
//!   download); the installer runs in passive mode with `/UPDATE`, which keeps every change and all
//!   data (hooks.nsh).

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Stable: the newest published (non-pre) release. GitHub's "latest" never points at a prerelease.
const STABLE: &str = "https://github.com/Thinuda-GIT/otx-gng/releases/latest/download/latest.json";
/// Beta: a manifest kept in the repository (`updates/beta.json`) that the maintainer points at the
/// newest release, beta or stable. The manifest isn't trusted: the signature covers the installer
/// and its version.
const BETA: &str = "https://raw.githubusercontent.com/Thinuda-GIT/otx-gng/main/updates/beta.json";

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    /// An update key is built in, so updates can be checked.
    pub configured: bool,
    pub current: String,
    /// The update the last check found, still waiting to be installed.
    pub pending: Option<UpdateInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

impl From<&Update> for UpdateInfo {
    fn from(u: &Update) -> Self {
        Self {
            version: u.version.clone(),
            notes: u.body.clone(),
        }
    }
}

/// How long the installer download may take before it's abandoned.
const DOWNLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);
const IN_SESSION: &str = "A game or a boost is running. Install the update after you finish playing.";

fn pending(app: &AppHandle) -> std::sync::MutexGuard<'_, Option<Update>> {
    app.state::<Pending>().inner().0.lock().unwrap_or_else(|p| p.into_inner())
}

/// The public key from `tauri.conf.json`, if one is set.
fn pubkey(app: &AppHandle) -> Option<String> {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
}

/// The endpoint for a channel; anything else is refused.
pub fn endpoint(channel: &str) -> Result<&'static str, String> {
    match channel {
        "stable" => Ok(STABLE),
        "beta" => Ok(BETA),
        _ => Err("unknown update channel".into()),
    }
}

#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateStatus {
    UpdateStatus {
        configured: pubkey(&app).is_some(),
        current: app.package_info().version.to_string(),
        pending: pending(&app).as_ref().map(UpdateInfo::from),
    }
}

/// One request to GitHub for the channel's manifest. Returns the newer version, if any.
#[tauri::command]
pub async fn update_check(app: AppHandle, channel: String) -> Result<Option<UpdateInfo>, String> {
    if pubkey(&app).is_none() {
        return Err("Updates aren't available in this build: no update key is built in.".into());
    }
    let url = endpoint(&channel)?.parse().map_err(|e| format!("{e}"))?;
    // The plugin exits the process right after starting the installer; remove the tray icon first
    // so it doesn't linger.
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .timeout(std::time::Duration::from_secs(20))
        .on_before_exit(move || {
            let _ = handle.remove_tray_by_id("main");
        })
        .build()
        .map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| format!("Couldn't check for updates: {e}"))?;
    let info = found.as_ref().map(UpdateInfo::from);
    *pending(&app) = found;
    Ok(info)
}

/// Downloads the update the last check found (it must be `version`), verifies its signature and
/// runs the installer (passive, /UPDATE). The app exits when the installer starts. On any failure
/// the update stays pending, so Install can be pressed again.
#[tauri::command]
pub async fn update_install(app: AppHandle, version: String) -> Result<(), String> {
    if crate::etiquette::in_session(&app) {
        return Err(IN_SESSION.into());
    }
    let mut update = pending(&app).clone().ok_or("Check for updates first.")?;
    if update.version != version {
        return Err("The update changed since it was shown. Check for updates again.".into());
    }
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let fail = |e: tauri_plugin_updater::Error| {
        format!("The update couldn't be installed: {e}. Nothing was changed; you can download the installer from GitHub instead.")
    };
    let bytes = update.download(|_, _| {}, || {}).await.map_err(fail)?;
    // A game may have started during the download.
    if crate::etiquette::in_session(&app) {
        return Err(IN_SESSION.into());
    }
    update.install(bytes).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_channels_over_https() {
        assert!(endpoint("stable").unwrap().starts_with("https://github.com/"));
        assert!(endpoint("beta").unwrap().starts_with("https://raw.githubusercontent.com/"));
        assert!(endpoint("https://evil.example/latest.json").is_err());
        assert!(endpoint("").is_err());
    }

    #[test]
    fn config_has_passive_mode_and_signed_versions() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let u = &conf["plugins"]["updater"];
        assert_eq!(u["windows"]["installMode"], "passive");
        assert_eq!(u["requireSignedVersion"], true);
        assert!(u["pubkey"].is_string());
        // Endpoints are chosen in Rust per channel, never from the config.
        assert!(u.get("endpoints").is_none());
    }
}
