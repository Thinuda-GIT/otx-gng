//! Session recorder (Step 5): while a detected game runs, records one sample per second of
//! system-wide data, a background timeline and the game's frame times (the Core's DXGI capture),
//! then saves a report to `%LOCALAPPDATA%\OTX.GNG\sessions.db`.
//!
//! Only system-wide data and the app's existing unprivileged monitor are used; no handle to the game
//! is opened. Ping uses ICMP echo only, to the game server's address (from the Core's per-app
//! traffic data) and never to its ports; if the server does not answer, the first ISP hop is
//! measured instead and the report says so. Recording runs in the app (window or tray).

use crate::automation::Running;
use crate::AppState;
use otx_protocol::{Request, Response};
use otx_sessions::{store::Store, BgEvent, BgKind, MatchSample, PingTargetKind, Raw};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// A background process counts as busy above these (one event per process per 2 s sample).
const CPU_EVENT_PCT: f32 = 10.0;
const IO_EVENT_KBS: f32 = 20.0 * 1024.0;
const NET_EVENT_BPS: f64 = 1_000_000.0;
/// Shorter runs (a launcher splash, a crash on start) are not saved.
pub const MIN_SESSION: Duration = Duration::from_secs(30);

const WINDOWS_UPDATE: &[&str] = &[
    "tiworker.exe",
    "trustedinstaller.exe",
    "usoclient.exe",
    "mousocoreworker.exe",
    "wuauclt.exe",
    "sihclient.exe",
];
const DEFENDER: &[&str] = &["msmpeng.exe", "mpdefendercoreservice.exe", "nissrv.exe"];

fn updaters() -> &'static HashSet<String> {
    static U: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    U.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct F {
            updaters: Vec<E>,
        }
        #[derive(serde::Deserialize)]
        struct E {
            exe: String,
        }
        let f: F = serde_json::from_str(include_str!("../../../../data/updaters.json")).unwrap_or(F { updaters: vec![] });
        f.updaters
            .into_iter()
            .map(|e| e.exe.to_ascii_lowercase())
            .chain(WINDOWS_UPDATE.iter().map(|s| s.to_string()))
            .collect()
    })
}

#[derive(Default)]
pub struct Recorder {
    active: Mutex<Option<Active>>,
    /// Benchmark Lab took the frame capture during the session (one capture at a time).
    pub capture_taken: AtomicBool,
    store: Mutex<Option<Store>>,
}

struct Active {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
    changes: Arc<Mutex<Vec<(u32, String)>>>,
    t0: Instant,
}

pub fn db_path() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("OTX.GNG").join("sessions.db")
}

impl Recorder {
    pub fn with_store<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        let mut g = self.store.lock().unwrap_or_else(|p| p.into_inner());
        if g.is_none() {
            *g = Some(Store::open(&db_path())?);
        }
        f(g.as_mut().expect("opened above"))
    }

    pub fn is_recording(&self) -> bool {
        self.active.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    /// Something OTX.GNG did during the session (shown in the report and on the timeline).
    pub fn note_change(&self, text: String) {
        if let Some(a) = self.active.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            let t = a.t0.elapsed().as_millis() as u32;
            a.changes.lock().unwrap_or_else(|p| p.into_inner()).push((t, text));
        }
    }
}

pub fn start(app: &AppHandle, game: Running, name: String) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let mut slot = st.recorder.active.lock().unwrap_or_else(|p| p.into_inner());
    if slot.is_some() {
        return;
    }
    st.recorder.capture_taken.store(false, Ordering::Relaxed);
    let stop = Arc::new(AtomicBool::new(false));
    let changes = Arc::new(Mutex::new(Vec::new()));
    let t0 = Instant::now();
    let handle = {
        let (app, stop, changes) = (app.clone(), stop.clone(), changes.clone());
        std::thread::spawn(move || run(app, game, name, stop, changes, t0))
    };
    *slot = Some(Active { stop, handle, changes, t0 });
}

/// Ends the recording (the game closed). Saving happens on the recorder's own thread.
pub fn stop(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let active = st.recorder.active.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(a) = active {
        a.stop.store(true, Ordering::Relaxed);
        drop(a.handle); // detached: it finishes the capture, saves and emits "session-recorded"
    }
}

/// Latest ping and what it measures, written by the ping thread.
#[derive(Default, Clone)]
struct PingState {
    last: Option<f32>,
    fresh: bool,
    target: Option<Ipv4Addr>,
    kind: Option<PingTargetKind>,
}

pub(crate) fn public_v4(addr: &str) -> Option<Ipv4Addr> {
    let ip: IpAddr = addr
        .parse::<std::net::SocketAddr>()
        .map(|s| s.ip())
        .or_else(|_| addr.parse())
        .ok()?;
    match ip {
        IpAddr::V4(v) if !v.is_private() && !v.is_loopback() && !v.is_link_local() && !v.is_unspecified() && !v.is_multicast() => Some(v),
        _ => None,
    }
}

/// The first router outside the home network, found with ICMP TTL-limited echoes to 1.1.1.1.
pub(crate) fn first_isp_hop() -> Option<Ipv4Addr> {
    let target = Ipv4Addr::new(1, 1, 1, 1);
    for ttl in 1..=6u8 {
        match otx_net::probe::echo(target, ttl, 32, false, 800, None) {
            otx_net::probe::Reply::Hop(ip, _) if !ip.is_private() && !ip.is_link_local() => return Some(ip),
            otx_net::probe::Reply::Echo(_) => return None,
            _ => {}
        }
    }
    None
}

fn ping_thread(app: AppHandle, pid: u32, stop: Arc<AtomicBool>, out: Arc<Mutex<PingState>>) {
    let mut server: Option<Ipv4Addr> = None;
    let mut misses = 0u32;
    let mut use_hop = false;
    let mut last_lookup: Option<Instant> = None;
    let since = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        if !use_hop && last_lookup.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            last_lookup = Some(Instant::now());
            if let Some(st) = app.try_state::<AppState>() {
                if let Ok(Response::Traffic(t)) = tauri::async_runtime::block_on(st.core.call(Request::GetTraffic)) {
                    if let Some(ip) = t
                        .iter()
                        .find(|p| p.pid == pid)
                        .and_then(|p| p.top_remote.as_deref())
                        .and_then(public_v4)
                    {
                        if server != Some(ip) {
                            misses = 0;
                        }
                        server = Some(ip);
                    }
                }
            }
        }
        // Give the game ~15 s to connect before falling back to the ISP hop.
        if !use_hop && (misses >= 3 || (server.is_none() && since.elapsed() > Duration::from_secs(15))) {
            use_hop = true;
        }
        let (target, kind) = if use_hop {
            (first_isp_hop_cached(&out), Some(PingTargetKind::IspHop))
        } else {
            (server, server.map(|_| PingTargetKind::Server))
        };
        if let Some(ip) = target {
            let r = match otx_net::probe::echo(ip, 128, 32, false, 1000, None) {
                otx_net::probe::Reply::Echo(ms) => Some(ms as f32),
                _ => None,
            };
            if r.is_none() && !use_hop {
                misses += 1;
            } else if r.is_some() {
                misses = 0;
            }
            let mut o = out.lock().unwrap_or_else(|p| p.into_inner());
            *o = PingState {
                last: r,
                fresh: true,
                target: Some(ip),
                kind,
            };
        }
        let spent = started.elapsed();
        std::thread::sleep(Duration::from_secs(2).saturating_sub(spent));
    }
}

fn first_isp_hop_cached(out: &Arc<Mutex<PingState>>) -> Option<Ipv4Addr> {
    let cur = out.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if cur.kind == Some(PingTargetKind::IspHop) {
        return cur.target;
    }
    first_isp_hop()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn run(app: AppHandle, game: Running, name: String, stop: Arc<AtomicBool>, changes: Arc<Mutex<Vec<(u32, String)>>>, t0: Instant) {
    otx_monitor::sampling::below_normal_priority();
    let started_ms = now_ms();
    let Some(st) = app.try_state::<AppState>() else { return };

    // Frame capture through the Core (DXGI events of the game's process only).
    // A Benchmark Lab run owns the capture: don't restart it under the run.
    let capture = if st.bench.busy() {
        st.recorder.capture_taken.store(true, Ordering::Relaxed);
        Err(())
    } else {
        tauri::async_runtime::block_on(st.core.call(Request::StartCapture { target: game.process })).map_err(|_| ())
    };
    let first_frame_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let mut frame_note = capture
        .as_ref()
        .err()
        .map(|_| "No frame data: frame capture needs the OTX.GNG Core service, which was not running.".to_string());

    let ping = Arc::new(Mutex::new(PingState::default()));
    {
        let (app, stop, ping) = (app.clone(), stop.clone(), ping.clone());
        let pid = game.process.pid;
        std::thread::spawn(move || ping_thread(app, pid, stop, ping));
    }

    let mut mon = otx_monitor::Monitor::new();
    let mut samples: Vec<MatchSample> = Vec::new();
    let mut events: Vec<BgEvent> = Vec::new();
    let mut seen: Option<HashSet<u32>> = None;
    let mut net_prev: HashMap<u32, (u64, Instant)> = HashMap::new();
    let mut tick = 0u64;
    let mut game_cpu: Option<f32> = None;
    let game_exe = game.exe.to_ascii_lowercase();

    while !stop.load(Ordering::Relaxed) {
        let next = t0 + Duration::from_secs(tick + 1);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        tick += 1;
        let t_ms = t0.elapsed().as_millis() as u32;
        let m = mon.system();

        if tick.is_multiple_of(2) {
            let procs = mon.processes();
            game_cpu = procs
                .iter()
                .find(|g| g.processes.iter().any(|p| p.pid == game.process.pid))
                .map(|g| g.cpu);
            let now: HashSet<u32> = procs.iter().flat_map(|g| g.processes.iter().map(|p| p.pid)).collect();
            for g in &procs {
                let exe = g.exe.to_ascii_lowercase();
                if exe == game_exe || g.processes.iter().any(|p| p.pid == game.process.pid) {
                    continue;
                }
                let io = g.io_read_kbs + g.io_write_kbs;
                let mut push = |kind: BgKind, detail: String| {
                    events.push(BgEvent {
                        t_ms,
                        kind,
                        process: g.exe.clone(),
                        detail,
                    })
                };
                if DEFENDER.contains(&exe.as_str()) && (g.cpu >= 5.0 || io >= 5.0 * 1024.0) {
                    push(
                        BgKind::Defender,
                        format!("scanning: CPU {:.0}%, I/O {:.0} MB/s", g.cpu, io / 1024.0),
                    );
                } else if updaters().contains(&exe) && (g.cpu >= 1.0 || io >= 1024.0) {
                    push(BgKind::Update, format!("CPU {:.0}%, I/O {:.0} MB/s", g.cpu, io / 1024.0));
                } else {
                    if g.cpu >= CPU_EVENT_PCT && !g.protected {
                        push(BgKind::Cpu, format!("CPU {:.0}%", g.cpu));
                    }
                    if io >= IO_EVENT_KBS {
                        push(BgKind::Disk, format!("disk/file I/O {:.0} MB/s", io / 1024.0));
                    }
                }
                if let Some(seen) = &seen {
                    if updaters().contains(&exe) && g.processes.iter().any(|p| !seen.contains(&p.pid)) {
                        push(BgKind::Start, "started".into());
                    }
                }
            }
            seen = Some(now);

            if let Ok(Response::Traffic(t)) = tauri::async_runtime::block_on(st.core.call(Request::GetTraffic)) {
                for p in t.iter().filter(|p| p.pid != game.process.pid) {
                    let bytes = p.sent_bytes + p.recv_bytes;
                    if let Some((prev, at)) = net_prev.insert(p.pid, (bytes, Instant::now())) {
                        let rate = bytes.saturating_sub(prev) as f64 / at.elapsed().as_secs_f64().max(0.5);
                        if rate >= NET_EVENT_BPS {
                            let name = procs
                                .iter()
                                .find(|g| g.processes.iter().any(|r| r.pid == p.pid))
                                .map(|g| g.exe.clone())
                                .unwrap_or_else(|| format!("PID {}", p.pid));
                            events.push(BgEvent {
                                t_ms,
                                kind: BgKind::Net,
                                process: name,
                                detail: format!("{:.1} MB/s", rate / 1e6),
                            });
                        }
                    }
                }
            }
        }

        let ping_now = {
            let mut p = ping.lock().unwrap_or_else(|e| e.into_inner());
            let v = if p.fresh { p.last } else { None };
            p.fresh = false;
            v
        };
        samples.push(MatchSample {
            t_ms,
            cpu: m.cpu,
            game_cpu,
            busiest_core: m.per_core.iter().copied().fold(0.0, f32::max),
            gpu: m.gpu.as_ref().map(|g| g.d3),
            ram_available_pct: m.ram_available_mb as f32 * 100.0 / m.ram_total_mb.max(1) as f32,
            commit_pct: m.commit_mb as f32 * 100.0 / m.commit_limit_mb.max(1) as f32,
            hard_faults: m.hard_faults,
            disk_read_mbs: m.disk_read_mbs,
            disk_write_mbs: m.disk_write_mbs,
            disk_latency_ms: m.disk_latency_ms,
            ping_ms: ping_now,
        });
    }

    let duration = t0.elapsed();
    // Taken by Benchmark Lab: its run may still be measuring, so the capture isn't stopped here.
    let frames = if capture.is_ok() && !st.recorder.capture_taken.load(Ordering::Relaxed) {
        match tauri::async_runtime::block_on(st.core.call(Request::StopCapture)) {
            Ok(Response::Capture(ft)) => ft,
            _ => vec![],
        }
    } else {
        vec![]
    };
    let frames = if st.recorder.capture_taken.load(Ordering::Relaxed) {
        frame_note = Some("Frame data is missing: Benchmark Lab used the frame capture during this session.".into());
        vec![]
    } else {
        frames
    };
    if duration < MIN_SESSION {
        tracing::info!(secs = duration.as_secs(), "session too short; not saved");
        return;
    }

    let changes = std::mem::take(&mut *changes.lock().unwrap_or_else(|p| p.into_inner()));
    for (t, c) in &changes {
        events.push(BgEvent {
            t_ms: *t,
            kind: BgKind::Otx,
            process: "OTX.GNG".into(),
            detail: c.clone(),
        });
    }
    events.sort_by_key(|e| e.t_ms);
    let p = ping.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let raw = Raw {
        game_id: game.game_id.clone(),
        name,
        exe: game.exe.clone(),
        started_ms,
        duration_ms: duration.as_millis() as u64,
        samples,
        events,
        changes: changes.into_iter().map(|(_, c)| c).collect(),
        frame_times: frames,
        first_frame_ms,
        frame_note,
        ping_target: p.target.map(|ip| ip.to_string()),
        ping_target_kind: p.kind,
    };
    let rec = otx_sessions::build(raw, &otx_sessions::stats::Config::default());
    let (max_n, max_mb) = {
        let c = st.automation.config.lock().unwrap_or_else(|p| p.into_inner());
        (c.sessions_max, c.sessions_max_mb)
    };
    match st.recorder.with_store(|s| s.save(&rec, max_n, max_mb as u64 * 1024 * 1024)) {
        Ok(id) => {
            let mut summary = rec.summary.clone();
            summary.id = id;
            let _ = app.emit("session-recorded", summary);
        }
        Err(e) => tracing::warn!(error = %e, "could not save the session"),
    }
}

// ---- commands -------------------------------------------------------------------------------

#[tauri::command]
pub async fn sessions_list(state: tauri::State<'_, AppState>) -> Result<Vec<otx_sessions::MatchSummary>, String> {
    state.recorder.with_store(|s| s.list())
}

#[tauri::command]
pub async fn session_get(state: tauri::State<'_, AppState>, id: i64) -> Result<Option<otx_sessions::MatchRecord>, String> {
    state.recorder.with_store(|s| s.get(id)).map(|r| {
        r.map(|mut r| {
            r.frame_times.clear(); // the chart is enough for the UI; exports include every frame
            r
        })
    })
}

#[tauri::command]
pub async fn session_delete(state: tauri::State<'_, AppState>, id: i64) -> Result<bool, String> {
    state.recorder.with_store(|s| s.delete(id))
}

/// Writes the export next to the user's other downloads and returns the file path.
#[tauri::command]
pub async fn session_export(state: tauri::State<'_, AppState>, id: i64, format: String) -> Result<String, String> {
    let rec = state.recorder.with_store(|s| s.get(id))?.ok_or("This session no longer exists.")?;
    let (body, ext) = match format.as_str() {
        "json" => (otx_sessions::export::json(&rec), "json"),
        "csv" => (otx_sessions::export::csv(&rec), "csv"),
        "html" => (otx_sessions::export::html(&rec), "html"),
        _ => return Err("Unknown export format.".into()),
    };
    let dir = std::env::var_os("USERPROFILE")
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let safe: String = rec
        .summary
        .name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' })
        .collect();
    let path = dir.join(format!("OTX.GNG {} session {}.{ext}", safe.trim(), rec.summary.id));
    std::fs::write(&path, body).map_err(|e| format!("Could not save the export: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_ipv4_servers_are_pinged() {
        assert_eq!(public_v4("8.8.8.8:3074"), Some(Ipv4Addr::new(8, 8, 8, 8)));
        assert_eq!(public_v4("192.168.1.10:443"), None);
        assert_eq!(public_v4("127.0.0.1:80"), None);
        assert_eq!(public_v4("[2001:db8::1]:443"), None);
        assert_eq!(public_v4("not an address"), None);
    }

    #[test]
    fn updater_list_loads() {
        assert!(updaters().contains("tiworker.exe"));
        assert!(updaters().len() > WINDOWS_UPDATE.len());
    }
}
