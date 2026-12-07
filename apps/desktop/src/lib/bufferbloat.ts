// Bufferbloat Wizard (MASTER_PROMPT Step 11.2): grading, the router guide and re-test comparison.
// Bufferbloat is queueing delay in the router or modem while the line is full. OTX.GNG can only
// measure it and calm apps on this PC; the fix for the line itself is SQM on the router.

import { tr } from "../i18n";
import "../i18n/ui/lib_bufferbloat";
import type { QualityResult, TrafficApp } from "../backend/types";

export type BloatGrade = "A+" | "A" | "B" | "C" | "D" | "F";

/** The scale shown in the UI: added latency under load, in ms (upper bounds, exclusive). */
export const GRADE_SCALE: {
  grade: BloatGrade;
  below: number | null;
  label: string;
}[] = [
  { grade: "A+", below: 5, label: tr("ui.lib_bufferbloat.under5Ms") },
  { grade: "A", below: 30, label: tr("ui.lib_bufferbloat.under30Ms") },
  { grade: "B", below: 60, label: tr("ui.lib_bufferbloat.under60Ms") },
  { grade: "C", below: 200, label: tr("ui.lib_bufferbloat.under200Ms") },
  { grade: "D", below: 400, label: tr("ui.lib_bufferbloat.under400Ms") },
  { grade: "F", below: null, label: tr("ui.lib_bufferbloat.n400MsOrMore") },
];

export function gradeFor(addedMs: number): BloatGrade {
  const a = Math.max(0, addedMs);
  for (const g of GRADE_SCALE)
    if (g.below === null || a < g.below) return g.grade;
  return "F";
}

/** Poor enough that the router guide is worth following. */
export const isPoor = (g: BloatGrade) => g === "C" || g === "D" || g === "F";

export const gradeTone = (g: BloatGrade): "ok" | "warn" | "danger" =>
  g === "A+" || g === "A" || g === "B" ? "ok" : g === "C" ? "warn" : "danger";

export interface Bloat {
  /** Added latency while downloading / uploading (NaN = that part failed). */
  downMs: number;
  upMs: number;
  /** The worse of the two, graded. Null when neither load test ran. */
  grade: BloatGrade | null;
  worstMs: number;
  /** Which direction is worse. */
  worse: "download" | "upload" | null;
}

export function analyse(
  r: Pick<QualityResult, "idleMs" | "loadedDownMs" | "loadedUpMs">,
): Bloat {
  const idle = Number.isFinite(r.idleMs) ? r.idleMs : Number.NaN;
  const add = (loaded: number) =>
    Number.isFinite(loaded) && Number.isFinite(idle)
      ? Math.max(0, loaded - idle)
      : Number.NaN;
  const downMs = add(r.loadedDownMs);
  const upMs = add(r.loadedUpMs);
  const known = [downMs, upMs].filter(Number.isFinite);
  if (!known.length)
    return { downMs, upMs, grade: null, worstMs: Number.NaN, worse: null };
  const worstMs = Math.max(...known);
  const worse = !Number.isFinite(upMs)
    ? "download"
    : !Number.isFinite(downMs)
      ? "upload"
      : upMs >= downMs
        ? "upload"
        : "download";
  return { downMs, upMs, grade: gradeFor(worstMs), worstMs, worse };
}

/** ~90% of the measured speed, rounded down to a sensible step, as SQM guides recommend. */
export function sqmLimit(mbps: number | undefined): number | null {
  if (!mbps || !Number.isFinite(mbps) || mbps <= 0) return null;
  const v = mbps * 0.9;
  const step = v >= 100 ? 5 : v >= 10 ? 1 : 0.5;
  return Math.max(step, Math.floor(v / step) * step);
}

/** The router guide, step by step. Speeds come from the same test (about 25 MB down, 10 MB up). */
export function routerGuide(
  r: Pick<QualityResult, "downMbps" | "upMbps">,
): string[] {
  const down = sqmLimit(r.downMbps);
  const up = sqmLimit(r.upMbps);
  const limits =
    down && up
      ? `Set the download limit to about ${down} Mbps and the upload limit to about ${up} Mbps (about 90% of what this test measured).`
      : "Set the download and upload limits to about 90% of your measured speeds (a full speed test gives better numbers than this short test).";
  return [
    "Open your router's admin page: usually http://192.168.0.1 or http://192.168.1.1, or the address on the label under the router. Some routers are managed from the provider's app instead.",
    'Look for "SQM", "Smart Queue Management", "Smart QoS", "Adaptive QoS", "fq_codel" or "CAKE" (often under QoS, Traffic control or Advanced). Turn it on. Not every router has it; if yours doesn\'t, a router that does, or your provider, is the fix.',
    limits,
    "Save, then run this test again. If the grade improved but your speed dropped a lot, raise the limits in small steps (about 5%). If the grade is still poor, lower them a little.",
  ];
}

export interface Comparison {
  before: BloatGrade | null;
  after: BloatGrade | null;
  /** Change of the worst added latency in ms (negative = better). */
  deltaMs: number;
  text: string;
}

export function compare(
  before: QualityResult,
  after: QualityResult,
): Comparison {
  const a = analyse(before);
  const b = analyse(after);
  const deltaMs = b.worstMs - a.worstMs;
  let text: string;
  if (!a.grade || !b.grade)
    text =
      "One of the two tests couldn't measure latency under load, so they can't be compared.";
  else if (Math.abs(deltaMs) < 5 && a.grade === b.grade)
    text = `About the same: grade ${b.grade} (${b.worstMs.toFixed(0)} ms added under load).`;
  else
    text = `${deltaMs < 0 ? "Better" : "Worse"}: grade ${a.grade} → ${b.grade}, added latency under load ${a.worstMs.toFixed(0)} → ${b.worstMs.toFixed(0)} ms.`;
  return { before: a.grade, after: b.grade, deltaMs, text };
}

/** Apps on this PC that uploaded the most during the upload part (not OTX.GNG's own test traffic). */
export function topUploaders(apps: TrafficApp[], n = 3): TrafficApp[] {
  const own = /otx|msedgewebview2/i;
  return apps
    .filter(
      (a) =>
        !own.test(a.name) &&
        !own.test(a.id) &&
        a.upKbps >= 100 &&
        a.purpose !== "game" &&
        a.purpose !== "voice" &&
        a.purpose !== "system",
    )
    .sort((a, b) => b.upKbps - a.upKbps)
    .slice(0, n);
}
