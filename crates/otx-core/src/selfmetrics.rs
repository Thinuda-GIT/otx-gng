//! The Core's own cost (MASTER_PROMPT Step 2), read from its own process only.

use otx_protocol::CoreMetrics;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

static STARTED: OnceLock<Instant> = OnceLock::new();
/// Duration of the last background sample in µs (0 = none yet).
static LAST_SAMPLE_US: AtomicU32 = AtomicU32::new(0);

pub fn mark_start() {
    let _ = STARTED.set(Instant::now());
}

/// Records how long one background sample took.
pub fn record_sample(started: Instant) {
    let us = started.elapsed().as_micros().min(u32::MAX as u128) as u32;
    LAST_SAMPLE_US.store(us.max(1), Ordering::Relaxed);
}

/// CPU % of one core from CPU time and wall time (pure, tested).
pub fn avg_pct_of_core(cpu_ms: u64, wall_ms: u64) -> f32 {
    if wall_ms == 0 {
        0.0
    } else {
        (cpu_ms as f64 * 100.0 / wall_ms as f64) as f32
    }
}

pub fn collect() -> CoreMetrics {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let started = *STARTED.get_or_init(Instant::now);
    let wall_ms = started.elapsed().as_millis() as u64;
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    // SAFETY: GetCurrentProcess is a pseudo handle to OTX's own process; nothing else is opened.
    let cpu_ms = if unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) }.is_ok() {
        (ft(k) + ft(u)) / 10_000
    } else {
        0
    };
    let mut mem = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: `mem` is a PROCESS_MEMORY_COUNTERS_EX whose size is passed in `cb`.
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut mem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, mem.cb) };
    let last = LAST_SAMPLE_US.load(Ordering::Relaxed);
    CoreMetrics {
        uptime_s: wall_ms / 1000,
        cpu_time_ms: cpu_ms,
        cpu_avg_pct_of_core: avg_pct_of_core(cpu_ms, wall_ms),
        private_bytes: mem.PrivateUsage as u64,
        working_set_bytes: mem.WorkingSetSize as u64,
        last_sample_us: (last > 0).then_some(last),
        etw: vec![crate::etw::stats(crate::etw::NETWORK), crate::etw::stats(crate::etw::FRAMES)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_cpu_is_percent_of_one_core() {
        assert_eq!(avg_pct_of_core(0, 0), 0.0);
        assert_eq!(avg_pct_of_core(500, 1000), 50.0);
        assert!((avg_pct_of_core(3, 60_000) - 0.005).abs() < 1e-6);
    }

    /// Read-only: reads this test process's own counters.
    #[test]
    fn collects_own_process_metrics() {
        mark_start();
        record_sample(Instant::now());
        let m = collect();
        assert!(m.private_bytes > 0 && m.working_set_bytes > 0);
        assert!(m.last_sample_us.is_some());
        assert_eq!(m.etw.len(), 2);
    }
}
