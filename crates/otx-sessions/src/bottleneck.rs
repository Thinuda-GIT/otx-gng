//! Bottleneck Analyzer (MASTER_PROMPT Step 6). Runs over a window: the last 30 s live, or a whole
//! session. The same rules exist in TypeScript (`apps/desktop/src/lib/bottleneck.ts`) for the live
//! view; both are tested against `data/bottleneck_fixtures.json`, so they cannot drift apart.
//!
//! Every threshold is a named constant and is shown to the player in "How we decided".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const MIN_SAMPLES: usize = 10;
pub const MIN_FRAMES: usize = 100;
pub const CAP_TOLERANCE: f64 = 0.03;
pub const CAP_CLUSTER_SHARE: f64 = 0.8;
pub const CAP_GPU_BELOW: f64 = 90.0;
pub const GPU_LIMITED: f64 = 95.0;
pub const CPU_GPU_BELOW: f64 = 85.0;
pub const CPU_CORE_BUSY: f64 = 90.0;
pub const RAM_AVAILABLE_BELOW: f64 = 10.0;
pub const HARD_FAULTS_AT_STUTTERS: f64 = 100.0;
pub const VRAM_FULL: f64 = 95.0;
pub const CPU_LIMIT_BELOW: f64 = 90.0;
pub const CPU_UNDER_LOAD: f64 = 50.0;
pub const DISK_LATENCY_HIGH_MS: f64 = 20.0;
pub const NEAR_MS: f64 = 1000.0;
pub const MIN_STUTTERS: usize = 3;
pub const RATIO: f64 = 2.0;
pub const JITTER_RISE_MIN_MS: f64 = 5.0;
pub const LOSS_RISE_PP: f64 = 2.0;
pub const MIN_CONFIDENT_SAMPLES: usize = 30;
/// Refresh rates whose frame interval counts as a V-Sync cap when the user's cap is unknown.
pub const REFRESH_RATES: &[f64] = &[
    30.0, 48.0, 50.0, 60.0, 72.0, 75.0, 90.0, 100.0, 120.0, 144.0, 165.0, 170.0, 180.0, 200.0, 240.0, 280.0, 300.0, 360.0, 480.0, 500.0,
];

/// One sample per second. `None` = not measured.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct BnSample {
    pub cpu: f64,
    pub busiest_core: f64,
    pub gpu: Option<f64>,
    pub ram_available_pct: f64,
    pub hard_faults: Option<f64>,
    pub disk_latency_ms: Option<f64>,
    pub ping_ms: Option<f64>,
    /// Dedicated VRAM use against its budget, % (Step 9 sensors).
    pub vram_pct: Option<f64>,
    /// CPU performance limit, % (100 = not limited; Step 9 sensors).
    pub cpu_limit_pct: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    /// The driver's own warning temperature, when it reports one.
    pub gpu_temp_warn_c: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct BnWindow {
    /// Samples 1 s apart; sample i is at i × 1000 ms.
    pub samples: Vec<BnSample>,
    pub frame_times: Vec<f64>,
    /// Window ms when each stutter started.
    pub stutter_ms: Vec<f64>,
    /// Window ms of seconds when another app used the network heavily.
    pub net_busy_ms: Vec<f64>,
    /// The user's FPS cap, if known.
    pub cap_fps: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VerdictId {
    Capped,
    GpuLimited,
    CpuLimited,
    RamPressure,
    VramFull,
    Throttling,
    StorageHitches,
    Network,
    NoClearLimit,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Verdict {
    pub id: VerdictId,
    pub title: String,
    /// What OTX tells the player.
    pub advice: String,
    pub confidence: Confidence,
    /// (label, measured value).
    pub evidence: Vec<(String, String)>,
    /// "How we decided": each rule with the numbers that decided it.
    pub how: Vec<String>,
    /// Data that was not available.
    pub missing: Vec<String>,
    /// Other verdicts whose rules also matched, in priority order.
    pub also: Vec<VerdictId>,
}

pub fn title(id: VerdictId) -> &'static str {
    match id {
        VerdictId::Capped => "Capped",
        VerdictId::GpuLimited => "GPU-limited",
        VerdictId::CpuLimited => "CPU-limited",
        VerdictId::RamPressure => "RAM pressure",
        VerdictId::VramFull => "VRAM full",
        VerdictId::Throttling => "Throttling",
        VerdictId::StorageHitches => "Storage hitches",
        VerdictId::Network => "Network",
        VerdictId::NoClearLimit => "No clear limit",
        VerdictId::Unknown => "Unknown",
    }
}

pub fn advice(id: VerdictId) -> &'static str {
    match id {
        VerdictId::Capped => "Running at your FPS cap or V-Sync — not a bottleneck.",
        VerdictId::GpuLimited => {
            "Windows tweaks won't add much. Lower the resolution scale, use DLSS, FSR or XeSS, lower shadows and effects."
        }
        VerdictId::CpuLimited => {
            "Background load, power mode and CPU throttling matter here. Check what else uses the CPU and the power mode."
        }
        VerdictId::RamPressure => "Close memory-heavy apps; consider more RAM.",
        VerdictId::VramFull => "Lower texture quality.",
        VerdictId::Throttling => "Heat or power limits: check cooling, keep a laptop on a hard surface, check the power mode.",
        VerdictId::StorageHitches => "Game on a hard drive? Move it to an SSD.",
        VerdictId::Network => "Bufferbloat: other apps' uploads slow your connection. Open the Bufferbloat Wizard.",
        VerdictId::NoClearLimit => "The PC is fairly balanced; in-game settings help most.",
        VerdictId::Unknown => "Not enough data to tell.",
    }
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

fn med_of(s: &[BnSample], f: impl Fn(&BnSample) -> Option<f64>) -> (Option<f64>, usize) {
    let mut v: Vec<f64> = s.iter().filter_map(&f).collect();
    let n = v.len();
    (median(&mut v), n)
}

/// Sample indexes within ±1 s of time `t`.
fn near(n: usize, t: f64) -> impl Iterator<Item = usize> {
    let lo = ((t - NEAR_MS) / 1000.0).ceil().max(0.0) as usize;
    let hi = (((t + NEAR_MS) / 1000.0).floor() as usize).min(n.saturating_sub(1));
    lo..=hi
}

fn pct(v: f64) -> String {
    format!("{v:.0}%")
}

pub fn analyze(w: &BnWindow) -> Verdict {
    let s = &w.samples;
    let n = s.len();
    let mut how = Vec::new();
    let mut evidence: Vec<(String, String)> = Vec::new();
    let mut missing = Vec::new();

    if n < MIN_SAMPLES {
        return Verdict {
            id: VerdictId::Unknown,
            title: title(VerdictId::Unknown).into(),
            advice: format!("Play for at least {MIN_SAMPLES} seconds with the game in focus."),
            confidence: Confidence::Low,
            evidence,
            how: vec![format!("Only {n} s of data; at least {MIN_SAMPLES} s are needed.")],
            missing: vec!["enough samples".into()],
            also: vec![],
        };
    }

    let (gpu, gpu_n) = med_of(s, |x| x.gpu);
    let gpu = if gpu_n * 2 >= n { gpu } else { None };
    let (core, _) = med_of(s, |x| Some(x.busiest_core));
    let (cpu, _) = med_of(s, |x| Some(x.cpu));
    let (ram, _) = med_of(s, |x| Some(x.ram_available_pct));
    let (core, cpu, ram) = (core.unwrap_or(0.0), cpu.unwrap_or(0.0), ram.unwrap_or(100.0));
    match gpu {
        Some(g) => evidence.push(("GPU (median)".into(), pct(g))),
        None => missing.push("GPU usage counters".into()),
    }
    evidence.push(("Busiest CPU core (median)".into(), pct(core)));
    evidence.push(("CPU total (median)".into(), pct(cpu)));
    evidence.push(("Available RAM (median)".into(), pct(ram)));

    let frames = w.frame_times.len() >= MIN_FRAMES;
    let mut ft = w.frame_times.clone();
    let med_ft = if frames { median(&mut ft) } else { None };
    if let Some(m) = med_ft {
        evidence.push(("Frame time (median)".into(), format!("{m:.2} ms ({:.0} FPS)", 1000.0 / m)));
        evidence.push(("Stutters".into(), w.stutter_ms.len().to_string()));
    } else {
        missing.push("frame times (start a session or a Benchmark Lab capture)".into());
    }

    let mut matched: Vec<VerdictId> = Vec::new();

    // Capped
    if let Some(m) = med_ft {
        let cluster = w.frame_times.iter().filter(|&&f| (f - m).abs() <= m * CAP_TOLERANCE).count() as f64 / w.frame_times.len() as f64;
        let target = w
            .cap_fps
            .map(|c| 1000.0 / c)
            .filter(|t| (t - m).abs() <= t * CAP_TOLERANCE)
            .or_else(|| {
                REFRESH_RATES
                    .iter()
                    .map(|r| 1000.0 / r)
                    .find(|t| (t - m).abs() <= t * CAP_TOLERANCE)
            });
        let gpu_ok = gpu.is_none_or(|g| g < CAP_GPU_BELOW);
        if cluster >= CAP_CLUSTER_SHARE && target.is_some() && gpu_ok {
            matched.push(VerdictId::Capped);
            how.push(format!(
                "{:.0}% of frame times are within ±3% of {:.2} ms ({:.0} FPS, a cap or refresh rate) and the GPU is below {CAP_GPU_BELOW:.0}% → Capped.",
                cluster * 100.0,
                target.unwrap_or(m),
                1000.0 / target.unwrap_or(m)
            ));
        }
    }

    // VRAM full
    let (vram, vn) = med_of(s, |x| x.vram_pct);
    match vram {
        Some(v) => {
            evidence.push(("VRAM used of budget (median)".into(), pct(v)));
            if v >= VRAM_FULL {
                matched.push(VerdictId::VramFull);
                how.push(format!("VRAM use is {v:.0}% of the budget (≥ {VRAM_FULL:.0}%) → VRAM full."));
            }
        }
        None if vn == 0 => missing.push("VRAM budget".into()),
        None => {}
    }

    // Throttling
    let loaded: Vec<f64> = s
        .iter()
        .filter(|x| x.cpu >= CPU_UNDER_LOAD)
        .filter_map(|x| x.cpu_limit_pct)
        .collect();
    let mut loaded_m = loaded.clone();
    let limit = median(&mut loaded_m);
    let hot = s
        .iter()
        .filter(|x| matches!((x.gpu_temp_c, x.gpu_temp_warn_c), (Some(t), Some(w)) if t >= w))
        .count();
    let has_temp = s.iter().any(|x| x.gpu_temp_c.is_some() && x.gpu_temp_warn_c.is_some());
    if s.iter().all(|x| x.cpu_limit_pct.is_none()) {
        missing.push("CPU performance limit".into());
    }
    if !has_temp {
        missing.push("GPU temperature and its warning threshold".into());
    }
    let limited = limit.is_some_and(|l| l < CPU_LIMIT_BELOW);
    let too_hot = has_temp && hot * 5 >= n; // ≥ 20 % of samples
    if limited || too_hot {
        matched.push(VerdictId::Throttling);
        if let Some(l) = limit.filter(|_| limited) {
            how.push(format!(
                "Under load the CPU ran at {l:.0}% of its normal performance (< {CPU_LIMIT_BELOW:.0}%) → Throttling."
            ));
        }
        if too_hot {
            how.push(format!(
                "The GPU was at its driver's warning temperature in {hot} of {n} seconds → Throttling."
            ));
        }
    }

    // RAM pressure
    let stutters = &w.stutter_ms;
    let faults_at = |idx: &[usize]| {
        let v: Vec<f64> = idx.iter().filter_map(|&i| s[i].hard_faults).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    };
    let all_idx: Vec<usize> = (0..n).collect();
    let stutter_idx: Vec<usize> = {
        let mut v: Vec<usize> = stutters.iter().flat_map(|&t| near(n, t)).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let faults_stutter = if stutters.len() >= MIN_STUTTERS {
        faults_at(&stutter_idx)
    } else {
        None
    };
    let faults_all = faults_at(&all_idx);
    let fault_hit = matches!((faults_stutter, faults_all), (Some(a), Some(b)) if a >= HARD_FAULTS_AT_STUTTERS && a >= RATIO * b.max(1.0));
    if ram < RAM_AVAILABLE_BELOW || fault_hit {
        matched.push(VerdictId::RamPressure);
        if ram < RAM_AVAILABLE_BELOW {
            how.push(format!(
                "Available RAM was {ram:.0}% (median, < {RAM_AVAILABLE_BELOW:.0}%) → RAM pressure."
            ));
        }
        if fault_hit {
            how.push(format!(
                "Around stutters Windows read {:.0} pages/s from disk (hard faults), {:.1}× the session average → RAM pressure.",
                faults_stutter.unwrap_or(0.0),
                faults_stutter.unwrap_or(0.0) / faults_all.unwrap_or(1.0).max(1.0)
            ));
        }
    }

    // Storage hitches
    if s.iter().any(|x| x.disk_latency_ms.is_some()) && stutters.len() >= MIN_STUTTERS {
        let high = |i: usize| s[i].disk_latency_ms.is_some_and(|l| l >= DISK_LATENCY_HIGH_MS);
        let near_count = stutters.iter().filter(|&&t| near(n, t).any(high)).count();
        let share_near = stutter_idx.iter().filter(|&&i| high(i)).count() as f64 / stutter_idx.len().max(1) as f64;
        let share_all = (0..n).filter(|&i| high(i)).count() as f64 / n as f64;
        if near_count >= MIN_STUTTERS && share_all > 0.0 && share_near >= RATIO * share_all {
            matched.push(VerdictId::StorageHitches);
            how.push(format!(
                "{near_count} of {} stutters started within 1 s of disk latency ≥ {DISK_LATENCY_HIGH_MS:.0} ms, {:.1}× more often than overall → Storage hitches.",
                stutters.len(),
                share_near / share_all
            ));
        }
    }

    // GPU / CPU limited
    if let Some(g) = gpu {
        if g >= GPU_LIMITED && !matched.contains(&VerdictId::Capped) {
            matched.push(VerdictId::GpuLimited);
            how.push(format!("GPU median {g:.0}% (≥ {GPU_LIMITED:.0}%) and not capped → GPU-limited."));
        }
        if g < CPU_GPU_BELOW && (core >= CPU_CORE_BUSY || cpu >= CPU_CORE_BUSY) && !matched.contains(&VerdictId::Capped) {
            matched.push(VerdictId::CpuLimited);
            how.push(format!(
                "GPU median {g:.0}% (< {CPU_GPU_BELOW:.0}%) while the busiest core was at {core:.0}% / the CPU at {cpu:.0}% (≥ {CPU_CORE_BUSY:.0}%) → CPU-limited."
            ));
        }
    }

    // Network
    let pings = s.iter().filter(|x| x.ping_ms.is_some()).count();
    if pings >= MIN_SAMPLES && w.net_busy_ms.len() >= MIN_STUTTERS {
        let busy: Vec<bool> = (0..n)
            .map(|i| w.net_busy_ms.iter().any(|&t| (t - i as f64 * 1000.0).abs() <= NEAR_MS))
            .collect();
        let stats = |want: bool| {
            let idx: Vec<usize> = (0..n).filter(|&i| busy[i] == want).collect();
            let lost = idx.iter().filter(|&&i| s[i].ping_ms.is_none()).count() as f64 / idx.len().max(1) as f64 * 100.0;
            let diffs: Vec<f64> = idx
                .windows(2)
                .filter(|p| p[1] == p[0] + 1)
                .filter_map(|p| Some((s[p[1]].ping_ms? - s[p[0]].ping_ms?).abs()))
                .collect();
            let jit = if diffs.is_empty() {
                0.0
            } else {
                diffs.iter().sum::<f64>() / diffs.len() as f64
            };
            (jit, lost)
        };
        let (jb, lb) = stats(true);
        let (jq, lq) = stats(false);
        evidence.push(("Jitter with / without other uploads".into(), format!("{jb:.1} / {jq:.1} ms")));
        if (jb >= JITTER_RISE_MIN_MS && jb >= RATIO * jq) || lb - lq >= LOSS_RISE_PP {
            matched.push(VerdictId::Network);
            how.push(format!(
                "While other apps used the network, jitter was {jb:.1} ms (vs {jq:.1} ms) and loss {lb:.1}% (vs {lq:.1}%) → Network."
            ));
        }
    } else if pings < MIN_SAMPLES {
        missing.push("ping to the game server".into());
    }

    // No clear limit / Unknown
    if matched.is_empty() {
        match gpu {
            Some(g) => {
                matched.push(VerdictId::NoClearLimit);
                how.push(format!(
                    "GPU median {g:.0}% and busiest core {core:.0}%: no rule matched (GPU-limited needs ≥ {GPU_LIMITED:.0}%, CPU-limited needs GPU < {CPU_GPU_BELOW:.0}% and a core ≥ {CPU_CORE_BUSY:.0}%) → No clear limit."
                ));
            }
            None => {
                matched.push(VerdictId::Unknown);
                how.push("No GPU data and no other rule matched → Unknown.".into());
            }
        }
    }

    let id = matched[0];
    let have = [frames, gpu.is_some(), n >= MIN_CONFIDENT_SAMPLES].iter().filter(|&&b| b).count();
    let confidence = match (id, have) {
        (VerdictId::Unknown, _) => Confidence::Low,
        (_, 3) => Confidence::High,
        (_, 2) => Confidence::Medium,
        _ => Confidence::Low,
    };
    Verdict {
        id,
        title: title(id).into(),
        advice: advice(id).into(),
        confidence,
        evidence,
        how,
        missing,
        also: matched[1..].to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fixture {
        name: String,
        /// Compact generator, expanded by `expand` (same code in TypeScript).
        gen: Gen,
        expect: VerdictId,
        confidence: Option<Confidence>,
        also: Option<Vec<VerdictId>>,
    }

    /// Synthetic trace description shared with the TypeScript tests.
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase", default)]
    struct Gen {
        seconds: usize,
        gpu: Option<f64>,
        core: f64,
        cpu: f64,
        ram: Option<f64>,
        fps: Option<f64>,
        jitter_pct: f64,
        cap_fps: Option<f64>,
        stutter_every_s: Option<f64>,
        disk_latency_at_stutters: Option<f64>,
        hard_faults_at_stutters: Option<f64>,
        vram: Option<f64>,
        cpu_limit: Option<f64>,
        gpu_temp: Option<f64>,
        gpu_temp_warn: Option<f64>,
        ping: Option<f64>,
        ping_jitter_when_busy: Option<f64>,
        net_busy_every_s: Option<f64>,
    }

    fn expand(g: &Gen) -> BnWindow {
        let n = g.seconds;
        let stutters: Vec<f64> = g
            .stutter_every_s
            .map(|e| {
                (1..)
                    .map(|k| k as f64 * e * 1000.0 + 400.0)
                    .take_while(|&t| t < n as f64 * 1000.0)
                    .collect()
            })
            .unwrap_or_default();
        let busy: Vec<f64> = g
            .net_busy_every_s
            .map(|e| {
                (1..)
                    .map(|k| k as f64 * e * 1000.0)
                    .take_while(|&t| t < n as f64 * 1000.0)
                    .collect()
            })
            .unwrap_or_default();
        let at_stutter = |i: usize| stutters.iter().any(|&t| (t - i as f64 * 1000.0).abs() <= 1000.0);
        let at_busy = |i: usize| busy.iter().any(|&t| (t - i as f64 * 1000.0).abs() <= 1000.0);
        let samples = (0..n)
            .map(|i| BnSample {
                cpu: g.cpu,
                busiest_core: g.core,
                gpu: g.gpu,
                ram_available_pct: g.ram.unwrap_or(40.0),
                hard_faults: Some(if at_stutter(i) {
                    g.hard_faults_at_stutters.unwrap_or(5.0)
                } else {
                    5.0
                }),
                disk_latency_ms: Some(if at_stutter(i) {
                    g.disk_latency_at_stutters.unwrap_or(1.0)
                } else {
                    1.0
                }),
                ping_ms: g.ping.map(|p| {
                    p + if at_busy(i) && i % 2 == 0 {
                        g.ping_jitter_when_busy.unwrap_or(0.0)
                    } else {
                        0.0
                    }
                }),
                vram_pct: g.vram,
                cpu_limit_pct: g.cpu_limit,
                gpu_temp_c: g.gpu_temp,
                gpu_temp_warn_c: g.gpu_temp_warn,
            })
            .collect();
        let frame_times = g
            .fps
            .map(|f| {
                let ft = 1000.0 / f;
                let count = (n as f64 * f) as usize;
                // Deterministic spread: every 4th frame is jitter_pct slower / faster.
                (0..count)
                    .map(|k| ft * (1.0 + g.jitter_pct / 100.0 * [0.0, 1.0, 0.0, -1.0][k % 4]))
                    .collect()
            })
            .unwrap_or_default();
        BnWindow {
            samples,
            frame_times,
            stutter_ms: stutters,
            net_busy_ms: busy,
            cap_fps: g.cap_fps,
        }
    }

    #[test]
    fn fixtures_match() {
        let fx: Vec<Fixture> = serde_json::from_str(include_str!("../../../data/bottleneck_fixtures.json")).unwrap();
        assert!(fx.len() >= 12);
        for f in &fx {
            let v = analyze(&expand(&f.gen));
            assert_eq!(v.id, f.expect, "{}: {:#?}", f.name, v);
            if let Some(c) = f.confidence {
                assert_eq!(v.confidence, c, "{}: confidence {:#?}", f.name, v);
            }
            if let Some(a) = &f.also {
                assert_eq!(&v.also, a, "{}: also", f.name);
            }
            assert!(!v.how.is_empty(), "{}: every verdict explains itself", f.name);
        }
    }
}
