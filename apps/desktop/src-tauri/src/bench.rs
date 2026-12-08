//! Benchmark Lab runs (Step 12). A run captures the game's frame times through the Core (DXGI
//! Present events of that one process, as in Step 5), samples once a second whether the run was
//! fair (other apps' CPU, CPU limits, GPU throttling temperature, power source) and, for network
//! tests, pings the game's server (ICMP echo only; the first ISP hop when the game has no public
//! server). No handle to the game is opened. The UI drives the protocol (order, warm-up, hotkey) and
//! computes the A/B statistics; this module only measures.

use crate::AppState;
use otx_protocol::{ProcessRef, Request, Response};
use otx_sessions::ab::{quality_flags, trim_to, BenchRun, RunMetrics, RunSample};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Bench {
    active: Mutex<Option<Active>>,
    /// Set from the moment a run starts starting until it is stopped or cancelled: the frame
    /// capture belongs to Benchmark Lab, so the session recorder and the FPS probe leave it alone.
    busy: AtomicBool,
}

impl Bench {
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
}

struct Active {
    stop: Arc<AtomicBool>,
    sampler: JoinHandle<Vec<RunSample>>,
    pinger: Option<JoinHandle<Vec<Option<f64>>>>,
    started: Instant,
    /// The run's length; frames, samples and pings after it are not counted.
    seconds: f64,
}

fn sample_loop(pid: u32, stop: Arc<AtomicBool>) -> Vec<RunSample> {
    otx_monitor::sampling::below_normal_priority();
    let mut mon = otx_monitor::Monitor::new();
    let mut out = Vec::new();
    let t0 = Instant::now();
    let mut tick = 0u64;
    // Baselines, so the first sample measures one second like the others (the first call of each
    // returns 0 % for everything).
    let _ = mon.system();
    let _ = mon.processes();
    while !stop.load(Ordering::Relaxed) {
        tick += 1;
        let next = t0 + Duration::from_secs(tick);
        while Instant::now() < next {
            if stop.load(Ordering::Relaxed) {
                return out;
            }
            std::thread::sleep(Duration::from_millis(100).min(next.saturating_duration_since(Instant::now())));
        }
        // Total and game CPU over the same second.
        let cpu = mon.system().cpu;
        let game_cpu = mon
            .processes()
            .iter()
            .find(|g| g.processes.iter().any(|p| p.pid == pid))
            .map(|g| g.cpu);
        let s = mon.sensors(None);
        out.push(RunSample {
            cpu,
            game_cpu,
            cpu_limit_pct: s.cpu.performance_limit_pct,
            gpu_at_throttle_temp: s
                .gpus
                .iter()
                .any(|g| matches!((g.temperature_c, g.temperature_warning_c), (Some(t), Some(w)) if w > 0.0 && t >= w)),
            on_battery: otx_sysinfo::power_info().ok().map(|p| p.on_battery),
        });
    }
    out
}

fn ping_loop(ip: Ipv4Addr, stop: Arc<AtomicBool>) -> Vec<Option<f64>> {
    let mut out = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        out.push(match otx_net::probe::echo(ip, 128, 32, false, 1000, None) {
            otx_net::probe::Reply::Echo(ms) => Some(ms),
            _ => None,
        });
        std::thread::sleep(Duration::from_secs(1).saturating_sub(started.elapsed()));
    }
    out
}

/// Starts one run of `seconds`: frame capture for `target`, the fairness sampler and, with `ping`,
/// pings. `ping_target` is the address the test's earlier runs pinged (every run of a test pings
/// the same one); without it the game's server is used, else the first ISP hop. Returns the
/// address pinged.
#[tauri::command]
pub async fn bench_run_start(
    state: tauri::State<'_, AppState>,
    target: ProcessRef,
    ping: bool,
    ping_target: Option<String>,
    seconds: f64,
) -> Result<Option<String>, String> {
    if !(1.0..=600.0).contains(&seconds) {
        return Err("A run lasts 1 to 600 seconds.".into());
    }
    if state.bench.busy.swap(true, Ordering::AcqRel) {
        return Err("A Benchmark Lab run is already being measured.".into());
    }
    match start(&state, target, ping, ping_target, seconds).await {
        Ok(ip) => Ok(ip),
        Err(e) => {
            state.bench.busy.store(false, Ordering::Release);
            Err(e)
        }
    }
}

async fn start(
    state: &AppState,
    target: ProcessRef,
    ping: bool,
    ping_target: Option<String>,
    seconds: f64,
) -> Result<Option<String>, String> {
    let ip = if ping {
        let ip = match ping_target {
            Some(s) => Some(s.parse::<Ipv4Addr>().map_err(|_| "Bad ping address.".to_string())?),
            None => {
                let server = match state.core.call(Request::GetTraffic).await {
                    Ok(Response::Traffic(t)) => t
                        .iter()
                        .find(|p| p.pid == target.pid)
                        .and_then(|p| p.top_remote.as_deref())
                        .and_then(crate::recorder::public_v4),
                    _ => None,
                };
                match server {
                    Some(s) => Some(s),
                    None => tokio::task::spawn_blocking(crate::recorder::first_isp_hop).await.ok().flatten(),
                }
            }
        };
        Some(ip.ok_or("No address to ping: the game has no server connection and no internet hop answered.")?)
    } else {
        None
    };
    match state.core.call(Request::StartCapture { target }).await {
        Ok(_) => {}
        Err(e) if e.link != otx_protocol::CoreLink::Connected => return Err("Frame capture needs the OTX.GNG Core service.".into()),
        Err(e) => return Err(e.message),
    }
    if state.recorder.is_recording() {
        // One capture at a time: the session report says its frame data was taken by Benchmark Lab.
        state.recorder.capture_taken.store(true, Ordering::Relaxed);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let stop = stop.clone();
        std::thread::spawn(move || sample_loop(target.pid, stop))
    };
    let pinger = ip.map(|ip| {
        let stop = stop.clone();
        std::thread::spawn(move || ping_loop(ip, stop))
    });
    *state.bench.active.lock().unwrap_or_else(|p| p.into_inner()) = Some(Active {
        stop,
        sampler,
        pinger,
        started: Instant::now(),
        seconds,
    });
    Ok(ip.map(|i| i.to_string()))
}

fn take(state: &AppState) -> Option<Active> {
    let a = state.bench.active.lock().unwrap_or_else(|p| p.into_inner()).take();
    if a.is_some() {
        state.bench.busy.store(false, Ordering::Release);
    }
    a
}

/// Stops the threads and collects what they measured (they stop within about a second).
/// Only the run's own `seconds` count, however late the stop came (the UI's timer can be slowed
/// while the game is in front).
async fn join(a: Active) -> (Vec<RunSample>, Vec<Option<f64>>, f64, f64) {
    a.stop.store(true, Ordering::Relaxed);
    let elapsed = a.started.elapsed().as_secs_f64();
    let limit = a.seconds;
    let n = limit.ceil() as usize;
    tokio::task::spawn_blocking(move || {
        let mut samples = a.sampler.join().unwrap_or_default();
        let mut pings = a.pinger.map(|h| h.join().unwrap_or_default()).unwrap_or_default();
        samples.truncate(n);
        pings.truncate(n);
        (samples, pings, elapsed, limit)
    })
    .await
    .unwrap_or_default()
}

/// Ends the run and returns its metrics and any reasons it may not be fair.
#[tauri::command]
pub async fn bench_run_stop(state: tauri::State<'_, AppState>) -> Result<BenchRun, String> {
    let a = take(&state).ok_or("No Benchmark Lab run is being measured.")?;
    let ft = match state.core.call(Request::StopCapture).await {
        Ok(Response::Capture(ft)) => Ok(ft),
        Ok(_) => Err("unexpected reply from the Core".to_string()),
        Err(e) => Err(e.message),
    };
    let (samples, pings, elapsed, limit) = join(a).await;
    if elapsed + 0.5 < limit {
        return Err("The run was stopped before its time: it doesn't count.".into());
    }
    let ft = trim_to(&ft?, limit);
    let metrics = RunMetrics::from_frames(&ft, &otx_sessions::stats::Config::default()).with_pings(&pings);
    Ok(BenchRun {
        metrics,
        flags: quality_flags(&samples),
        seconds: limit.min(elapsed),
    })
}

/// Abandons a run (cancelled, or the game closed): stops everything and discards it.
#[tauri::command]
pub async fn bench_run_cancel(state: tauri::State<'_, AppState>) -> Result<(), String> {
    // Only a capture Benchmark Lab started is stopped: a session recording keeps its own.
    if let Some(a) = take(&state) {
        let _ = state.core.call(Request::StopCapture).await;
        join(a).await;
    }
    Ok(())
}
