/** Benchmark Lab 2.0 protocol (Step 12): which metric a test is about, the run plan (warm-up, then
 *  interleaved or blocked runs), how results feed the Tweak Cards (5.3) and the exports. Pure
 *  functions; the page and the store use them, vitest checks them. */
import type { AbReport } from "../backend/generated/AbReport";
import type { AbVerdict } from "../backend/generated/AbVerdict";
import type { BenchRun } from "../backend/generated/BenchRun";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import type { Metric } from "../backend/generated/Metric";
import type { RunMetrics } from "../backend/generated/RunMetrics";
import type { SystemInfo } from "../backend/generated/SystemInfo";
import type { TestKind } from "../backend/generated/TestKind";
import type { TweakCard } from "../backend/cards";
import { ALL_METRICS, headline, METRIC_LABEL, MIN_RUNS, runOrder, VERDICT_TEXT } from "./benchStats";

export type Mode = "boost" | "tweak" | "sessions";
export type Side = "A" | "B";
/** W = the warm-up run, which doesn't count. */
export type Step = "W" | Side;

export const DEFAULT_RUNS = 5;
export const DEFAULT_SECONDS = 60;
export const COUNTDOWN_S = 3;

export const CHECKLIST = [
  "Same graphics settings and resolution for every run",
  "Same scene every time: a built-in benchmark, a replay, a practice range or a fixed route",
  "Same FPS cap and V-Sync setting",
  "Laptop plugged in (and stays plugged in)",
  "Other apps closed (browsers, launchers' downloads, recording)",
] as const;

export const SCENES = ["Built-in benchmark", "Replay", "Practice range", "Fixed route"] as const;

/** What a card's test measures in game runs, or null when its effect isn't visible in a game run
 *  (a setting that reads back, disk activity, uploads, driver latency…). */
export function testFor(card: TweakCard): { kind: TestKind; primary: Metric } | null {
  const m = card.successMetric.measure.toLowerCase();
  if (/ping|round-trip|jitter/.test(m)) {
    if (/throughput/.test(m)) return null;
    return { kind: "network", primary: /spikes|jitter/.test(m) && !/^ping and/.test(m) ? "jitterMs" : "pingMs" };
  }
  if (card.successMetric.kind !== "fps" && card.successMetric.kind !== "latency") return null;
  if (m.startsWith("average")) return { kind: "fps", primary: "avgFps" };
  if (m.includes("1% low")) return { kind: "fps", primary: "low1Fps" };
  if (m.includes("variance")) return { kind: "fps", primary: "frameSdMs" };
  if (m.includes("spikes") || m.includes("stutter")) return { kind: "fps", primary: "stutters" };
  if (m.startsWith("frame time")) return { kind: "fps", primary: "p99Ms" };
  return null;
}

/** Why a card can't get a per-tweak A/B here, or null when it can. */
export function whyNotTestable(card: TweakCard): string | null {
  if (card.status === "heldBack" || card.status === "notAvailable") return "This card is held back, so there is nothing to switch.";
  if (card.appliedFrom === "gameSession") return "This change is part of the Boost session: test it with Baseline vs Boosted.";
  if (card.appliedFrom === "gameProfile") return "This is a per-game profile setting: change it in Library → the game → Profile, then compare two Sessions.";
  if (!testFor(card)) return "Its effect doesn't show in game runs. Check it with the card's own test plan below.";
  // Measurable in principle, but not by this protocol: the test would always say "No measurable
  // difference" and mislead.
  const why = NOT_BY_GAME_RUNS[card.id];
  if (why) return why;
  return null;
}

const NOT_BY_GAME_RUNS: Record<string, string> = {
  nagle: "It only changes TCP game traffic, and Benchmark Lab measures ping with ICMP, which it doesn't affect. Check it with the card's own test plan below.",
  "nic-power": "Its effect is spikes after the adapter has been idle, and the test's own pings keep the adapter awake. Check it with the card's own test plan below.",
  "fg-boost": "It only shows when background apps keep the CPU busy, and the test flags every such run as unfair. Check it with the card's own test plan below.",
};

/** Interleaved when the change applies live; blocked (all A, then all B) when it needs a restart.
 *  Baseline vs Boosted is blocked too: apps a Boost session closes stay closed after it ends, so
 *  A runs after a B run wouldn't be a real baseline. */
export const interleavable = (card: TweakCard | null) => card !== null && card.restart === "none";


export function plan(runsPerSide: number, interleaved: boolean): Step[] {
  return ["W", ...runOrder(runsPerSide, interleaved)];
}

export const sideOf = (s: Step): Side => (s === "W" ? "A" : s);

/** What to tell the user after the PC was switched to a side that needs a restart. */
export function restartNote(card: TweakCard | null): string | null {
  if (!card || card.restart === "none") return null;
  return {
    game: "Restart the game, go back to the same scene, then continue.",
    app: "Restart OTX.GNG, open Benchmark Lab again (the test continues where it stopped), then continue.",
    reboot: "Restart the PC. After it starts, open the game and Benchmark Lab again: the test continues where it stopped.",
  }[card.restart];
}

export interface DoneRun {
  step: Step;
  run: BenchRun;
}

/** Runs that count: not the warm-up. Affected runs count unless the user repeated them. */
export function counted(done: DoneRun[]): { a: RunMetrics[]; b: RunMetrics[] } {
  const a: RunMetrics[] = [];
  const b: RunMetrics[] = [];
  for (const d of done) {
    if (d.step === "A") a.push(d.run.metrics);
    else if (d.step === "B") b.push(d.run.metrics);
  }
  return { a, b };
}

/** Sessions compared as runs. Stutters become stutters per minute, since sessions differ in length. */
export function sessionRuns(s: MatchSummary[]): RunMetrics[] {
  return s.map((x) => ({
    frames: x.frames,
    avgFps: x.avgFps,
    low1Fps: x.low1Fps,
    low01Fps: x.low01Fps,
    p99Ms: x.p99Ms,
    stutters: x.frames > 0 && x.durationMs > 0 ? (x.stutters * 60_000) / x.durationMs : null,
    frameSdMs: null,
    pingMs: x.pingMedianMs,
    jitterMs: null,
    lossPct: null,
  }));
}

/* ---------- Tweak Card results (5.3) ---------- */

export interface CardResult {
  cardId: string;
  verdict: AbVerdict;
  /** e.g. "1% low +4.1% (5 vs 5 runs, p = 0.008)" */
  headline: string;
  at: number;
  windowsBuild: number | null;
  /** GPU driver versions when the test ran. */
  gpuDrivers: string[];
  /** Worse: the tweak was turned back off. */
  reverted: boolean;
  /** Browser preview: generated runs, not a measurement. */
  previewData?: boolean;
}

export function cardResult(cardId: string, r: AbReport, sys: SystemInfo | null, reverted: boolean, at = Date.now(), previewData = false): CardResult {
  return {
    previewData,
    cardId,
    verdict: r.verdict,
    headline: headline(r),
    at,
    windowsBuild: sys?.os.build ?? null,
    gpuDrivers: (sys?.gpus ?? []).map((g) => g.driverVersion ?? "").filter(Boolean),
    reverted,
  };
}

/** A Windows feature update (build change) or a GPU driver change since the test. */
export function needsRetest(r: CardResult, sys: SystemInfo | null): boolean {
  if (!sys) return false;
  if (r.windowsBuild !== null && sys.os.build !== r.windowsBuild) return true;
  const now = sys.gpus.map((g) => g.driverVersion ?? "").filter(Boolean);
  return r.gpuDrivers.length > 0 && now.length > 0 && r.gpuDrivers.join("|") !== now.join("|");
}

export type PersonalResult = "helped" | "noDifference" | "worse" | "retest" | "untested";

const dateText = (t: number) => new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });

/** What the Tweak Card shows. */
export function personal(r: CardResult | undefined, sys: SystemInfo | null): { result: PersonalResult; detail?: string } | undefined {
  if (!r || r.verdict === "notEnoughRuns") return undefined;
  if (needsRetest(r, sys)) return { result: "retest", detail: `Windows or the GPU driver changed since the test on ${dateText(r.at)}.` };
  const result: PersonalResult = r.verdict === "better" ? "helped" : r.verdict === "worse" ? "worse" : "noDifference";
  return { result, detail: `${r.previewData ? "Preview data (generated, not measured): " : ""}${r.headline}, ${dateText(r.at)}` };
}

/* ---------- Export (no personal data: no names, paths, serials or addresses) ---------- */

export interface SystemFacts {
  windows: string;
  cpu: string;
  gpus: { name: string; driver: string | null }[];
  ramGb: number;
}

export function systemFacts(i: SystemInfo): SystemFacts {
  return {
    windows: `${i.os.name}${i.os.displayVersion ? ` ${i.os.displayVersion}` : ""} (build ${i.os.build}.${i.os.ubr})`,
    cpu: i.cpu.model,
    gpus: i.gpus.map((g) => ({ name: g.name, driver: g.driverVersion })),
    ramGb: Math.round(i.ramMb / 1024),
  };
}

export interface TestRecord {
  mode: Mode;
  title: string;
  game: string;
  scene: string;
  secondsPerRun: number;
  runsPerSide: number;
  interleaved: boolean;
  sideA: string;
  sideB: string;
  done: DoneRun[];
  report: AbReport;
  system: SystemFacts | null;
  previewData: boolean;
  at: number;
}

const runCount = (done: DoneRun[]) => {
  const { a, b } = counted(done);
  return { a: a.length, b: b.length };
};

export function exportJson(t: TestRecord): string {
  return JSON.stringify({ app: "OTX.GNG", kind: "benchmark-lab", ...t, at: new Date(t.at).toISOString() }, null, 2);
}

const csvCell = (v: string | number | null) => {
  const s = v === null ? "" : String(v);
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

/** One row per run, then one row per metric of the comparison. */
export function exportCsv(t: TestRecord): string {
  const rows: (string | number | null)[][] = [["section", "step", "side", ...ALL_METRICS, "flags"]];
  t.done.forEach((d, i) =>
    rows.push(["run", i === 0 && d.step === "W" ? "warm-up" : i, sideOf(d.step), ...ALL_METRICS.map((m) => d.run.metrics[m]), d.run.flags.join("; ")]),
  );
  rows.push([]);
  rows.push(["metric", "A mean", "A sd", "B mean", "B sd", "delta", "delta %", "noise band", "p", "verdict"]);
  for (const m of t.report.metrics)
    rows.push([METRIC_LABEL[m.metric], m.a.mean, m.a.sd, m.b.mean, m.b.sd, m.delta, m.deltaPct, m.noiseBand, m.p, VERDICT_TEXT[m.verdict]]);
  if (t.previewData) rows.push([], ["note", "PREVIEW DATA (generated, not measured)"]);
  return rows.map((r) => r.map(csvCell).join(",")).join("\n") + "\n";
}

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
const num = (v: number | null, d = 2) => (v === null ? "—" : v.toFixed(d));

/** Self-contained HTML report (no scripts, no external files). */
export function exportHtml(t: TestRecord): string {
  const rows = t.report.metrics
    .map(
      (m) =>
        `<tr><td>${esc(METRIC_LABEL[m.metric])}</td><td>${num(m.a.mean)} ± ${num(m.a.sd)}</td><td>${num(m.b.mean)} ± ${num(m.b.sd)}</td><td>${m.deltaPct === null ? "—" : `${num(m.deltaPct, 1)}%`}</td><td>${num(m.p, 3)}</td><td>${esc(VERDICT_TEXT[m.verdict])}</td></tr>`,
    )
    .join("");
  const sys = t.system
    ? `<p>${esc(t.system.windows)} · ${esc(t.system.cpu)} · ${t.system.gpus.map((g) => esc(`${g.name}${g.driver ? ` (driver ${g.driver})` : ""}`)).join(", ")} · ${t.system.ramGb} GB RAM</p>`
    : "";
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>${esc(t.title)}</title><style>body{font:14px system-ui,sans-serif;margin:2rem;color:#111}table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:4px 8px;text-align:right}td:first-child,th:first-child{text-align:left}</style></head><body><h1>${esc(t.title)}</h1><p><b>${esc(VERDICT_TEXT[t.report.verdict])}</b>: ${esc(headline(t.report, runCount(t.done)))}</p><p>${esc(t.game)} · ${esc(t.scene)} · A = ${esc(t.sideA)}, B = ${esc(t.sideB)} · ${t.runsPerSide} runs per side, ${t.secondsPerRun} s each, ${t.interleaved ? "interleaved" : "blocked"} order${t.previewData ? " · PREVIEW DATA (generated, not measured)" : ""}</p>${sys}<table><tr><th>Metric</th><th>A mean ± SD</th><th>B mean ± SD</th><th>Change</th><th>p</th><th>Verdict</th></tr>${rows}</table><p>Exact two-sided Mann–Whitney U test; a change counts only with p ≤ 0.05 and a size of at least max(2 × pooled SD, the practical threshold). At least ${MIN_RUNS} runs per side are needed: with 3 the smallest possible p is 0.100.</p><p>OTX.GNG Benchmark Lab, ${esc(new Date(t.at).toISOString())}</p></body></html>`;
}
