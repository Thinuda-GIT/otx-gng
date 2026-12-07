//! Game sessions (MASTER_PROMPT Step 5). Everything here is pure logic or local storage, so it is
//! unit tested without a game, a GPU or the Core:
//! * [`stats`] — Appendix B frame statistics (average FPS, 1 % / 0.1 % lows, P99, stutters);
//! * [`ab`] — Benchmark Lab run metrics, the exact Mann–Whitney U test and A/B verdicts;
//! * [`correlate`] — the "What happened" correlation rule;
//! * [`detect`] — how detection signals combine into "game" or "not a game";
//! * [`store`] — SQLite (WAL) storage with retention;
//! * [`export`] — JSON, CSV and a self-contained HTML report.

pub mod ab;
pub mod bottleneck;
pub mod correlate;
pub mod detect;
pub mod export;
pub mod stats;
pub mod store;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One sample per second of system-wide data during a game run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchSample {
    /// Milliseconds since the session started.
    pub t_ms: u32,
    /// Whole-PC CPU, % of all cores.
    pub cpu: f32,
    /// The game's own CPU, % of all cores.
    pub game_cpu: Option<f32>,
    /// The busiest logical core, %.
    pub busiest_core: f32,
    /// GPU 3D engine utilization, %.
    pub gpu: Option<f32>,
    pub ram_available_pct: f32,
    pub commit_pct: f32,
    /// Hard page faults (page reads) per second.
    pub hard_faults: Option<f32>,
    pub disk_read_mbs: Option<f32>,
    pub disk_write_mbs: Option<f32>,
    pub disk_latency_ms: Option<f32>,
    /// ICMP round trip to the ping target (`MatchSummary::ping_target`); None = no reply.
    pub ping_ms: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BgKind {
    /// A background process above the CPU threshold.
    Cpu,
    /// A background process above the disk/file I/O threshold.
    Disk,
    /// A background process above the network threshold.
    Net,
    /// Windows Update or an app updater was busy.
    Update,
    /// Microsoft Defender was scanning.
    Defender,
    /// A watched process (updater, pausable service) started.
    Start,
    /// Something OTX.GNG itself did.
    Otx,
}

/// One event on the background timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BgEvent {
    pub t_ms: u32,
    pub kind: BgKind,
    pub process: String,
    pub detail: String,
}

/// "What happened": an event type and how it lines up with stutters (Appendix B rule).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WhatHappened {
    pub kind: BgKind,
    pub process: String,
    /// Plain sentence, e.g. "11 of 14 stutters started within 1 s of heavy disk use by OneDrive.exe".
    pub text: String,
    /// Stutters with this event within ±1 s.
    pub near: u32,
    pub stutters: u32,
    /// Event rate around stutters ÷ its rate over the session.
    pub ratio: f32,
    /// Both conditions of the rule hold ("likely related"); never certainty.
    pub likely: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PingTargetKind {
    /// The game's server, from the game's own connections.
    Server,
    /// The game server was unknown or did not answer, so the first ISP hop is measured instead.
    IspHop,
}

/// The list row and the report header.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchSummary {
    #[ts(type = "number")]
    pub id: i64,
    pub game_id: String,
    pub name: String,
    pub exe: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub started_ms: u64,
    #[ts(type = "number")]
    pub duration_ms: u64,
    /// Frames counted after the warm-up.
    pub frames: u32,
    pub avg_fps: Option<f32>,
    /// None when there are fewer than 1,000 frames ("Not enough frames").
    pub low1_fps: Option<f32>,
    /// None when there are fewer than 10,000 frames.
    pub low01_fps: Option<f32>,
    pub p99_ms: Option<f32>,
    pub stutters: u32,
    pub ping_median_ms: Option<f32>,
    pub ping_target: Option<String>,
    pub ping_target_kind: Option<PingTargetKind>,
    /// Why frame data is missing or partial, in plain words.
    pub frame_note: Option<String>,
}

/// Everything recorded for one run of a game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchRecord {
    pub summary: MatchSummary,
    pub samples: Vec<MatchSample>,
    pub events: Vec<BgEvent>,
    /// Session time (ms) of each stutter.
    pub stutter_ms: Vec<u32>,
    pub what_happened: Vec<WhatHappened>,
    /// What OTX.GNG changed during the session.
    pub changes: Vec<String>,
    /// Bottleneck verdict over the whole session (Step 6). None in reports saved before it existed.
    #[serde(default)]
    pub verdict: Option<bottleneck::Verdict>,
    /// Frame times (ms) in order, after the warm-up. Not sent to the UI in full; see `frame_chart`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[ts(skip)]
    pub frame_times: Vec<f32>,
    /// Frame-time chart: up to 1,200 points of (session ms, worst frame ms in that slice).
    pub frame_chart: Vec<(u32, f32)>,
}

/// What the recorder collected; [`build`] turns it into a report.
#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub game_id: String,
    pub name: String,
    pub exe: String,
    pub started_ms: u64,
    pub duration_ms: u64,
    pub samples: Vec<MatchSample>,
    pub events: Vec<BgEvent>,
    pub changes: Vec<String>,
    /// Frame times from the Core's capture, in order.
    pub frame_times: Vec<f32>,
    /// Session ms of the first present (when the capture started, relative to the session).
    pub first_frame_ms: f64,
    pub frame_note: Option<String>,
    pub ping_target: Option<String>,
    pub ping_target_kind: Option<PingTargetKind>,
}

pub const CHART_POINTS: usize = 1_200;

/// The analyzer's window for a whole session. Sample i of the window is the i-th recorded sample;
/// times are shifted so the first sample is at 0 ms.
pub fn window_of(samples: &[MatchSample], events: &[BgEvent], frames: &[f32], stutter_ms: &[f64]) -> bottleneck::BnWindow {
    let t0 = samples.first().map(|s| s.t_ms as f64).unwrap_or(0.0);
    bottleneck::BnWindow {
        samples: samples
            .iter()
            .map(|s| bottleneck::BnSample {
                cpu: s.cpu as f64,
                busiest_core: s.busiest_core as f64,
                gpu: s.gpu.map(f64::from),
                ram_available_pct: s.ram_available_pct as f64,
                hard_faults: s.hard_faults.map(f64::from),
                disk_latency_ms: s.disk_latency_ms.map(f64::from),
                ping_ms: s.ping_ms.map(f64::from),
                ..Default::default()
            })
            .collect(),
        frame_times: frames.iter().map(|&f| f as f64).collect(),
        stutter_ms: stutter_ms.iter().map(|t| t - t0).filter(|t| *t >= 0.0).collect(),
        net_busy_ms: events
            .iter()
            .filter(|e| e.kind == BgKind::Net)
            .map(|e| e.t_ms as f64 - t0)
            .collect(),
        cap_fps: None,
    }
}

pub fn build(raw: Raw, cfg: &stats::Config) -> MatchRecord {
    let st = stats::frame_stats(&raw.frame_times, cfg);
    let stutter_ms: Vec<f64> = st.stutter_at_ms.iter().map(|t| t + raw.first_frame_ms).collect();
    let what_happened = correlate::correlate(&stutter_ms, &raw.events, raw.duration_ms as f64);
    let mut pings: Vec<f32> = raw.samples.iter().filter_map(|s| s.ping_ms).collect();
    pings.sort_by(f32::total_cmp);
    let ping_median_ms = (!pings.is_empty()).then(|| pings[pings.len() / 2]);
    let frame_note = raw.frame_note.or_else(|| {
        (st.frames == 0)
            .then(|| "No frames were captured (the game may not use DirectX 10–12, or the Core service was not running).".to_string())
    });
    let summary = MatchSummary {
        id: 0,
        game_id: raw.game_id,
        name: raw.name,
        exe: raw.exe,
        started_ms: raw.started_ms,
        duration_ms: raw.duration_ms,
        frames: st.frames as u32,
        avg_fps: st.avg_fps.map(|v| v as f32),
        low1_fps: st.low1_fps.map(|v| v as f32),
        low01_fps: st.low01_fps.map(|v| v as f32),
        p99_ms: st.p99_ms.map(|v| v as f32),
        stutters: stutter_ms.len() as u32,
        ping_median_ms,
        ping_target: raw.ping_target,
        ping_target_kind: raw.ping_target_kind,
        frame_note,
    };
    let verdict = Some(bottleneck::analyze(&window_of(&raw.samples, &raw.events, &st.kept, &stutter_ms)));
    MatchRecord {
        verdict,
        frame_chart: stats::chart(&st.kept, st.kept_start_ms + raw.first_frame_ms, CHART_POINTS),
        summary,
        samples: raw.samples,
        events: raw.events,
        stutter_ms: stutter_ms.iter().map(|t| t.round() as u32).collect(),
        what_happened,
        changes: raw.changes,
        frame_times: st.kept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic run: 60 FPS for 2 min, a 100 ms hitch every 10 s, and a background disk burst
    /// within 300 ms of every hitch — the "Done when" scenario of Step 5 without a GPU.
    #[test]
    fn synthetic_run_counts_hitches_and_correlates_disk_load() {
        let frame = 1000.0 / 60.0;
        let mut ft = Vec::new();
        let mut t = 0.0f64;
        let mut hitches = Vec::new();
        let mut next_hitch = 10_000.0;
        while t < 120_000.0 {
            let f = if t >= next_hitch {
                hitches.push(t);
                next_hitch += 10_000.0;
                100.0
            } else {
                frame
            };
            ft.push(f as f32);
            t += f;
        }
        let events: Vec<BgEvent> = hitches
            .iter()
            .map(|&h| BgEvent {
                t_ms: h as u32 + 300 + 500,
                kind: BgKind::Disk,
                process: "diskload.exe".into(),
                detail: "80 MB/s".into(),
            })
            .chain((0..120).step_by(7).map(|s| BgEvent {
                t_ms: s * 1000,
                kind: BgKind::Cpu,
                process: "Discord.exe".into(),
                detail: String::new(),
            }))
            .collect();
        let rec = build(
            Raw {
                duration_ms: 121_000,
                frame_times: ft,
                first_frame_ms: 500.0,
                events,
                ..Default::default()
            },
            &stats::Config::default(),
        );
        let s = &rec.summary;
        // 11 hitches after the 2 s warm-up; the average still lands near the 60 FPS cap.
        assert_eq!(s.stutters, hitches.len() as u32);
        assert!((s.avg_fps.unwrap() - 60.0).abs() / 60.0 < 0.06, "{:?}", s.avg_fps);
        // Slowest 1 % = 70 frames: 11 hitches of 100 ms + 59 normal frames → about 33 FPS.
        assert!((s.low1_fps.unwrap() - 33.5).abs() < 1.0, "{:?}", s.low1_fps);
        let top = &rec.what_happened[0];
        assert!(top.likely && top.process == "diskload.exe", "{:?}", rec.what_happened);
        assert!(rec.what_happened.iter().all(|w| w.process != "Discord.exe" || !w.likely));
        assert!(rec.frame_chart.len() <= CHART_POINTS);
        assert_eq!(rec.stutter_ms[0], (hitches[0] + 500.0).round() as u32);
        // No samples were recorded, so the analyzer says it can't tell.
        assert_eq!(rec.verdict.as_ref().unwrap().id, bottleneck::VerdictId::Unknown);
    }

    #[test]
    fn no_frames_says_why() {
        let rec = build(Raw::default(), &stats::Config::default());
        assert!(rec.summary.frame_note.unwrap().contains("No frames"));
        assert_eq!(rec.summary.avg_fps, None);
    }
}
