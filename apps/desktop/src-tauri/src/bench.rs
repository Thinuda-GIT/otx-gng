//! Benchmark Lab runs (Step 12). A run captures the game's frame times through the Core (DXGI
//! Present events of that one process, as in Step 5), samples once a second whether the run was
//! fair (other apps' CPU, CPU limits, GPU throttling temperature, power source) and, for network
//! tests, pings the game's server (ICMP echo only; the first ISP hop when the game has no public
//! server). No handle to the game is opened. The UI drives the protocol (order, warm-up, hotkey) and
//! computes the A/B statistics; this module only measures.

use crate::AppState;
use otx_protocol::{ProcessRef, Request, Response};
use otx_sessions::ab::{quality_flags, BenchRun, RunMetrics, RunSample};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Bench {
    active: Mutex<Option<Active>>,
}

struct Active {
    stop: Arc<AtomicBool>,
    sampler: JoinHandle<Vec<RunSample>>,
    pinger: Option<JoinHandle<Vec<Option<f64>>>>,
    started: Instant,
}

fn sample_loop(pid: u32, stop: Arc<AtomicBool>) -> Vec<RunSample> {
    otx_monitor::sampling::below_normal_priority();
    let mut mon = otx_monitor::Monitor::new();
    let mut out = Vec::new();
    let t0 = Instant::now();
    let mut tick = 0u64;
    let mut game_cpu: Option<f32> = None;
    while !stop.load(Ordering::Relaxed) {
        tick += 1;
        let next = t0 + Duration::from_secs(tick);
        while Instant::now() < next {
            if stop.load(Ordering::Relaxed) {
                return out;
            }
            std::thread::sleep(Duration::from_millis(100).min(next.saturating_duration_since(Instant::now())));
        }
        let cpu = mon.system().cpu;
        if tick % 2 == 0 {
            game_cpu = mon
                .processes()
                .iter()
                .find(|g| g.processes.iter().any(|p| p.pid == pid))
                .map(|g| g.cpu);
        }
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

fn ping_loop(target: Option<Ipv4Addr>, stop: Arc<AtomicBool>) -> Vec<Option<f64>> {
    let Some(ip) = target.or_else(crate::recorder::first_isp_hop) else {
        return vec![];
    };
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

/// Starts one run: frame capture for `target`, the fairness sampler and, with `ping`, pings.
#[tauri::command]
pub async fn bench_run_start(state: tauri::State<'_, AppState>, target: ProcessRef, ping: bool) -> Result<(), String> {
    if state.bench.active.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
        return Err("A Benchmark Lab run is already being measured.".into());
    }
    if state.recorder.is_recording() {
        // One capture at a time: the session report says its frame data was taken by Benchmark Lab.
        state.recorder.capture_taken.store(true, Ordering::Relaxed);
    }
    match state.core.call(Request::StartCapture { target }).await {
        Ok(_) => {}
        Err(e) if e.link != otx_protocol::CoreLink::Connected => return Err("Frame capture needs the OTX.GNG Core service.".into()),
        Err(e) => return Err(e.message),
    }
    let server = if ping {
        match state.core.call(Request::GetTraffic).await {
            Ok(Response::Traffic(t)) => t
                .iter()
                .find(|p| p.pid == target.pid)
                .and_then(|p| p.top_remote.as_deref())
                .and_then(crate::recorder::public_v4),
            _ => None,
        }
    } else {
        None
    };
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let stop = stop.clone();
        std::thread::spawn(move || sample_loop(target.pid, stop))
    };
    let pinger = ping.then(|| {
        let stop = stop.clone();
        std::thread::spawn(move || ping_loop(server, stop))
    });
    *state.bench.active.lock().unwrap_or_else(|p| p.into_inner()) = Some(Active {
        stop,
        sampler,
        pinger,
        started: Instant::now(),
    });
    Ok(())
}

fn take(state: &AppState) -> Option<Active> {
    state.bench.active.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// Stops the threads and collects what they measured (they stop within about a second).
async fn join(a: Active) -> (Vec<RunSample>, Vec<Option<f64>>, f64) {
    a.stop.store(true, Ordering::Relaxed);
    let seconds = a.started.elapsed().as_secs_f64();
    tokio::task::spawn_blocking(move || {
        let samples = a.sampler.join().unwrap_or_default();
        let pings = a.pinger.map(|h| h.join().unwrap_or_default()).unwrap_or_default();
        (samples, pings, seconds)
    })
    .await
    .unwrap_or_default()
}

/// Ends the run and returns its metrics and any reasons it may not be fair.
#[tauri::command]
pub async fn bench_run_stop(state: tauri::State<'_, AppState>) -> Result<BenchRun, String> {
    let ft = match state.core.call(Request::StopCapture).await {
        Ok(Response::Capture(ft)) => Ok(ft),
        Ok(_) => Err("unexpected reply from the Core".to_string()),
        Err(e) => Err(e.message),
    };
    let a = take(&state).ok_or("No Benchmark Lab run is being measured.")?;
    let (samples, pings, seconds) = join(a).await;
    let metrics = RunMetrics::from_frames(&ft?, &otx_sessions::stats::Config::default()).with_pings(&pings);
    Ok(BenchRun {
        metrics,
        flags: quality_flags(&samples),
        seconds,
    })
}

/// Abandons a run (cancelled, or the game closed): stops everything and discards it.
#[tauri::command]
pub async fn bench_run_cancel(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let _ = state.core.call(Request::StopCapture).await;
    if let Some(a) = take(&state) {
        join(a).await;
    }
    Ok(())
}
