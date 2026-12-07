//! Benchmark Lab A/B statistics (MASTER_PROMPT Step 12, Appendix B): run metrics, the exact
//! two-sided Mann–Whitney U test, and the Better / Worse / No measurable difference verdict.
//!
//! The TypeScript port (`apps/desktop/src/lib/benchStats.ts`) uses the same definitions. Both are
//! checked against `data/bench_fixtures.json`, which SciPy computed offline
//! (`tools/benchstats/make_fixtures.py`), so they can't drift apart or away from the reference.

use crate::stats::{frame_stats, Config};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Exact distribution up to this many runs per side; above it, the normal approximation.
pub const EXACT_MAX: usize = 20;
/// A verdict needs at least this many runs per side: with 3 the smallest possible p is 0.100.
pub const MIN_RUNS: usize = 4;
pub const ALPHA: f64 = 0.05;

/// Metrics of one run. A metric the run couldn't measure is None (for example the 0.1 % low with
/// fewer than 10,000 frames, or ping when nothing was pinged).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunMetrics {
    pub frames: u32,
    pub avg_fps: Option<f64>,
    pub low1_fps: Option<f64>,
    pub low01_fps: Option<f64>,
    pub p99_ms: Option<f64>,
    pub stutters: Option<f64>,
    /// Standard deviation of the run's frame times (sample SD).
    pub frame_sd_ms: Option<f64>,
    pub ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: Option<f64>,
}

/// The frames of the first `seconds` of a run (frame times in ms, in order).
pub fn trim_to(ft: &[f32], seconds: f64) -> Vec<f32> {
    let limit = seconds * 1000.0;
    let mut t = 0.0f64;
    ft.iter()
        .copied()
        .take_while(|&f| {
            t += f as f64;
            t <= limit
        })
        .collect()
}

impl RunMetrics {
    /// Frame metrics from the run's frame times (the warm-up seconds are cut, Appendix B).
    pub fn from_frames(ft: &[f32], cfg: &Config) -> Self {
        let s = frame_stats(ft, cfg);
        let n = s.kept.len();
        let sd = (n >= 2).then(|| {
            let mean = s.kept.iter().map(|&f| f as f64).sum::<f64>() / n as f64;
            (s.kept.iter().map(|&f| (f as f64 - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt()
        });
        Self {
            frames: n as u32,
            avg_fps: s.avg_fps,
            low1_fps: s.low1_fps,
            low01_fps: s.low01_fps,
            p99_ms: s.p99_ms,
            stutters: (n > 0).then_some(s.stutter_at_ms.len() as f64),
            frame_sd_ms: sd,
            ..Default::default()
        }
    }

    /// Ping metrics from one reply per probe (None = lost): median, jitter (mean change between
    /// consecutive replies) and loss in percent.
    pub fn with_pings(mut self, pings: &[Option<f64>]) -> Self {
        if pings.is_empty() {
            return self;
        }
        let ok: Vec<f64> = pings.iter().flatten().copied().collect();
        self.loss_pct = Some(100.0 * (pings.len() - ok.len()) as f64 / pings.len() as f64);
        if !ok.is_empty() {
            let mut s = ok.clone();
            s.sort_by(f64::total_cmp);
            let m = s.len();
            self.ping_ms = Some(if m % 2 == 1 { s[m / 2] } else { (s[m / 2 - 1] + s[m / 2]) / 2.0 });
        }
        if ok.len() >= 2 {
            self.jitter_ms = Some(ok.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (ok.len() - 1) as f64);
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Metric {
    AvgFps,
    Low1Fps,
    Low01Fps,
    P99Ms,
    Stutters,
    FrameSdMs,
    PingMs,
    JitterMs,
    LossPct,
}

pub const ALL_METRICS: [Metric; 9] = [
    Metric::AvgFps,
    Metric::Low1Fps,
    Metric::Low01Fps,
    Metric::P99Ms,
    Metric::Stutters,
    Metric::FrameSdMs,
    Metric::PingMs,
    Metric::JitterMs,
    Metric::LossPct,
];

impl Metric {
    pub fn get(self, r: &RunMetrics) -> Option<f64> {
        match self {
            Metric::AvgFps => r.avg_fps,
            Metric::Low1Fps => r.low1_fps,
            Metric::Low01Fps => r.low01_fps,
            Metric::P99Ms => r.p99_ms,
            Metric::Stutters => r.stutters,
            Metric::FrameSdMs => r.frame_sd_ms,
            Metric::PingMs => r.ping_ms,
            Metric::JitterMs => r.jitter_ms,
            Metric::LossPct => r.loss_pct,
        }
    }

    pub fn higher_is_better(self) -> bool {
        matches!(self, Metric::AvgFps | Metric::Low1Fps | Metric::Low01Fps)
    }

    /// The smallest change that matters (Appendix B defaults). P99 and frame-time SD have no
    /// default in Appendix B; they use 1 % like the FPS metrics (D-v3-20).
    pub fn threshold(self, mean_a: f64) -> f64 {
        match self {
            Metric::AvgFps | Metric::Low1Fps | Metric::P99Ms | Metric::FrameSdMs => 0.01 * mean_a.abs(),
            Metric::Low01Fps => 0.02 * mean_a.abs(),
            Metric::Stutters => (0.1 * mean_a.abs()).max(1.0),
            Metric::PingMs => 1.0,
            Metric::JitterMs => 0.5,
            Metric::LossPct => 0.2,
        }
    }
}

/// What the test is for: decides the guard metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TestKind {
    Fps,
    Network,
}

impl TestKind {
    pub fn guards(self) -> &'static [Metric] {
        match self {
            TestKind::Fps => &[Metric::Low1Fps, Metric::Stutters],
            TestKind::Network => &[Metric::JitterMs, Metric::LossPct],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AbVerdict {
    Better,
    Worse,
    NoDifference,
    /// Fewer than `MIN_RUNS` runs on a side measured this metric.
    NotEnoughRuns,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MannWhitney {
    /// U of side A: R_A − nA(nA+1)/2, mid-ranks for ties.
    pub u: f64,
    /// Two-sided p-value.
    pub p: f64,
    pub exact: bool,
}

/// Mid-ranks (1-based) of `all`, doubled so they are whole numbers.
fn doubled_ranks(all: &[f64]) -> Vec<u64> {
    let mut idx: Vec<usize> = (0..all.len()).collect();
    idx.sort_by(|&i, &j| all[i].total_cmp(&all[j]));
    let mut r = vec![0u64; all.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && all[idx[j + 1]] == all[idx[i]] {
            j += 1;
        }
        // Positions i..=j (0-based) share the mid-rank (i+1 + j+1)/2; doubled: i + j + 2.
        for &k in &idx[i..=j] {
            r[k] = (i + j + 2) as u64;
        }
        i = j + 1;
    }
    r
}

/// The exact two-sided Mann–Whitney U test (the permutation distribution of U, so ties are
/// handled exactly) up to `EXACT_MAX` runs per side; above that, the normal approximation with
/// continuity and tie correction. None when a side is empty.
pub fn mann_whitney(a: &[f64], b: &[f64]) -> Option<MannWhitney> {
    let (na, nb) = (a.len(), b.len());
    if na == 0 || nb == 0 {
        return None;
    }
    let all: Vec<f64> = a.iter().chain(b).copied().collect();
    let r2 = doubled_ranks(&all);
    let ra2: u64 = r2[..na].iter().sum();
    let u = ra2 as f64 / 2.0 - (na * (na + 1)) as f64 / 2.0;
    let n = na + nb;
    if na <= EXACT_MAX && nb <= EXACT_MAX {
        // counts[k][s]: ways to pick k of the values seen so far with doubled-rank sum s.
        let max_sum: usize = r2.iter().sum::<u64>() as usize;
        let mut counts = vec![vec![0f64; max_sum + 1]; na + 1];
        counts[0][0] = 1.0;
        for &r in &r2 {
            let r = r as usize;
            for k in (1..=na).rev() {
                let (lo, hi) = counts.split_at_mut(k);
                for s in (r..=max_sum).rev() {
                    let add = lo[k - 1][s - r];
                    if add != 0.0 {
                        hi[0][s] += add;
                    }
                }
            }
        }
        let dist = &counts[na];
        let total: f64 = dist.iter().sum();
        let obs = ra2 as usize;
        let le: f64 = dist[..=obs].iter().sum::<f64>() / total;
        let ge: f64 = dist[obs..].iter().sum::<f64>() / total;
        return Some(MannWhitney {
            u,
            p: (2.0 * le.min(ge)).min(1.0),
            exact: true,
        });
    }
    // Normal approximation (SciPy's method="asymptotic", use_continuity=True).
    let mut sorted = all.clone();
    sorted.sort_by(f64::total_cmp);
    let mut tie_term = 0.0;
    let mut i = 0;
    while i < sorted.len() {
        let mut j = i;
        while j + 1 < sorted.len() && sorted[j + 1] == sorted[i] {
            j += 1;
        }
        let t = (j - i + 1) as f64;
        tie_term += t * t * t - t;
        i = j + 1;
    }
    let (fa, fb, fnn) = (na as f64, nb as f64, n as f64);
    let mu = fa * fb / 2.0;
    let var = fa * fb / 12.0 * ((fnn + 1.0) - tie_term / (fnn * (fnn - 1.0)));
    if var <= 0.0 {
        return Some(MannWhitney { u, p: 1.0, exact: false });
    }
    let z = ((u - mu).abs() - 0.5) / var.sqrt();
    Some(MannWhitney {
        u,
        p: erfc(z / std::f64::consts::SQRT_2).min(1.0),
        exact: false,
    })
}

/// Complementary error function: the Chebyshev fit from Numerical Recipes (`erfcc`), relative error
/// below 1.2e-7 for all real x, far finer than a p-value decision needs.
pub fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t
        * (-z * z - 1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07 + t * (-1.135_203_98 + t * (1.488_515_87 + t * (-0.822_152_23 + t * 0.170_872_77)))))))))
            .exp();
    if x >= 0.0 {
        r
    } else {
        2.0 - r
    }
}

/// One side's numbers for a metric.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideStats {
    pub n: u32,
    pub mean: f64,
    /// Sample standard deviation (0 with one run).
    pub sd: f64,
    pub min: f64,
    pub max: f64,
}

fn side(xs: &[f64]) -> SideStats {
    let n = xs.len();
    if n == 0 {
        return SideStats::default();
    }
    let mean = xs.iter().sum::<f64>() / n as f64;
    let sd = if n >= 2 {
        (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt()
    } else {
        0.0
    };
    SideStats {
        n: n as u32,
        mean,
        sd,
        min: xs.iter().copied().fold(f64::INFINITY, f64::min),
        max: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

/// A against B for one metric. Δ is B − A; "better" means B is better.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MetricResult {
    pub metric: Metric,
    pub a: SideStats,
    pub b: SideStats,
    pub delta: f64,
    /// Δ as a percentage of A's mean (None when A's mean is 0).
    pub delta_pct: Option<f64>,
    pub pooled_sd: f64,
    /// The change needed to count: max(2 × pooled SD, the practical threshold).
    pub noise_band: f64,
    pub threshold: f64,
    pub u: Option<f64>,
    pub p: Option<f64>,
    pub verdict: AbVerdict,
}

/// The whole comparison: every metric both sides measured, and the verdict of `primary`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AbReport {
    pub kind: TestKind,
    pub primary: Metric,
    pub verdict: AbVerdict,
    pub metrics: Vec<MetricResult>,
}

fn values(runs: &[RunMetrics], m: Metric) -> Vec<f64> {
    runs.iter().filter_map(|r| m.get(r)).filter(|v| v.is_finite()).collect()
}

/// Significance and size of one metric, before guards.
struct Raw {
    r: MetricResult,
    sig: bool,
    favourable: bool,
    big: bool,
}

fn raw(m: Metric, a: &[f64], b: &[f64]) -> Raw {
    let (sa, sb) = (side(a), side(b));
    let (na, nb) = (a.len() as f64, b.len() as f64);
    let pooled = if a.len() + b.len() > 2 {
        (((na - 1.0).max(0.0) * sa.sd * sa.sd + (nb - 1.0).max(0.0) * sb.sd * sb.sd) / (na + nb - 2.0)).sqrt()
    } else {
        0.0
    };
    let delta = sb.mean - sa.mean;
    let threshold = m.threshold(sa.mean);
    let noise_band = (2.0 * pooled).max(threshold);
    let mw = mann_whitney(a, b);
    let enough = a.len() >= MIN_RUNS && b.len() >= MIN_RUNS;
    let sig = enough && mw.is_some_and(|t| t.p <= ALPHA);
    let favourable = if m.higher_is_better() { delta > 0.0 } else { delta < 0.0 };
    let big = delta.abs() >= noise_band && delta != 0.0;
    Raw {
        r: MetricResult {
            metric: m,
            a: sa.clone(),
            b: sb,
            delta,
            delta_pct: (sa.mean != 0.0).then(|| 100.0 * delta / sa.mean),
            pooled_sd: pooled,
            noise_band,
            threshold,
            u: mw.map(|t| t.u),
            p: mw.map(|t| t.p),
            verdict: if enough {
                AbVerdict::NoDifference
            } else {
                AbVerdict::NotEnoughRuns
            },
        },
        sig,
        favourable,
        big,
    }
}

/// Compares side A (before / off) with side B (after / on). `primary` is the metric the test is
/// about; the report's verdict is that metric's.
pub fn compare(a: &[RunMetrics], b: &[RunMetrics], kind: TestKind, primary: Metric) -> AbReport {
    let raws: Vec<Raw> = ALL_METRICS
        .iter()
        .map(|&m| (m, values(a, m), values(b, m)))
        .filter(|(m, va, vb)| *m == primary || (!va.is_empty() && !vb.is_empty()))
        .map(|(m, va, vb)| raw(m, &va, &vb))
        .collect();
    // A guard moved the wrong (or right) way by more than its own threshold, significantly.
    let guard_moved = |me: Metric, worse: bool| {
        raws.iter().any(|g| {
            g.r.metric != me && kind.guards().contains(&g.r.metric) && g.sig && g.favourable != worse && g.r.delta.abs() >= g.r.threshold
        })
    };
    let metrics: Vec<MetricResult> = raws
        .iter()
        .map(|x| {
            let mut r = x.r.clone();
            if r.verdict != AbVerdict::NotEnoughRuns && x.sig && x.big {
                if x.favourable && !guard_moved(r.metric, true) {
                    r.verdict = AbVerdict::Better;
                } else if !x.favourable && !guard_moved(r.metric, false) {
                    r.verdict = AbVerdict::Worse;
                }
            }
            r
        })
        .collect();
    let verdict = metrics
        .iter()
        .find(|r| r.metric == primary)
        .map(|r| r.verdict)
        .unwrap_or(AbVerdict::NotEnoughRuns);
    AbReport {
        kind,
        primary,
        verdict,
        metrics,
    }
}

/// Run order for `n` runs per side. Interleaved (A B B A A B B A …) when the change can be
/// toggled between runs; blocked (all A, then all B) when it needs a restart. The warm-up run comes
/// before these and doesn't count.
pub fn order(n: usize, interleaved: bool) -> Vec<char> {
    if !interleaved {
        return std::iter::repeat_n('A', n).chain(std::iter::repeat_n('B', n)).collect();
    }
    let mut out = Vec::with_capacity(2 * n);
    let (mut na, mut nb) = (0, 0);
    let mut i = 0;
    while na < n || nb < n {
        // ABBA blocks: positions 0 and 3 of each block of four are A.
        let want_a = matches!(i % 4, 0 | 3);
        if (want_a && na < n) || nb >= n {
            out.push('A');
            na += 1;
        } else {
            out.push('B');
            nb += 1;
        }
        i += 1;
    }
    out
}

/// One run's result as the app reports it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BenchRun {
    pub metrics: RunMetrics,
    /// Why the run may not be comparable ("affected"); empty when nothing was noticed.
    pub flags: Vec<String>,
    pub seconds: f64,
}

/// One-per-second readings while a run is captured.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RunSample {
    /// Whole-PC CPU, % of all cores.
    pub cpu: f32,
    /// The game's CPU, % of all cores (None = not read this second).
    pub game_cpu: Option<f32>,
    /// "% Performance Limit" of the CPU (100 = not held back).
    pub cpu_limit_pct: Option<f32>,
    /// The GPU is at or above the temperature where its driver starts throttling.
    pub gpu_at_throttle_temp: bool,
    pub on_battery: Option<bool>,
}

/// Other apps' CPU above this share of the whole CPU…
pub const BACKGROUND_CPU_PCT: f32 = 25.0;
/// …or a CPU performance limit below this…
pub const CPU_LIMIT_PCT: f32 = 90.0;
/// …for at least this many seconds of the run marks it "affected".
pub const AFFECTED_SECONDS: usize = 3;

/// The run-quality rules (Step 12): throttling, a background CPU spike or a change of power source
/// during the run. Each returned line says what happened; the UI offers to repeat the run.
pub fn quality_flags(samples: &[RunSample]) -> Vec<String> {
    let mut out = Vec::new();
    let busy = samples
        .iter()
        .filter(|s| s.game_cpu.is_some_and(|g| s.cpu - g >= BACKGROUND_CPU_PCT))
        .count();
    if busy >= AFFECTED_SECONDS {
        out.push(format!(
            "Other apps used more than {BACKGROUND_CPU_PCT:.0}% of the CPU for {busy} s"
        ));
    }
    let limited = samples
        .iter()
        .filter(|s| s.cpu_limit_pct.is_some_and(|l| l < CPU_LIMIT_PCT))
        .count();
    if limited >= AFFECTED_SECONDS {
        out.push(format!("The CPU was held back by power or heat limits for {limited} s"));
    }
    let hot = samples.iter().filter(|s| s.gpu_at_throttle_temp).count();
    if hot > 0 {
        out.push(format!("The GPU reached its throttling temperature for {hot} s"));
    }
    let power: Vec<bool> = samples.iter().filter_map(|s| s.on_battery).collect();
    if power.windows(2).any(|w| w[0] != w[1]) {
        out.push("The power source changed (plugged in or unplugged) during the run".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Fixtures {
        cases: Vec<Case>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        a: Vec<f64>,
        b: Vec<f64>,
        u: f64,
        p: f64,
        method: String,
    }

    #[test]
    fn mann_whitney_matches_scipy_reference_values() {
        let fx: Fixtures = serde_json::from_str(include_str!("../../../data/bench_fixtures.json")).unwrap();
        assert!(fx.cases.len() >= 15);
        for c in &fx.cases {
            let r = mann_whitney(&c.a, &c.b).unwrap();
            assert_eq!(r.u, c.u, "{}", c.name);
            assert_eq!(r.exact, c.method != "asymptotic", "{}", c.name);
            let tol = if r.exact { 1e-9 } else { 1e-6 };
            assert!((r.p - c.p).abs() <= tol, "{}: p {} vs SciPy {}", c.name, r.p, c.p);
        }
    }

    #[test]
    fn three_runs_per_side_can_never_be_significant() {
        let r = mann_whitney(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]).unwrap();
        assert!((r.p - 0.1).abs() < 1e-12);
        let run = |fps: f64| RunMetrics {
            avg_fps: Some(fps),
            ..Default::default()
        };
        let a: Vec<_> = [100.0, 101.0, 100.5].map(run).to_vec();
        let b: Vec<_> = [150.0, 151.0, 150.5].map(run).to_vec();
        assert_eq!(compare(&a, &b, TestKind::Fps, Metric::AvgFps).verdict, AbVerdict::NotEnoughRuns);
    }

    /// Deterministic normal samples (xorshift + Box–Muller), so the simulation is repeatable.
    struct Rng(u64);
    impl Rng {
        fn uniform(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        }
        fn normal(&mut self, mean: f64, sd: f64) -> f64 {
            let (u1, u2) = (self.uniform(), self.uniform());
            mean + sd * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
        }
    }

    fn sim_run(rng: &mut Rng, fps: f64, noise_pct: f64, stutters: f64) -> RunMetrics {
        let avg = rng.normal(fps, fps * noise_pct / 100.0);
        RunMetrics {
            frames: 8000,
            avg_fps: Some(avg),
            low1_fps: Some(rng.normal(fps * 0.7, fps * 0.7 * noise_pct * 1.5 / 100.0)),
            p99_ms: Some(1000.0 / (fps * 0.75)),
            stutters: Some(rng.normal(stutters, 1.5).round().max(0.0)),
            frame_sd_ms: Some(rng.normal(1.0, 0.05)),
            ..Default::default()
        }
    }

    #[test]
    fn no_effect_gives_no_measurable_difference_at_least_95_percent_of_the_time() {
        let mut rng = Rng(0x0715_2026_1207);
        let trials = 2000;
        let mut none = 0;
        for _ in 0..trials {
            let a: Vec<_> = (0..5).map(|_| sim_run(&mut rng, 144.0, 1.5, 4.0)).collect();
            let b: Vec<_> = (0..5).map(|_| sim_run(&mut rng, 144.0, 1.5, 4.0)).collect();
            if compare(&a, &b, TestKind::Fps, Metric::AvgFps).verdict == AbVerdict::NoDifference {
                none += 1;
            }
        }
        assert!(none as f64 / trials as f64 >= 0.95, "{none} of {trials}");
    }

    #[test]
    fn a_clear_effect_is_better_and_the_mirror_is_worse() {
        let mut rng = Rng(42);
        let (mut better, mut worse) = (0, 0);
        for _ in 0..200 {
            let a: Vec<_> = (0..5).map(|_| sim_run(&mut rng, 144.0, 1.0, 4.0)).collect();
            let b: Vec<_> = (0..5).map(|_| sim_run(&mut rng, 158.0, 1.0, 4.0)).collect();
            if compare(&a, &b, TestKind::Fps, Metric::AvgFps).verdict == AbVerdict::Better {
                better += 1;
            }
            if compare(&b, &a, TestKind::Fps, Metric::AvgFps).verdict == AbVerdict::Worse {
                worse += 1;
            }
        }
        assert!(better >= 190 && worse >= 190, "better {better}, worse {worse}");
    }

    #[test]
    fn a_guard_that_got_worse_blocks_better() {
        let run = |fps: f64, stutters: f64| RunMetrics {
            avg_fps: Some(fps),
            stutters: Some(stutters),
            ..Default::default()
        };
        let a: Vec<_> = [(100.0, 2.0), (100.4, 3.0), (99.8, 2.0), (100.2, 3.0), (100.1, 2.0)]
            .iter()
            .map(|&(f, s)| run(f, s))
            .collect();
        let b: Vec<_> = [(110.0, 9.0), (110.3, 10.0), (109.8, 9.0), (110.1, 11.0), (110.2, 10.0)]
            .iter()
            .map(|&(f, s)| run(f, s))
            .collect();
        let r = compare(&a, &b, TestKind::Fps, Metric::AvgFps);
        assert_eq!(r.verdict, AbVerdict::NoDifference, "more FPS but many more stutters");
        let st = r.metrics.iter().find(|m| m.metric == Metric::Stutters).unwrap();
        assert_eq!(st.verdict, AbVerdict::Worse);
    }

    #[test]
    fn small_changes_inside_the_threshold_dont_count() {
        // Perfectly separated (p = 0.008) but only +0.5 %: below the 1 % practical threshold.
        let run = |fps: f64| RunMetrics {
            avg_fps: Some(fps),
            ..Default::default()
        };
        let a: Vec<_> = [100.0, 100.01, 100.02, 100.03, 100.04].map(run).to_vec();
        let b: Vec<_> = [100.5, 100.51, 100.52, 100.53, 100.54].map(run).to_vec();
        let r = compare(&a, &b, TestKind::Fps, Metric::AvgFps);
        assert!((r.metrics[0].p.unwrap() - 0.007_936_507_937).abs() < 1e-9);
        assert_eq!(r.verdict, AbVerdict::NoDifference);
    }

    #[test]
    fn network_metrics_from_pings() {
        let m = RunMetrics::default().with_pings(&[Some(20.0), Some(24.0), None, Some(22.0)]);
        assert_eq!(m.ping_ms, Some(22.0));
        assert_eq!(m.jitter_ms, Some(3.0));
        assert_eq!(m.loss_pct, Some(25.0));
        let lower_ping = |p: f64, j: f64| RunMetrics {
            ping_ms: Some(p),
            jitter_ms: Some(j),
            loss_pct: Some(0.0),
            ..Default::default()
        };
        let a: Vec<_> = [30.0, 31.0, 30.5, 30.2, 31.2].iter().map(|&p| lower_ping(p, 1.0)).collect();
        let b: Vec<_> = [25.0, 25.5, 24.8, 25.1, 25.3].iter().map(|&p| lower_ping(p, 1.0)).collect();
        assert_eq!(compare(&a, &b, TestKind::Network, Metric::PingMs).verdict, AbVerdict::Better);
    }

    #[test]
    fn frame_metrics_follow_appendix_b() {
        let mut ft = vec![10.0f32; 1500];
        ft[700] = 40.0; // one stutter
        let cfg = Config {
            warmup_ms: 0.0,
            ..Config::default()
        };
        let m = RunMetrics::from_frames(&ft, &cfg);
        assert_eq!(m.frames, 1500);
        assert_eq!(m.stutters, Some(1.0));
        assert!(m.low1_fps.is_some() && m.low01_fps.is_none());
        assert!(m.frame_sd_ms.unwrap() > 0.0);
    }

    #[test]
    fn affected_runs_are_flagged() {
        let calm = RunSample {
            cpu: 40.0,
            game_cpu: Some(30.0),
            cpu_limit_pct: Some(100.0),
            on_battery: Some(false),
            ..Default::default()
        };
        assert!(quality_flags(&[calm; 60]).is_empty());
        let mut s = vec![calm; 60];
        for x in &mut s[10..13] {
            x.cpu = 70.0; // 40 % from other apps for 3 s
        }
        s[20].cpu_limit_pct = Some(70.0); // one second only: not flagged
        s[40].on_battery = Some(true);
        let f = quality_flags(&s);
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f[0].contains("3 s") && f[1].contains("power source"));
        let hot: Vec<_> = (0..5)
            .map(|_| RunSample {
                gpu_at_throttle_temp: true,
                cpu_limit_pct: Some(80.0),
                ..calm
            })
            .collect();
        assert_eq!(quality_flags(&hot).len(), 2);
    }

    #[test]
    fn trim_keeps_only_the_runs_own_seconds() {
        let ft = vec![10.0f32; 1000]; // 10 s of 10 ms frames
        assert_eq!(trim_to(&ft, 6.0).len(), 600);
        assert_eq!(trim_to(&ft, 60.0).len(), 1000);
        assert!(trim_to(&[], 5.0).is_empty());
    }

    #[test]
    fn run_orders() {
        assert_eq!(order(5, true).iter().collect::<String>(), "ABBAABBAAB");
        assert_eq!(order(4, false).iter().collect::<String>(), "AAAABBBB");
        let o = order(7, true);
        assert_eq!(o.iter().filter(|&&c| c == 'A').count(), 7);
        assert_eq!(o.len(), 14);
    }
}
