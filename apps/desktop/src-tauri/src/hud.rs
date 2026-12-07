//! Mini HUD driver (Step 13). Runs in the app's Rust side, so it keeps working while the main
//! window is closed to the tray. The HUD shows only while a game runs whose profile allows it,
//! only while that game's window is in front, and not while the user hid it with the hotkey.
//!
//! Sources, all read-only: frame times from the Core's DXGI capture (`PeekCapture`, which leaves a
//! session's or Benchmark Lab's capture alone), CPU and GPU use from system-wide counters, GPU
//! temperature from the driver, and ping as one ICMP echo a second to the game's server (or the
//! first internet hop). Nothing touches the game.

use crate::AppState;
use otx_protocol::{ProcessRef, Request, Response};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// Frame times asked for each update: enough for a 1% low (1,000 frames) above 50 FPS.
const FRAME_WINDOW_S: u32 = 20;
const TICK: Duration = Duration::from_millis(500);
const IDLE: Duration = Duration::from_secs(1);
/// CPU and GPU use every 2 s, GPU temperature every 10 s: reading them costs about 3 ms and
/// 12.5 ms here (measured), so the sampler stays near 0.3 % of one core (budget 0.5 % with the
/// window; PERF.md).
const SYSTEM_EVERY: u64 = 4;
const SENSORS_EVERY: u64 = 20;
/// After this many lost echoes in a row the game server is dropped for the first internet hop.
const SERVER_MISSES: u32 = 5;

#[derive(Default)]
pub struct HudState {
    /// Hidden with the hotkey for the game that runs now (cleared when the game changes).
    hidden: AtomicBool,
}

/// The hotkey: hide or show the HUD over the running game. Without a game whose profile allows
/// it, nothing is toggled; the UI says why nothing appeared.
pub fn toggle(app: &AppHandle) {
    let Some(st) = app.try_state::<AppState>() else { return };
    let allowed = {
        let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner());
        game.map(|g| allowed_for(&cfg, &g.game_id))
    };
    let hidden = if allowed == Some(true) {
        !st.hud.hidden.fetch_xor(true, Ordering::AcqRel)
    } else {
        st.hud.hidden.load(Ordering::Acquire)
    };
    let _ = app.emit("hud-toggled", (hidden, allowed));
    crate::tray::refresh(app);
}

/// For the tray item: (a running game allows the HUD, not hidden with the hotkey or the tray).
pub fn tray_state(app: &AppHandle) -> (bool, bool) {
    let Some(st) = app.try_state::<AppState>() else {
        return (false, false);
    };
    let allowed = {
        let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner());
        game.is_some_and(|g| allowed_for(&cfg, &g.game_id))
    };
    (allowed, !st.hud.hidden.load(Ordering::Acquire))
}

fn allowed_for(cfg: &crate::automation::AutoConfig, game_id: &str) -> bool {
    cfg.extras.get(game_id).is_some_and(|e| e.hud)
}

/// One echo a second: to the game's server when it has one and answers, else to the first
/// internet hop (labelled "ISP ping" on the HUD). The server is looked up again every 30 s.
struct Pinger {
    stop: Arc<AtomicBool>,
    /// (ms, measured to the first hop rather than the game server)
    last: Arc<Mutex<Option<(f32, bool)>>>,
}

impl Pinger {
    fn start(app: AppHandle, pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let last = Arc::new(Mutex::new(None));
        let (s, l) = (stop.clone(), last.clone());
        std::thread::spawn(move || {
            otx_monitor::sampling::below_normal_priority();
            let mut server: Option<Ipv4Addr> = None;
            let mut misses = 0u32;
            let mut server_looked: Option<Instant> = None;
            let mut hop: Option<Ipv4Addr> = None;
            let mut hop_looked: Option<Instant> = None;
            let echo = |ip| match otx_net::probe::echo(ip, 128, 32, false, 900, None) {
                otx_net::probe::Reply::Echo(ms) => Some(ms as f32),
                _ => None,
            };
            while !s.load(Ordering::Relaxed) {
                let t0 = Instant::now();
                if server.is_none() && server_looked.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
                    server_looked = Some(Instant::now());
                    server = server_of(&app, pid);
                    misses = 0;
                }
                let reading = if let Some(ip) = server {
                    let ms = echo(ip);
                    misses = if ms.is_some() { 0 } else { misses + 1 };
                    if misses >= SERVER_MISSES {
                        server = None; // ignores ICMP: use the hop until the next lookup
                    }
                    ms.map(|m| (m, false))
                } else {
                    if hop.is_none() && hop_looked.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                        hop_looked = Some(Instant::now());
                        hop = crate::recorder::first_isp_hop();
                    }
                    hop.and_then(echo).map(|m| (m, true))
                };
                if s.load(Ordering::Relaxed) {
                    break;
                }
                *l.lock().unwrap_or_else(|p| p.into_inner()) = reading;
                std::thread::sleep(Duration::from_secs(1).saturating_sub(t0.elapsed()));
            }
        });
        Pinger { stop, last }
    }

    fn last(&self) -> Option<(f32, bool)> {
        *self.last.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl Drop for Pinger {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn server_of(app: &AppHandle, pid: u32) -> Option<Ipv4Addr> {
    let st = app.try_state::<AppState>()?;
    match tauri::async_runtime::block_on(st.core.call(Request::GetTraffic)) {
        Ok(Response::Traffic(t)) => t
            .iter()
            .find(|p| p.pid == pid)
            .and_then(|p| p.top_remote.as_deref())
            .and_then(crate::recorder::public_v4),
        _ => None,
    }
}

/// Everything that exists only while the HUD is active for one game.
struct Active {
    hud: otx_hud::Hud,
    monitor: otx_monitor::Monitor,
    pinger: Pinger,
    tick: u64,
    cpu: Option<f32>,
    gpu: Option<f32>,
    gpu_temp: Option<f32>,
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        otx_monitor::sampling::below_normal_priority();
        let mut active: Option<Active> = None;
        let mut peeking = false;
        let mut last_game: Option<ProcessRef> = None;
        let mut last_allowed = false;
        loop {
            std::thread::sleep(if active.is_some() { TICK } else { IDLE });
            let Some(st) = app.try_state::<AppState>() else { continue };
            let game = st.automation.current.lock().unwrap_or_else(|p| p.into_inner()).clone();
            let now_game = game.as_ref().map(|g| g.process);
            if now_game != last_game {
                // A new game (or none): the hotkey's "hidden" was for the old one; its capture ends.
                st.hud.hidden.store(false, Ordering::Release);
                crate::tray::refresh(&app);
                if peeking {
                    let _ = tauri::async_runtime::block_on(st.core.call(Request::EndPeek));
                    peeking = false;
                }
                active = None;
                last_game = now_game;
            }
            let (allowed, look) = {
                let cfg = st.automation.config.lock().unwrap_or_else(|p| p.into_inner());
                (game.as_ref().is_some_and(|g| allowed_for(&cfg, &g.game_id)), cfg.hud)
            };
            if allowed != last_allowed {
                last_allowed = allowed; // the tray's Mini HUD item follows the profile's allow
                crate::tray::refresh(&app);
            }
            let wanted = game.filter(|_| allowed && !st.hud.hidden.load(Ordering::Acquire));
            let Some(g) = wanted else {
                if peeking {
                    let _ = tauri::async_runtime::block_on(st.core.call(Request::EndPeek));
                    peeking = false;
                }
                active = None; // closes the window and stops pinging
                continue;
            };
            if active.is_none() {
                match otx_hud::Hud::start() {
                    Ok(hud) => {
                        let mut monitor = otx_monitor::Monitor::new();
                        let _ = monitor.system(); // baseline: the next sample covers one tick
                        active = Some(Active {
                            hud,
                            monitor,
                            pinger: Pinger::start(app.clone(), g.process.pid),
                            tick: 0,
                            cpu: None,
                            gpu: None,
                            gpu_temp: None,
                        });
                    }
                    Err(e) => {
                        tracing::warn!("Mini HUD: {e}");
                        continue;
                    }
                }
            }
            let Some(a) = active.as_mut() else { continue };
            a.tick += 1;
            let frames = match tauri::async_runtime::block_on(st.core.call(Request::PeekCapture {
                target: g.process,
                seconds: FRAME_WINDOW_S,
            })) {
                Ok(Response::Capture(ft)) => {
                    peeking = true;
                    ft
                }
                _ => vec![],
            };
            let live = otx_sessions::stats::live(&frames);
            if a.tick % SYSTEM_EVERY == 1 {
                let s = a.monitor.system();
                a.cpu = Some(s.cpu);
                a.gpu = s.gpu.map(|e| e.d3);
            }
            if a.tick % SENSORS_EVERY == 1 {
                a.gpu_temp = a
                    .monitor
                    .sensors(None)
                    .gpus
                    .iter()
                    .filter_map(|x| x.temperature_c)
                    .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));
            }
            let values = otx_hud::Values {
                fps: live.fps,
                low1_fps: live.low1_fps,
                frame_ms: live.frame_ms,
                cpu_pct: a.cpu,
                gpu_pct: a.gpu,
                gpu_temp_c: a.gpu_temp,
                ping_ms: a.pinger.last().map(|p| p.0),
                ping_is_hop: a.pinger.last().is_some_and(|p| p.1),
            };
            // Exclusive full screen: a topmost window over it can make the game drop out of full
            // screen, so the HUD stays hidden there.
            let monitor = if crate::foreground::d3d_exclusive() {
                None
            } else {
                otx_hud::game_monitor(g.process.pid)
            };
            a.hud.update(values, look.style, look.corner, monitor);
        }
    });
}
