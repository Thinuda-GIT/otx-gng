//! "What happened" (Appendix B): an event type is *likely related* to stutters only when it occurs
//! within ±1 s of at least 3 stutters **and** its rate around stutters is at least twice its rate
//! over the whole session. Counts are always shown; certainty is never claimed.

use crate::{BgEvent, BgKind, WhatHappened};
use std::collections::BTreeMap;

pub const WINDOW_MS: f64 = 1_000.0;
pub const MIN_STUTTERS: u32 = 3;
pub const MIN_RATIO: f64 = 2.0;

fn what(kind: BgKind) -> &'static str {
    match kind {
        BgKind::Cpu => "heavy CPU use by",
        BgKind::Disk => "heavy disk use by",
        BgKind::Net => "heavy network use by",
        BgKind::Update => "update activity by",
        BgKind::Defender => "a Defender scan",
        BgKind::Start => "the start of",
        BgKind::Otx => "an OTX.GNG action:",
    }
}

/// Merged ±window intervals around the stutters, clipped to the session.
fn windows(stutters: &[f64], session_ms: f64, w: f64) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = stutters.iter().map(|&s| ((s - w).max(0.0), (s + w).min(session_ms))).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Every event type that occurs near at least one stutter, most related first.
pub fn correlate(stutters_ms: &[f64], events: &[BgEvent], session_ms: f64) -> Vec<WhatHappened> {
    if stutters_ms.is_empty() || session_ms <= 0.0 {
        return vec![];
    }
    let win = windows(stutters_ms, session_ms, WINDOW_MS);
    let win_len: f64 = win.iter().map(|(a, b)| b - a).sum();
    let in_win = |t: f64| win.iter().any(|&(a, b)| t >= a && t <= b);

    let mut groups: BTreeMap<(String, String), (BgKind, String, Vec<f64>)> = BTreeMap::new();
    for e in events {
        groups
            .entry((format!("{:?}", e.kind), e.process.to_ascii_lowercase()))
            .or_insert_with(|| (e.kind, e.process.clone(), Vec::new()))
            .2
            .push(e.t_ms as f64);
    }

    let n = stutters_ms.len() as u32;
    let mut out = Vec::new();
    for (kind, process, times) in groups.into_values() {
        let near = stutters_ms
            .iter()
            .filter(|&&s| times.iter().any(|&t| (t - s).abs() <= WINDOW_MS))
            .count() as u32;
        if near == 0 {
            continue;
        }
        let around = times.iter().filter(|&&t| in_win(t)).count() as f64;
        let rate_near = if win_len > 0.0 { around / win_len } else { 0.0 };
        let rate_all = times.len() as f64 / session_ms;
        let ratio = if rate_all > 0.0 { rate_near / rate_all } else { 0.0 };
        let likely = near >= MIN_STUTTERS && ratio >= MIN_RATIO;
        let subject = if kind == BgKind::Defender {
            what(kind).to_string()
        } else {
            format!("{} {}", what(kind), process)
        };
        let text = format!(
            "{near} of {n} stutters started within 1 s of {subject}{}",
            if likely { " (likely related)" } else { " (probably coincidence)" }
        );
        out.push(WhatHappened {
            kind,
            process,
            text,
            near,
            stutters: n,
            ratio: ratio as f32,
            likely,
        });
    }
    out.sort_by(|a, b| b.likely.cmp(&a.likely).then(b.near.cmp(&a.near)).then(b.ratio.total_cmp(&a.ratio)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: u32, kind: BgKind, p: &str) -> BgEvent {
        BgEvent {
            t_ms: t,
            kind,
            process: p.into(),
            detail: String::new(),
        }
    }

    #[test]
    fn disk_bursts_at_stutters_are_likely_related() {
        // 10-minute session, 14 stutters; OneDrive disk bursts at 11 of them and nowhere else.
        let stutters: Vec<f64> = (0..14).map(|i| 20_000.0 + i as f64 * 40_000.0).collect();
        let events: Vec<BgEvent> = stutters
            .iter()
            .take(11)
            .map(|&s| ev(s as u32 + 300, BgKind::Disk, "OneDrive.exe"))
            .collect();
        let r = correlate(&stutters, &events, 600_000.0);
        assert_eq!(r.len(), 1);
        assert!(r[0].likely, "{:?}", r[0]);
        assert_eq!((r[0].near, r[0].stutters), (11, 14));
        assert_eq!(
            r[0].text,
            "11 of 14 stutters started within 1 s of heavy disk use by OneDrive.exe (likely related)"
        );
    }

    #[test]
    fn constant_activity_is_not_blamed() {
        // Discord uses CPU every second of the session: near every stutter, but no more than anywhere else.
        let stutters = [10_000.0, 50_000.0, 90_000.0, 130_000.0];
        let events: Vec<BgEvent> = (0..180).map(|s| ev(s * 1000, BgKind::Cpu, "Discord.exe")).collect();
        let r = correlate(&stutters, &events, 180_000.0);
        assert_eq!(r[0].near, 4);
        assert!(!r[0].likely, "ratio {}", r[0].ratio);
        assert!(r[0].text.ends_with("(probably coincidence)"));
    }

    #[test]
    fn two_matches_are_not_enough() {
        let stutters = [10_000.0, 50_000.0, 90_000.0];
        let events = [
            ev(10_200, BgKind::Update, "TiWorker.exe"),
            ev(50_100, BgKind::Update, "TiWorker.exe"),
        ];
        let r = correlate(&stutters, &events, 120_000.0);
        assert!(!r[0].likely);
    }

    #[test]
    fn no_stutters_no_claims() {
        assert!(correlate(&[], &[ev(1, BgKind::Disk, "x")], 10_000.0).is_empty());
    }

    #[test]
    fn events_far_from_stutters_are_left_out() {
        let r = correlate(&[10_000.0], &[ev(60_000, BgKind::Disk, "x.exe")], 120_000.0);
        assert!(r.is_empty());
    }
}
