//! Export a session as JSON (everything, including every frame time), CSV (one row per second)
//! or a self-contained HTML report (no scripts, no external files, no network).

use crate::{MatchRecord, PingTargetKind};
use std::fmt::Write as _;

pub fn json(rec: &MatchRecord) -> String {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Full<'a> {
        #[serde(flatten)]
        rec: &'a MatchRecord,
        frame_times_ms: &'a [f32],
    }
    serde_json::to_string_pretty(&Full {
        rec,
        frame_times_ms: &rec.frame_times,
    })
    .unwrap_or_default()
}

fn opt(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.2}")).unwrap_or_default()
}

fn csv_field(s: &str) -> String {
    // Quote always; neutralise spreadsheet formulas (CSV injection).
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

pub fn csv(rec: &MatchRecord) -> String {
    let mut out = String::from(
        "t_s,cpu_pct,game_cpu_pct,busiest_core_pct,gpu_pct,ram_available_pct,commit_pct,hard_faults_per_s,disk_read_mbs,disk_write_mbs,disk_latency_ms,ping_ms,stutters,events\n",
    );
    for (i, s) in rec.samples.iter().enumerate() {
        let next = rec.samples.get(i + 1).map(|n| n.t_ms).unwrap_or(u32::MAX);
        let stutters = rec.stutter_ms.iter().filter(|&&t| t >= s.t_ms && t < next).count();
        let events: Vec<String> = rec
            .events
            .iter()
            .filter(|e| e.t_ms >= s.t_ms && e.t_ms < next)
            .map(|e| format!("{:?} {}", e.kind, e.process))
            .collect();
        let _ = writeln!(
            out,
            "{:.1},{:.2},{},{:.2},{},{:.2},{:.2},{},{},{},{},{},{},{}",
            s.t_ms as f32 / 1000.0,
            s.cpu,
            opt(s.game_cpu),
            s.busiest_core,
            opt(s.gpu),
            s.ram_available_pct,
            s.commit_pct,
            opt(s.hard_faults),
            opt(s.disk_read_mbs),
            opt(s.disk_write_mbs),
            opt(s.disk_latency_ms),
            opt(s.ping_ms),
            stutters,
            csv_field(&events.join("; ")),
        );
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn num(v: Option<f32>, digits: usize, unit: &str) -> String {
    v.map(|x| format!("{x:.digits$}{unit}")).unwrap_or_else(|| "—".into())
}

/// Frame-time chart as inline SVG with stutter markers.
fn svg(rec: &MatchRecord) -> String {
    let (w, h) = (900.0f32, 220.0f32);
    let pts = &rec.frame_chart;
    if pts.is_empty() {
        return "<p>No frame data.</p>".into();
    }
    let t_max = pts.last().map(|p| p.0).unwrap_or(1).max(1) as f32;
    let y_max = pts.iter().map(|p| p.1).fold(1.0f32, f32::max).min(200.0) * 1.1;
    let x = |t: u32| t as f32 / t_max * w;
    let y = |v: f32| h - (v.min(y_max) / y_max * h);
    let mut path = String::new();
    for (i, p) in pts.iter().enumerate() {
        let _ = write!(path, "{}{:.1},{:.1} ", if i == 0 { "M" } else { "L" }, x(p.0), y(p.1));
    }
    let mut marks = String::new();
    for &t in &rec.stutter_ms {
        let _ = write!(marks, r#"<line x1="{0:.1}" x2="{0:.1}" y1="0" y2="{h}" class="st"/>"#, x(t));
    }
    format!(
        r#"<svg viewBox="0 0 {w} {h}" role="img" aria-label="Frame times over the session, stutters marked in red">{marks}<path d="{path}" class="ft"/><text x="4" y="14">{y_max:.0} ms</text></svg>"#
    )
}

pub fn html(rec: &MatchRecord) -> String {
    let s = &rec.summary;
    let mins = s.duration_ms / 60_000;
    let secs = (s.duration_ms / 1000) % 60;
    let low1 = if s.low1_fps.is_some() {
        num(s.low1_fps, 0, "")
    } else {
        "Not enough frames".into()
    };
    let low01 = if s.low01_fps.is_some() {
        num(s.low01_fps, 0, "")
    } else {
        "Not enough frames".into()
    };
    let ping_label = match s.ping_target_kind {
        Some(PingTargetKind::Server) => "Ping to the game server",
        Some(PingTargetKind::IspHop) => "Ping to your first ISP hop (the game server did not answer)",
        None => "Ping",
    };
    let mut what = String::new();
    for w in &rec.what_happened {
        let _ = write!(what, "<li>{}</li>", esc(&w.text));
    }
    if what.is_empty() {
        what = "<li>Nothing in the background lined up with stutters.</li>".into();
    }
    let mut events = String::new();
    for e in rec.events.iter().take(500) {
        let _ = write!(
            events,
            "<tr><td>{:.0} s</td><td>{:?}</td><td>{}</td><td>{}</td></tr>",
            e.t_ms as f32 / 1000.0,
            e.kind,
            esc(&e.process),
            esc(&e.detail)
        );
    }
    let mut changes = String::new();
    for c in &rec.changes {
        let _ = write!(changes, "<li>{}</li>", esc(c));
    }
    if changes.is_empty() {
        changes = "<li>None.</li>".into();
    }
    let verdict = rec
        .verdict
        .as_ref()
        .map(|v| {
            let mut how = String::new();
            for h in &v.how {
                let _ = write!(how, "<li>{}</li>", esc(h));
            }
            format!(
                "<h2>Bottleneck: {} <small>({:?} confidence)</small></h2><p>{}</p><details><summary>How we decided</summary><ul>{how}</ul></details>",
                esc(&v.title),
                v.confidence,
                esc(&v.advice)
            )
        })
        .unwrap_or_default();
    let note = s
        .frame_note
        .as_deref()
        .map(|n| format!(r#"<p class="note">{}</p>"#, esc(n)))
        .unwrap_or_default();
    format!(
        r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>{name} — OTX.GNG session report</title>
<style>
body{{font:15px/1.5 system-ui,sans-serif;background:#0b0f17;color:#e6edf6;margin:0;padding:32px;max-width:980px}}
h1{{margin:0 0 4px}} .sub{{color:#9aa7b8;margin-bottom:24px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:12px;margin-bottom:24px}}
.tile{{background:#141b27;border:1px solid #243044;border-radius:12px;padding:12px}}
.tile b{{display:block;font-size:22px}} .tile span{{color:#9aa7b8;font-size:13px}}
svg{{width:100%;height:auto;background:#141b27;border-radius:12px}} .ft{{fill:none;stroke:#36d399;stroke-width:1.2}}
.st{{stroke:#ff5470;stroke-width:1;opacity:.6}} text{{fill:#9aa7b8;font-size:11px}}
table{{border-collapse:collapse;width:100%;font-size:13px}} td{{border-bottom:1px solid #243044;padding:4px 8px}}
.note{{color:#f5b942}} footer{{color:#9aa7b8;font-size:12px;margin-top:32px}}
</style></head><body>
<h1>{name}</h1>
<div class="sub">{exe} · {mins} min {secs} s · {frames} frames after a {warm} s warm-up</div>
{note}
<div class="grid">
<div class="tile"><span>Average FPS</span><b>{avg}</b></div>
<div class="tile"><span>1% low</span><b>{low1}</b></div>
<div class="tile"><span>0.1% low</span><b>{low01}</b></div>
<div class="tile"><span>P99 frame time</span><b>{p99}</b></div>
<div class="tile"><span>Stutters</span><b>{stutters}</b></div>
<div class="tile"><span>{ping_label}</span><b>{ping}</b></div>
</div>
{verdict}
<h2>Frame times</h2>
{svg}
<h2>What happened</h2><ul>{what}</ul>
<h2>What OTX.GNG changed</h2><ul>{changes}</ul>
<h2>Background timeline</h2><table>{events}</table>
<footer>Created by OTX.GNG. Frame times are the intervals between the game's own presents (CPU-side pacing).
Stutter: a frame at least 2.5× the median and 5 ms above it. "Likely related" means the event happened within 1 s of
at least 3 stutters and twice as often around stutters as overall — a hint, not proof.</footer>
</body></html>
"#,
        name = esc(&s.name),
        exe = esc(&s.exe),
        frames = s.frames,
        warm = 2,
        avg = num(s.avg_fps, 0, ""),
        p99 = num(s.p99_ms, 1, " ms"),
        stutters = s.stutters,
        ping = num(s.ping_median_ms, 0, " ms"),
        svg = svg(rec),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BgEvent, BgKind, MatchSample, MatchSummary};

    fn rec() -> MatchRecord {
        MatchRecord {
            summary: MatchSummary {
                name: "<script>alert(1)</script>".into(),
                exe: "game.exe".into(),
                avg_fps: Some(60.0),
                frames: 600,
                ..Default::default()
            },
            samples: vec![
                MatchSample {
                    t_ms: 0,
                    cpu: 10.0,
                    ..Default::default()
                },
                MatchSample {
                    t_ms: 1000,
                    cpu: 20.0,
                    ping_ms: Some(23.0),
                    ..Default::default()
                },
            ],
            events: vec![BgEvent {
                t_ms: 1200,
                kind: BgKind::Disk,
                process: "=cmd|calc".into(),
                detail: "40 MB/s".into(),
            }],
            stutter_ms: vec![1100],
            frame_chart: vec![(0, 16.6), (1100, 60.0), (2000, 16.6)],
            frame_times: vec![16.6, 60.0],
            ..Default::default()
        }
    }

    #[test]
    fn html_is_escaped_and_self_contained() {
        let h = html(&rec());
        assert!(!h.contains("<script>"));
        assert!(h.contains("&lt;script&gt;"));
        assert!(!h.contains("http://") && !h.contains("https://"), "no external resources");
        assert!(h.contains("<svg") && h.contains("Not enough frames"));
    }

    #[test]
    fn csv_has_one_row_per_second_and_no_formulas() {
        let c = csv(&rec());
        let lines: Vec<&str> = c.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[2].starts_with("1.0,20.00,"));
        assert!(lines[2].contains(",23.00,1,"), "{}", lines[2]);
        assert!(lines[2].ends_with("\"Disk =cmd|calc\""), "{}", lines[2]);
        assert_eq!(csv_field("=cmd|calc"), "\"'=cmd|calc\"");
    }

    #[test]
    fn json_includes_every_frame() {
        let j: serde_json::Value = serde_json::from_str(&json(&rec())).unwrap();
        assert_eq!(j["frameTimesMs"].as_array().unwrap().len(), 2);
        assert_eq!(j["summary"]["exe"], "game.exe");
    }
}
