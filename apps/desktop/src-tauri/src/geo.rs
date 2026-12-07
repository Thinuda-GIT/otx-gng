//! Network names (DB-IP Lite): status, download on request, local lookups (Step 11.9).

use otx_net::geo::{self, Geo, Info, Kind};
use std::net::IpAddr;
use std::sync::{OnceLock, RwLock};

/// Approximate download size shown before asking (DB-IP's pages, December 2026: 8.0 + 9.3 MB).
pub const DOWNLOAD_MB: f64 = 17.3;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache() -> &'static RwLock<Geo> {
    static G: OnceLock<RwLock<Geo>> = OnceLock::new();
    G.get_or_init(|| RwLock::new(geo::dir().map(|d| Geo::load(&d, now())).unwrap_or_default()))
}

fn reload() {
    if let Some(d) = geo::dir() {
        *cache().write().unwrap_or_else(|p| p.into_inner()) = Geo::load(&d, now());
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoStatus {
    installed: bool,
    built_unix: Option<u64>,
    size_bytes: u64,
    /// Older than about a month: a newer one is probably out (offer an update, never automatic).
    stale: bool,
    download_mb: f64,
    attribution: &'static str,
    attribution_url: &'static str,
}

#[tauri::command]
pub async fn geo_status() -> GeoStatus {
    tokio::task::spawn_blocking(|| {
        let g = cache().read().unwrap_or_else(|p| p.into_inner());
        let size_bytes = geo::dir()
            .map(|d| {
                [Kind::Country, Kind::Asn]
                    .iter()
                    .filter_map(|k| std::fs::metadata(d.join(k.file())).ok())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0);
        let built = g.built();
        GeoStatus {
            installed: g.available(),
            built_unix: built,
            size_bytes,
            stale: built.is_some_and(|b| now().saturating_sub(b) > 35 * 86_400),
            download_mb: DOWNLOAD_MB,
            attribution: geo::ATTRIBUTION,
            attribution_url: geo::ATTRIBUTION_URL,
        }
    })
    .await
    .unwrap_or(GeoStatus {
        installed: false,
        built_unix: None,
        size_bytes: 0,
        stale: false,
        download_mb: DOWNLOAD_MB,
        attribution: geo::ATTRIBUTION,
        attribution_url: geo::ATTRIBUTION_URL,
    })
}

/// Downloads both databases (this month's, else last month's), validates and installs them.
/// Only ever called from the user's button press in Settings.
#[tauri::command]
pub async fn geo_download() -> Result<GeoStatus, String> {
    tokio::task::spawn_blocking(|| -> Result<(), String> {
        let dir = geo::dir().ok_or("no local app data folder")?;
        for kind in [Kind::Country, Kind::Asn] {
            let mut last = String::new();
            let mut done = false;
            for (y, m) in geo::months(now()) {
                match otx_net::http::get(&kind.url(y, m), 64 * 1024 * 1024, &mut |_| {}) {
                    Ok(gz) => {
                        geo::install(&dir, kind, geo::gunzip(&gz)?, now())?;
                        done = true;
                        break;
                    }
                    Err(otx_net::http::GetError::NotFound) => last = "this month's file isn't published yet".into(),
                    Err(e) => return Err(format!("Download failed: {e}")),
                }
            }
            if !done {
                return Err(format!("Download failed: {last}"));
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    reload();
    Ok(geo_status().await)
}

#[tauri::command]
pub async fn geo_remove() -> Result<GeoStatus, String> {
    let dir = geo::dir().ok_or("no local app data folder")?;
    tokio::task::spawn_blocking(move || geo::remove(&dir))
        .await
        .map_err(|e| e.to_string())??;
    reload();
    Ok(geo_status().await)
}

/// Local lookups only. Invalid addresses give an empty result.
#[tauri::command]
pub fn geo_lookup(ips: Vec<String>) -> Vec<Info> {
    let g = cache().read().unwrap_or_else(|p| p.into_inner());
    ips.iter()
        .take(2048)
        .map(|s| {
            let host = s.trim().trim_start_matches('[');
            let host = host.split(']').next().unwrap_or(host);
            host.parse::<IpAddr>().map(|ip| g.lookup(ip)).unwrap_or_default()
        })
        .collect()
}
