//! Network names (DB-IP Lite): status, download on request, local lookups (Step 11.9).

use otx_net::geo::{self, Geo, Info, Kind};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Approximate download size shown before asking (DB-IP's pages, December 2026: 8.0 + 9.3 MB).
pub const DOWNLOAD_MB: f64 = 17.3;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The databases (about 17 MB) are read only when a lookup needs them and dropped again after
/// `IDLE` without lookups, so they don't sit in memory while nobody looks at connections.
const IDLE: Duration = Duration::from_secs(10 * 60);

struct Cache {
    geo: Option<Arc<Geo>>,
    last_used: Option<Instant>,
    unloader: bool,
}

fn cache() -> &'static Mutex<Cache> {
    static C: Mutex<Cache> = Mutex::new(Cache {
        geo: None,
        last_used: None,
        unloader: false,
    });
    &C
}

/// Loaded databases for lookups (loads them if needed).
fn loaded() -> Arc<Geo> {
    let mut c = cache().lock().unwrap_or_else(|p| p.into_inner());
    c.last_used = Some(Instant::now());
    if let Some(g) = &c.geo {
        return g.clone();
    }
    let g = Arc::new(geo::dir().map(|d| Geo::load(&d, now())).unwrap_or_default());
    if g.available() {
        c.geo = Some(g.clone());
        if !c.unloader {
            c.unloader = true;
            std::thread::spawn(|| loop {
                std::thread::sleep(Duration::from_secs(60));
                let mut c = cache().lock().unwrap_or_else(|p| p.into_inner());
                if c.last_used.is_none_or(|t| t.elapsed() >= IDLE) {
                    c.geo = None;
                    c.unloader = false;
                    return;
                }
            });
        }
    }
    g
}

/// Installed or removed: drop what's loaded, the next lookup reads the new files.
fn reload() {
    cache().lock().unwrap_or_else(|p| p.into_inner()).geo = None;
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
        // Status doesn't keep the databases loaded: a loaded copy is reused, else they are read
        // once to check them and dropped.
        let held = cache().lock().unwrap_or_else(|p| p.into_inner()).geo.clone();
        let g = held.unwrap_or_else(|| Arc::new(geo::dir().map(|d| Geo::load(&d, now())).unwrap_or_default()));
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
pub async fn geo_lookup(ips: Vec<String>) -> Vec<Info> {
    tokio::task::spawn_blocking(move || {
        let g = loaded();
        ips.iter()
            .take(2048)
            .map(|s| {
                let host = s.trim().trim_start_matches('[');
                let host = host.split(']').next().unwrap_or(host);
                host.parse::<IpAddr>().map(|ip| g.lookup(ip)).unwrap_or_default()
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}
