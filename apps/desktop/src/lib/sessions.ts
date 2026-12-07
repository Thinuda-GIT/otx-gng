/** Sessions page helpers (pure, unit tested). */
import { tr } from "../i18n";
import "../i18n/ui/lib_sessions";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import { timeAgo } from "./format";

export function duration(ms: number): string {
  const m = Math.floor(ms / 60_000);
  const s = Math.round((ms % 60_000) / 1000);
  return m >= 60 ? tr("ui.lib_sessions.hMin", { m60: Math.floor(m / 60), m602: m % 60 }) : m > 0 ? tr("ui.lib_sessions.minS", { m: m, s: s }) : `${s} s`;
}

export function sessionLabel(s: MatchSummary, now = Date.now()): string {
  const fps = s.avgFps === null ? "no frame data" : `${Math.round(s.avgFps)} FPS`;
  return `${timeAgo(s.startedMs, now)} · ${duration(s.durationMs)} · ${fps}`;
}

export interface CompareRow {
  label: string;
  a: string;
  b: string;
  diff: string;
  tone: "good" | "bad" | "neutral";
}

/** Rows for "Compare": higher is better for FPS, lower for frame time, stutters and ping. */
export function compareSessions(a: MatchSummary, b: MatchSummary): CompareRow[] {
  const row = (label: string, x: number | null, y: number | null, higherBetter: boolean, digits = 0, unit = ""): CompareRow => {
    const f = (v: number | null) => (v === null ? "—" : `${v.toFixed(digits)}${unit}`);
    if (x === null || y === null) return { label, a: f(x), b: f(y), diff: "—", tone: "neutral" };
    const d = x - y;
    const pct = y !== 0 ? (d / y) * 100 : 0;
    const tone = Math.abs(pct) < 1 ? "neutral" : d > 0 === higherBetter ? "good" : "bad";
    return { label, a: f(x), b: f(y), diff: `${d > 0 ? "+" : ""}${d.toFixed(digits)}${unit} (${pct > 0 ? "+" : ""}${pct.toFixed(0)}%)`, tone };
  };
  return [
    row("Average FPS", a.avgFps, b.avgFps, true),
    row("1% low", a.low1Fps, b.low1Fps, true),
    row("0.1% low", a.low01Fps, b.low01Fps, true),
    row("P99 frame time", a.p99Ms, b.p99Ms, false, 1, " ms"),
    row("Stutters per minute", a.stutters / Math.max(1, a.durationMs / 60_000), b.stutters / Math.max(1, b.durationMs / 60_000), false, 1),
    row("Ping", a.pingMedianMs, b.pingMedianMs, false, 0, " ms"),
  ];
}
