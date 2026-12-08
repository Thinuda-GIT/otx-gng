//! What the Mini HUD shows and where: pure functions, so they are tested without a window.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// The HUD updates at most twice a second (Step 13).
pub const MIN_INTERVAL: Duration = Duration::from_millis(500);
/// Distance from the screen edge, in pixels at 100 % scaling.
pub const MARGIN: i32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "HudCorner")]
pub enum Corner {
    TopRight,
    BottomLeft,
    BottomRight,
    /// The default, and what an unknown value (an edited settings file) becomes (serde wants
    /// that variant last).
    #[default]
    #[serde(other)]
    TopLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "HudStyle")]
pub enum Style {
    /// Two lines with bright accent colours.
    Neon,
    /// One quiet line: white values, grey labels, dark backdrop. The default, and what an
    /// unknown value becomes.
    #[default]
    #[serde(other)]
    Minimal,
}

/// The numbers on the HUD; None shows "—" (not measured, or not reported by the hardware).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Values {
    pub fps: Option<f64>,
    pub low1_fps: Option<f64>,
    pub frame_ms: Option<f64>,
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub ping_ms: Option<f32>,
    /// The ping went to the first internet hop, not the game's server (shown as "ISP ping").
    pub ping_is_hop: bool,
}

/// How a piece of text is drawn; each style maps these to its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Label,
    Value,
    /// The main number (FPS).
    Main,
    /// The secondary frame numbers (1% low, frame time).
    Frames,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Seg {
    pub text: String,
    pub role: Role,
}

fn seg(text: impl Into<String>, role: Role) -> Seg {
    Seg { text: text.into(), role }
}

fn num(v: Option<f64>, decimals: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.decimals$}"),
        _ => "—".into(),
    }
}

fn num32(v: Option<f32>, decimals: usize) -> String {
    num(v.map(f64::from), decimals)
}

/// The HUD's lines, each a run of segments drawn left to right.
pub fn layout(style: Style, v: &Values) -> Vec<Vec<Seg>> {
    let fps = seg(num(v.fps, 0), Role::Main);
    let low = seg(num(v.low1_fps, 0), Role::Frames);
    let ft = seg(format!("{} ms", num(v.frame_ms, 1)), Role::Frames);
    let cpu = seg(format!("{}%", num32(v.cpu_pct, 0)), Role::Value);
    let gpu = seg(format!("{}%", num32(v.gpu_pct, 0)), Role::Value);
    let temp = seg(format!("{}°C", num32(v.gpu_temp_c, 0)), Role::Value);
    let ping = seg(format!("{} ms", num32(v.ping_ms, 0)), Role::Value);
    let l = |t: &str| seg(t, Role::Label);
    let ping_label = if v.ping_is_hop { "ISP ping " } else { "Ping " };
    match style {
        Style::Minimal => vec![vec![
            fps,
            l(" FPS   1% "),
            low,
            l("   "),
            ft,
            l("   CPU "),
            cpu,
            l("   GPU "),
            gpu,
            l(" "),
            temp,
            l("   "),
            l(ping_label),
            ping,
        ]],
        Style::Neon => vec![
            vec![fps, l(" FPS   1% low "), low, l("   "), ft],
            vec![l("CPU "), cpu, l("   GPU "), gpu, l(" "), temp, l("   "), l(ping_label), ping],
        ],
    }
}

/// Top-left position of a `size` box in `corner` of `monitor` (left, top, right, bottom).
pub fn place(corner: Corner, monitor: (i32, i32, i32, i32), size: (i32, i32), margin: i32) -> (i32, i32) {
    let (l, t, r, b) = monitor;
    let (w, h) = size;
    let x = match corner {
        Corner::TopLeft | Corner::BottomLeft => l + margin,
        Corner::TopRight | Corner::BottomRight => r - margin - w,
    };
    let y = match corner {
        Corner::TopLeft | Corner::TopRight => t + margin,
        Corner::BottomLeft | Corner::BottomRight => b - margin - h,
    };
    (x, y)
}

/// Lets an update through at most once per `MIN_INTERVAL`.
#[derive(Debug, Default)]
pub struct Pace {
    last: Option<Instant>,
}

impl Pace {
    /// How long to wait before the next update may be drawn (zero: now).
    pub fn wait(&self, now: Instant, min: Duration) -> Duration {
        self.last.map_or(Duration::ZERO, |l| (l + min).saturating_duration_since(now))
    }

    pub fn mark(&mut self, now: Instant) {
        self.last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Vec<Seg>]) -> Vec<String> {
        lines.iter().map(|l| l.iter().map(|s| s.text.as_str()).collect()).collect()
    }

    #[test]
    fn shows_every_value_and_dashes_for_missing_ones() {
        let v = Values {
            fps: Some(143.6),
            low1_fps: Some(97.2),
            frame_ms: Some(6.96),
            cpu_pct: Some(34.4),
            gpu_pct: Some(91.6),
            gpu_temp_c: Some(71.0),
            ping_ms: Some(28.3),
            ping_is_hop: false,
        };
        assert_eq!(
            text(&layout(Style::Minimal, &v)),
            ["144 FPS   1% 97   7.0 ms   CPU 34%   GPU 92% 71°C   Ping 28 ms"]
        );
        assert_eq!(
            text(&layout(Style::Neon, &v)),
            ["144 FPS   1% low 97   7.0 ms", "CPU 34%   GPU 92% 71°C   Ping 28 ms"]
        );
        let empty = text(&layout(Style::Minimal, &Values::default()));
        assert_eq!(empty, ["— FPS   1% —   — ms   CPU —%   GPU —% —°C   Ping — ms"]);
        let hop = Values { ping_is_hop: true, ..v };
        assert!(text(&layout(Style::Minimal, &hop))[0].ends_with("ISP ping 28 ms"));
        let nan = Values {
            fps: Some(f64::NAN),
            ..Default::default()
        };
        assert!(text(&layout(Style::Neon, &nan))[0].starts_with("— FPS"));
    }

    #[test]
    fn places_in_each_corner_inside_the_monitor() {
        let m = (1920, 0, 3840, 1080); // second monitor
        assert_eq!(place(Corner::TopLeft, m, (300, 40), 12), (1932, 12));
        assert_eq!(place(Corner::TopRight, m, (300, 40), 12), (3528, 12));
        assert_eq!(place(Corner::BottomLeft, m, (300, 40), 12), (1932, 1028));
        assert_eq!(place(Corner::BottomRight, m, (300, 40), 12), (3528, 1028));
    }

    #[test]
    fn at_most_twice_a_second() {
        let t0 = Instant::now();
        let mut p = Pace::default();
        assert_eq!(p.wait(t0, MIN_INTERVAL), Duration::ZERO);
        p.mark(t0);
        assert_eq!(p.wait(t0 + Duration::from_millis(100), MIN_INTERVAL), Duration::from_millis(400));
        assert_eq!(p.wait(t0 + Duration::from_millis(600), MIN_INTERVAL), Duration::ZERO);
    }

    #[test]
    fn settings_names() {
        assert_eq!(serde_json::to_string(&Corner::BottomRight).unwrap(), "\"bottomRight\"");
        assert_eq!(serde_json::from_str::<Style>("\"neon\"").unwrap(), Style::Neon);
        // An unknown value from an edited settings file falls back instead of failing the whole
        // automation config.
        assert_eq!(serde_json::from_str::<Corner>("\"middle\"").unwrap(), Corner::TopLeft);
        assert_eq!(serde_json::from_str::<Style>("\"rainbow\"").unwrap(), Style::Minimal);
    }
}
