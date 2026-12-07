//! Frame-time capture from Windows' own DXGI events (Microsoft-Windows-DXGI, Present_Start), the
//! same source PresentMon builds on. Nothing is injected and the game is never opened; we only
//! record when the target process calls Present.
//!
//! Limits (shown in the UI): this measures the interval between Present calls (CPU-side frame
//! pacing), not the moment frames reach the display; DirectX 9, OpenGL and Vulkan games that do
//! not use DXGI produce no events.

use ferrisetw::provider::Provider;
use ferrisetw::schema_locator::SchemaLocator;
use ferrisetw::trace::UserTrace;
use ferrisetw::EventRecord;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

const DXGI: &str = "CA11C036-0102-4A2D-A6AD-F03CFED5D3C9";
/// Present_Start and PresentMultiplaneOverlay_Start.
const PRESENT_EVENTS: [u16; 2] = [42, 55];

static TARGET: AtomicU32 = AtomicU32::new(0);
static STAMPS: Mutex<Vec<i64>> = Mutex::new(Vec::new());
static TRACE: Mutex<Option<UserTrace>> = Mutex::new(None);
/// The running capture was started by `peek` (Mini HUD) only: it keeps just the last
/// `PEEK_MAX_S` seconds and `end_peek` may stop it. `start` (sessions, Benchmark Lab) clears it.
static LIVE_ONLY: AtomicBool = AtomicBool::new(false);
pub const PEEK_MAX_S: u32 = 30;
/// Timestamps are 100 ns ticks (see `frame_times`).
const TICKS_PER_S: i64 = 10_000_000;

fn callback(record: &EventRecord, _: &SchemaLocator) {
    let target = TARGET.load(Ordering::Relaxed);
    if target != 0 && record.process_id() == target && PRESENT_EVENTS.contains(&record.event_id()) {
        let mut s = STAMPS.lock().unwrap_or_else(|e| e.into_inner());
        if s.len() < 2_000_000 {
            s.push(record.raw_timestamp());
        }
    }
}

pub fn start(pid: u32) -> Result<(), String> {
    stop_trace();
    STAMPS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    TARGET.store(pid, Ordering::Relaxed);
    let trace = crate::etw::start(crate::etw::FRAMES, || Provider::by_guid(DXGI).add_callback(callback).build())
        .map_err(|e| format!("could not start frame capture: {e}"))?;
    *TRACE.lock().unwrap_or_else(|e| e.into_inner()) = Some(trace);
    LIVE_ONLY.store(false, Ordering::Relaxed);
    Ok(())
}

/// Frame times of the last `seconds` of `pid`'s capture, leaving it running. With no capture
/// running, starts a live-only one for `pid` (if `alive()`), which has no frames yet.
pub fn peek(pid: u32, seconds: u32, alive: impl FnOnce() -> bool) -> Result<Vec<f32>, String> {
    let running = TRACE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if !running {
        if !alive() {
            return Err("The game is no longer running.".into());
        }
        start(pid)?;
        LIVE_ONLY.store(true, Ordering::Relaxed);
        return Ok(vec![]);
    }
    if TARGET.load(Ordering::Relaxed) != pid {
        return Ok(vec![]); // another process is being measured: never take its capture
    }
    let mut s = STAMPS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(window(&mut s, seconds, LIVE_ONLY.load(Ordering::Relaxed)))
}

/// The last `seconds` of stamps as frame times; a live-only capture also forgets older stamps.
fn window(stamps: &mut Vec<i64>, seconds: u32, live_only: bool) -> Vec<f32> {
    let Some(&last) = stamps.iter().max() else { return vec![] };
    if live_only {
        let keep_from = last - PEEK_MAX_S as i64 * TICKS_PER_S;
        stamps.retain(|&t| t >= keep_from);
    }
    let from = last - seconds as i64 * TICKS_PER_S;
    let recent: Vec<i64> = stamps.iter().copied().filter(|&t| t >= from).collect();
    frame_times(&recent)
}

/// Stops the capture if only the Mini HUD was using it.
pub fn end_peek() {
    if LIVE_ONLY.swap(false, Ordering::Relaxed) {
        stop();
    }
}

fn stop_trace() {
    if let Some(t) = TRACE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = t.stop();
    }
}

/// Stops and returns frame times in milliseconds.
pub fn stop() -> Vec<f32> {
    stop_trace();
    TARGET.store(0, Ordering::Relaxed);
    let stamps = std::mem::take(&mut *STAMPS.lock().unwrap_or_else(|e| e.into_inner()));
    frame_times(&stamps)
}

/// Intervals between consecutive presents (100 ns ticks → ms); gaps over 1 s (alt-tab, loading)
/// are dropped so they do not distort the statistics.
pub fn frame_times(stamps: &[i64]) -> Vec<f32> {
    let mut s = stamps.to_vec();
    s.sort_unstable();
    s.windows(2)
        .map(|w| (w[1] - w[0]) as f32 / 10_000.0)
        .filter(|ms| *ms > 0.0 && *ms < 1000.0)
        .collect()
}

#[cfg(test)]
mod tests {
    /// Needs elevation: `cargo test -p otx-core -- --ignored capture_live --nocapture`.
    #[test]
    #[ignore]
    fn capture_live() {
        let procs = otx_monitor::nt::processes().unwrap();
        let mut any = false;
        for name in ["msedgewebview2.exe", "chrome.exe", "dwm.exe", "claude.exe"] {
            for p in procs.iter().filter(|p| p.name.eq_ignore_ascii_case(name)).take(6) {
                super::start(p.pid).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let ft = super::stop();
                if !ft.is_empty() {
                    let avg = ft.iter().sum::<f32>() / ft.len() as f32;
                    println!(
                        "{name} pid {}: {} frames, avg {:.2} ms ({:.0} fps)",
                        p.pid,
                        ft.len(),
                        avg,
                        1000.0 / avg
                    );
                    any = true;
                }
            }
        }
        assert!(any, "no DXGI presents captured from any candidate process");
    }

    /// Runs the test game under capture; None when its window was covered (Windows throttles an
    /// occluded window, so the run says nothing about OTX).
    fn run_testgame(args: &[&str]) -> Option<(Vec<f32>, serde_json::Value)> {
        let exe = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("otx-testgame.exe");
        assert!(exe.exists(), "build it first: cargo build -p otx-testgame ({})", exe.display());
        let child = std::process::Command::new(&exe)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        super::start(child.id()).unwrap();
        let out = child.wait_with_output().unwrap();
        let ft = super::stop();
        let report: serde_json::Value = serde_json::from_slice(out.stdout.trim_ascii()).unwrap();
        println!("{report}: captured {} frames", ft.len());
        if report["occluded"].as_u64().unwrap_or(0) > 0 {
            eprintln!("manual: the test window was covered and Windows throttled it; see MANUAL_CHECKS.md");
            return None;
        }
        Some((ft, report))
    }

    /// Step 5 "Done when" (frames): average FPS within ±3 % of the test game's cap, and deliberate
    /// hitches counted as stutters. Needs elevation for ETW, so it runs on CI
    /// (`OTX_ALLOW_SYSTEM_CHANGES=1`, after `cargo build -p otx-testgame`).
    #[test]
    fn testgame_cap_and_hitches() {
        if !crate::platform::system_changes_allowed() {
            eprintln!("skipped: needs elevation; CI sets OTX_ALLOW_SYSTEM_CHANGES=1");
            return;
        }
        let cfg = otx_sessions::stats::Config::default();
        if let Some((ft, _)) = run_testgame(&["--fps", "60", "--duration", "10"]) {
            let s = otx_sessions::stats::frame_stats(&ft, &cfg);
            let avg = s.avg_fps.unwrap();
            assert!(
                (avg - 60.0).abs() / 60.0 <= 0.03,
                "average {avg:.2} FPS is not within 3 % of the 60 FPS cap"
            );
        }
        if let Some((ft, report)) = run_testgame(&["--fps", "60", "--duration", "13", "--hitch-every", "2", "--hitch-ms", "100"]) {
            let s = otx_sessions::stats::frame_stats(&ft, &cfg);
            // Hitches at 2, 4, … 12 s; the one at 2 s may fall inside the 2 s warm-up.
            let hitches = report["hitches"].as_u64().unwrap() as usize;
            let n = s.stutter_at_ms.len();
            assert!(n + 1 >= hitches && n <= hitches, "{n} stutters counted for {hitches} hitches");
        }
    }

    /// Step 12 "Done when": Benchmark Lab's protocol and statistics end to end with the test game.
    /// Interleaved runs (A B B A …), 4 per side after a warm-up run that doesn't count. The same
    /// frame cap on both sides must give "No measurable difference"; a 60 → 90 FPS cap must give
    /// "Better" on average FPS (and "Worse" the other way round). CI only (elevated, see above).
    #[test]
    fn testgame_benchmark_lab_ab() {
        use otx_sessions::ab::{compare, order, AbVerdict, Metric, RunMetrics, TestKind};
        if !crate::platform::system_changes_allowed() {
            eprintln!("skipped: needs elevation; CI sets OTX_ALLOW_SYSTEM_CHANGES=1");
            return;
        }
        let cfg = otx_sessions::stats::Config::default();
        // A run the capture missed (occluded window) is repeated, like a zero-frame run in the app.
        // In CI a run that never captures fails the test, so the "Done when" checks can't be skipped.
        let measure = |fps: u32| -> Option<RunMetrics> {
            let fps = fps.to_string();
            let m =
                (0..3).find_map(|_| run_testgame(&["--fps", &fps, "--duration", "6"]).map(|(ft, _)| RunMetrics::from_frames(&ft, &cfg)));
            assert!(
                m.is_some() || std::env::var_os("CI").is_none(),
                "the test game's frames were never captured"
            );
            m
        };
        for (fps_b, want) in [(60, AbVerdict::NoDifference), (90, AbVerdict::Better)] {
            let _warm_up = measure(60);
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for side in order(4, true) {
                let Some(m) = measure(if side == 'A' { 60 } else { fps_b }) else {
                    return; // occluded on a local machine: says nothing (manual check)
                };
                if side == 'A' {
                    a.push(m)
                } else {
                    b.push(m)
                }
            }
            let r = compare(&a, &b, TestKind::Fps, Metric::AvgFps);
            println!("60 vs {fps_b} FPS: {:?} {:?}", r.verdict, r.metrics[0]);
            assert_eq!(r.verdict, want, "60 vs {fps_b} FPS cap");
            if want == AbVerdict::Better {
                assert_eq!(compare(&b, &a, TestKind::Fps, Metric::AvgFps).verdict, AbVerdict::Worse);
            }
        }
    }

    #[test]
    fn peek_window_keeps_only_recent_stamps_when_live_only() {
        // 40 s of 100 FPS (100 000 ticks apart).
        let mut stamps: Vec<i64> = (0..4000).map(|i| i * 100_000).collect();
        let ft = super::window(&mut stamps, 1, false);
        assert_eq!(ft.len(), 100);
        assert_eq!(stamps.len(), 4000, "a session's capture is never trimmed");
        let ft = super::window(&mut stamps, 20, true);
        assert_eq!(ft.len(), 2000);
        assert_eq!(stamps.len(), 3001, "live-only keeps the last 30 s");
        assert!(super::window(&mut Vec::new(), 5, true).is_empty());
    }

    #[test]
    fn frame_time_math() {
        // 60 fps = 166 667 ticks apart; a 2 s pause is dropped.
        let stamps = [0, 166_667, 333_334, 20_333_334, 20_500_001];
        let ft = super::frame_times(&stamps);
        assert_eq!(ft.len(), 3);
        assert!((ft[0] - 16.6667).abs() < 0.01);
    }
}
