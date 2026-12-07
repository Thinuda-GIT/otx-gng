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
/// Held for every start, stop and peek: the Core serves requests in parallel, and "is a capture
/// running? then start one" must not interleave with a session's or Benchmark Lab's start.
static CONTROL: Mutex<()> = Mutex::new(());
/// The running capture was started by `peek` (Mini HUD) only: it keeps just the last
/// `PEEK_MAX_S` seconds and `end_peek` may stop it. `start` (sessions, Benchmark Lab) clears it.
/// Only changed with `CONTROL` held.
static LIVE_ONLY: AtomicBool = AtomicBool::new(false);
/// The newest frame older than this means the game stopped presenting: no live numbers.
const STALE_TICKS: i64 = 15_000_000;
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

fn control() -> std::sync::MutexGuard<'static, ()> {
    CONTROL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts a capture of `pid` for a session or a Benchmark Lab run (it owns the capture).
pub fn start(pid: u32) -> Result<(), String> {
    let _c = control();
    start_locked(pid, false)
}

fn start_locked(pid: u32, live_only: bool) -> Result<(), String> {
    stop_trace();
    STAMPS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    TARGET.store(pid, Ordering::Relaxed);
    LIVE_ONLY.store(live_only, Ordering::Relaxed);
    let trace = crate::etw::start(crate::etw::FRAMES, || Provider::by_guid(DXGI).add_callback(callback).build())
        .map_err(|e| format!("could not start frame capture: {e}"))?;
    *TRACE.lock().unwrap_or_else(|e| e.into_inner()) = Some(trace);
    Ok(())
}

/// Frame times of the last `seconds` of `pid`'s capture, leaving it running. With no capture
/// running, starts a live-only one for `pid` (if `alive()`), which has no frames yet. Empty when
/// the game stopped presenting (the HUD then shows "—", not old numbers).
pub fn peek(pid: u32, seconds: u32, alive: impl FnOnce() -> bool) -> Result<Vec<f32>, String> {
    let _c = control();
    let running = TRACE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if !running {
        if !alive() {
            return Err("The game is no longer running.".into());
        }
        start_locked(pid, true)?;
        return Ok(vec![]);
    }
    if TARGET.load(Ordering::Relaxed) != pid {
        return Ok(vec![]); // another process is being measured: never take its capture
    }
    let mut s = STAMPS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(window(&mut s, seconds, LIVE_ONLY.load(Ordering::Relaxed), now_ticks()))
}

/// System time in 100 ns ticks, the same clock as the event timestamps.
fn now_ticks() -> Option<i64> {
    // SAFETY: a plain query.
    let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime() };
    Some(((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64) as i64)
}

/// How far back to look past an out-of-order stamp before stopping (events arrive almost in order).
const DISORDER: usize = 64;

/// The last `seconds` of stamps as frame times; a live-only capture also forgets older stamps.
/// Walks back from the newest stamp, so a long session's buffer isn't scanned twice a second.
/// `now` (same clock): an old newest frame means the game stopped presenting (empty).
fn window(stamps: &mut Vec<i64>, seconds: u32, live_only: bool, now: Option<i64>) -> Vec<f32> {
    let n = stamps.len();
    let Some(&last) = stamps[n.saturating_sub(DISORDER)..].iter().max() else {
        return vec![];
    };
    // Only trust `now` when it is on the same clock (within a day of the stamps).
    if let Some(now) = now.filter(|t| (t - last).abs() < 864_000_000_000) {
        if now - last > STALE_TICKS {
            return vec![];
        }
    }
    let first_at_or_after = |from: i64, s: &[i64]| {
        let (mut start, mut below) = (s.len(), 0usize);
        for i in (0..s.len()).rev() {
            if s[i] >= from {
                start = i;
                below = 0;
            } else {
                below += 1;
                if below >= DISORDER {
                    break;
                }
            }
        }
        start
    };
    if live_only {
        let cut = first_at_or_after(last - PEEK_MAX_S as i64 * TICKS_PER_S, stamps);
        stamps.drain(..cut);
    }
    let from = last - seconds as i64 * TICKS_PER_S;
    let i = first_at_or_after(from, stamps);
    let recent: Vec<i64> = stamps[i..].iter().copied().filter(|&t| t >= from).collect();
    frame_times(&recent)
}

/// Stops the capture if only the Mini HUD was using it.
pub fn end_peek() {
    let _c = control();
    if LIVE_ONLY.swap(false, Ordering::Relaxed) {
        stop_locked();
    }
}

fn stop_trace() {
    if let Some(t) = TRACE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = t.stop();
    }
}

/// Stops and returns frame times in milliseconds.
pub fn stop() -> Vec<f32> {
    let _c = control();
    stop_locked()
}

fn stop_locked() -> Vec<f32> {
    LIVE_ONLY.store(false, Ordering::Relaxed);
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

    /// A session's start and a Mini HUD peek at the same moment: the session's capture must never
    /// end up marked live-only (which would trim it and let the HUD stop it). CI only (elevated).
    #[test]
    fn concurrent_start_and_peek_keep_the_owner() {
        use std::sync::atomic::Ordering;
        if !crate::platform::system_changes_allowed() {
            eprintln!("skipped: needs elevation; CI sets OTX_ALLOW_SYSTEM_CHANGES=1");
            return;
        }
        let pid = std::process::id();
        for _ in 0..20 {
            let a = std::thread::spawn(move || super::start(pid));
            let b = std::thread::spawn(move || super::peek(pid, 5, || true));
            a.join().unwrap().expect("start");
            let _ = b.join().unwrap();
            assert!(
                !super::LIVE_ONLY.load(Ordering::Relaxed),
                "a session's capture was marked live-only"
            );
            super::end_peek();
            assert!(super::TRACE.lock().unwrap().is_some(), "end_peek stopped the session's capture");
            super::stop();
        }
    }

    #[test]
    fn peek_window_keeps_only_recent_stamps_when_live_only() {
        // 40 s of 100 FPS (100 000 ticks apart).
        let mut stamps: Vec<i64> = (0..4000).map(|i| i * 100_000).collect();
        let now = Some(3999 * 100_000 + 5_000_000); // half a second after the newest frame
        let ft = super::window(&mut stamps, 1, false, now);
        assert_eq!(ft.len(), 100);
        assert_eq!(stamps.len(), 4000, "a session's capture is never trimmed");
        let ft = super::window(&mut stamps, 20, true, now);
        assert_eq!(ft.len(), 2000);
        assert_eq!(stamps.len(), 3001, "live-only keeps the last 30 s");
        assert!(super::window(&mut Vec::new(), 5, true, now).is_empty());
        // The game stopped presenting 2 s ago: no numbers, rather than the last second's.
        assert!(super::window(&mut stamps, 1, false, Some(3999 * 100_000 + 20_000_000)).is_empty());
        // A clock that isn't the stamps' clock is ignored.
        assert_eq!(super::window(&mut stamps, 1, false, Some(i64::MAX / 2)).len(), 100);
        // Slightly out-of-order stamps are still all found.
        let mut shuffled: Vec<i64> = (0..1000).map(|i| i * 100_000).collect();
        shuffled.swap(990, 995);
        assert_eq!(super::window(&mut shuffled, 1, false, None).len(), 100);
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
