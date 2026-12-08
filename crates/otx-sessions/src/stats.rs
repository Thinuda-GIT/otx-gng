//! Appendix B frame statistics. Frame times `f` are milliseconds between the game's own presents.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    /// Frames that end within this many ms of the first present are ignored (loading, shader warm-up).
    pub warmup_ms: f64,
    /// A stutter is at least this many times the run's median frame time…
    pub stutter_ratio: f64,
    /// …and at least this many ms above the median.
    pub stutter_min_ms: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            warmup_ms: 2_000.0,
            stutter_ratio: 2.5,
            stutter_min_ms: 5.0,
        }
    }
}

pub const MIN_FRAMES_LOW1: usize = 1_000;
pub const MIN_FRAMES_LOW01: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FrameStats {
    pub frames: usize,
    pub avg_fps: Option<f64>,
    pub low1_fps: Option<f64>,
    pub low01_fps: Option<f64>,
    pub p99_ms: Option<f64>,
    pub median_ms: Option<f64>,
    /// When each stutter started, in ms from the first present (before the warm-up cut).
    pub stutter_at_ms: Vec<f64>,
    /// The frames that counted (after the warm-up).
    pub kept: Vec<f32>,
    /// Offset (ms from the first present) of the first kept frame's start.
    pub kept_start_ms: f64,
}

/// Nearest-rank percentile (p in 0..=100) of sorted values.
pub fn nearest_rank(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = ((p / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
    Some(sorted[rank.min(sorted.len()) - 1])
}

fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// 1000 ÷ mean of the slowest `share` of frame times (share = 0.01 for the 1 % low).
fn low(sorted: &[f64], share: f64) -> f64 {
    let k = ((sorted.len() as f64 * share).ceil() as usize).max(1);
    let worst = &sorted[sorted.len() - k..];
    1000.0 / (worst.iter().sum::<f64>() / k as f64)
}

/// What the Mini HUD shows from the last seconds of frame times: FPS and frame time over the
/// last second, 1% low over everything given (only with at least `MIN_FRAMES_LOW1` frames).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Live {
    pub fps: Option<f64>,
    pub frame_ms: Option<f64>,
    pub low1_fps: Option<f64>,
}

pub fn live(ft: &[f32]) -> Live {
    let ok: Vec<f64> = ft.iter().map(|&f| f as f64).filter(|f| f.is_finite() && *f > 0.0).collect();
    let (mut sum, mut n) = (0.0, 0usize);
    for f in ok.iter().rev() {
        if sum >= 1000.0 {
            break;
        }
        sum += f;
        n += 1;
    }
    let mut out = Live::default();
    if n > 0 {
        out.fps = Some(1000.0 * n as f64 / sum);
        out.frame_ms = Some(sum / n as f64);
    }
    if ok.len() >= MIN_FRAMES_LOW1 {
        let mut s = ok;
        s.sort_by(f64::total_cmp);
        out.low1_fps = Some(low(&s, 0.01));
    }
    out
}

pub fn frame_stats(ft: &[f32], cfg: &Config) -> FrameStats {
    // Frame i covers [end(i) - f(i), end(i)], measured from the first present.
    let mut end = 0.0f64;
    let mut kept = Vec::with_capacity(ft.len());
    let mut kept_start_ms = None;
    let mut starts = Vec::with_capacity(ft.len());
    for &f in ft {
        let f = f as f64;
        if !f.is_finite() || f <= 0.0 {
            continue; // a broken timestamp must not shift every later frame
        }
        end += f;
        if end > cfg.warmup_ms {
            kept_start_ms.get_or_insert(end - f);
            kept.push(f as f32);
            starts.push(end - f);
        }
    }
    let n = kept.len();
    let mut out = FrameStats {
        frames: n,
        kept_start_ms: kept_start_ms.unwrap_or(0.0),
        ..Default::default()
    };
    if n == 0 {
        out.kept = kept;
        return out;
    }
    let mut sorted: Vec<f64> = kept.iter().map(|&f| f as f64).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let total: f64 = sorted.iter().sum();
    out.avg_fps = Some(1000.0 * n as f64 / total);
    out.p99_ms = nearest_rank(&sorted, 99.0);
    out.median_ms = median(&sorted);
    if n >= MIN_FRAMES_LOW1 {
        out.low1_fps = Some(low(&sorted, 0.01));
    }
    if n >= MIN_FRAMES_LOW01 {
        out.low01_fps = Some(low(&sorted, 0.001));
    }
    let med = out.median_ms.unwrap_or(0.0);
    out.stutter_at_ms = kept
        .iter()
        .zip(&starts)
        .filter(|(&f, _)| {
            let f = f as f64;
            f >= cfg.stutter_ratio * med && f - med >= cfg.stutter_min_ms
        })
        .map(|(_, &s)| s)
        .collect();
    out.kept = kept;
    out
}

/// Down-samples frame times for a chart: at most `points` slices, each (start ms, worst frame ms),
/// so stutters stay visible.
pub fn chart(kept: &[f32], start_ms: f64, points: usize) -> Vec<(u32, f32)> {
    if kept.is_empty() || points == 0 {
        return vec![];
    }
    let per = kept.len().div_ceil(points);
    let mut t = start_ms;
    let mut out = Vec::with_capacity(points);
    for chunk in kept.chunks(per) {
        let worst = chunk.iter().copied().fold(0.0f32, f32::max);
        out.push((t.round() as u32, worst));
        t += chunk.iter().map(|&f| f as f64).sum::<f64>();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg0() -> Config {
        Config {
            warmup_ms: 0.0,
            ..Config::default()
        }
    }

    #[test]
    fn average_is_frames_over_time_not_mean_of_fps() {
        // 10 ms and 30 ms frames: mean of per-frame FPS would be 66.7; frames ÷ time is 50.
        let s = frame_stats(&[10.0, 30.0], &cfg0());
        assert!((s.avg_fps.unwrap() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn lows_need_enough_frames() {
        let s = frame_stats(&[10.0; 999], &cfg0());
        assert_eq!(s.low1_fps, None);
        let s = frame_stats(&[10.0; 1000], &cfg0());
        assert!((s.low1_fps.unwrap() - 100.0).abs() < 1e-9);
        assert_eq!(s.low01_fps, None);
        let s = frame_stats(&[10.0; 10_000], &cfg0());
        assert!(s.low01_fps.is_some());
    }

    #[test]
    fn one_percent_low_is_the_mean_of_the_slowest_one_percent() {
        // 990 frames of 10 ms and 10 of 20 ms → slowest 1 % (10 frames) average 20 ms → 50 FPS.
        let mut f = vec![10.0f32; 990];
        f.extend([20.0; 10]);
        let s = frame_stats(&f, &cfg0());
        assert!((s.low1_fps.unwrap() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn p99_uses_nearest_rank() {
        let v: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(nearest_rank(&v, 99.0), Some(99.0));
        assert_eq!(nearest_rank(&v, 100.0), Some(100.0));
        assert_eq!(nearest_rank(&[5.0], 99.0), Some(5.0));
        assert_eq!(nearest_rank(&[], 99.0), None);
    }

    #[test]
    fn stutters_need_both_conditions() {
        // Median 2 ms (500 FPS): a 6 ms frame is 3× the median but only 4 ms above it → not a stutter.
        let mut f = vec![2.0f32; 100];
        f[50] = 6.0;
        assert!(frame_stats(&f, &cfg0()).stutter_at_ms.is_empty());
        // Median 16.7 ms: a 50 ms frame is 3× and 33 ms above → a stutter, starting at 50 × 16.7 ms.
        let mut f = vec![16.7f32; 100];
        f[50] = 50.0;
        let s = frame_stats(&f, &cfg0());
        assert_eq!(s.stutter_at_ms.len(), 1);
        assert!((s.stutter_at_ms[0] - 50.0 * 16.7).abs() < 0.01);
    }

    #[test]
    fn warmup_is_ignored() {
        // 2 s of 100 ms loading frames, then 60 FPS.
        let mut f = vec![100.0f32; 20];
        f.extend(vec![1000.0 / 60.0; 600]);
        let s = frame_stats(&f, &Config::default());
        assert_eq!(s.frames, 600);
        assert!((s.avg_fps.unwrap() - 60.0).abs() < 0.01);
        assert!(s.stutter_at_ms.is_empty());
        assert!((s.kept_start_ms - 2000.0).abs() < 1e-6);
    }

    #[test]
    fn empty_and_bad_input() {
        let s = frame_stats(&[], &cfg0());
        assert_eq!((s.frames, s.avg_fps), (0, None));
        let s = frame_stats(&[f32::NAN, -1.0, 10.0], &cfg0());
        assert_eq!(s.frames, 1);
    }

    #[test]
    fn chart_keeps_the_worst_frame_of_each_slice() {
        let mut f = vec![10.0f32; 1000];
        f[500] = 80.0;
        let c = chart(&f, 0.0, 100);
        assert_eq!(c.len(), 100);
        assert_eq!(c.iter().filter(|p| p.1 == 80.0).count(), 1);
        assert_eq!(c[1].0, 100);
    }

    #[test]
    fn live_values_for_the_hud() {
        // 20 s at 100 FPS with every 100th frame at 25 ms.
        let ft: Vec<f32> = (0..2000).map(|i| if i % 100 == 99 { 25.0 } else { 10.0 }).collect();
        let l = super::live(&ft);
        assert!((l.fps.unwrap() - 1000.0 * 99.0 / 1005.0).abs() < 0.5, "{l:?}");
        assert!((l.frame_ms.unwrap() - 1005.0 / 99.0).abs() < 0.2);
        assert!((l.low1_fps.unwrap() - 40.0).abs() < 1e-9);
        let short = super::live(&ft[..500]);
        assert_eq!(short.low1_fps, None, "fewer than 1,000 frames: no 1% low");
        assert_eq!(super::live(&[]), super::Live::default());
    }
}
