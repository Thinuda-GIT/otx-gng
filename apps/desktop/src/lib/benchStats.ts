/** Benchmark Lab A/B statistics (Step 12, Appendix B): the exact two-sided Mann–Whitney U test and
 *  the Better / Worse / No measurable difference verdict. A port of crates/otx-sessions/src/ab.rs;
 *  both are tested against data/bench_fixtures.json (SciPy reference values), so they can't drift.
 *  Run metrics themselves (FPS, lows, P99, stutters, frame-time SD, ping) are computed in Rust from
 *  the captured frames. */
import { tr } from "../i18n";
import "../i18n/ui/lib_benchStats";
import type { AbReport } from "../backend/generated/AbReport";
import type { AbVerdict } from "../backend/generated/AbVerdict";
import type { Metric } from "../backend/generated/Metric";
import type { MetricResult } from "../backend/generated/MetricResult";
import type { RunMetrics } from "../backend/generated/RunMetrics";
import type { SideStats } from "../backend/generated/SideStats";
import type { TestKind } from "../backend/generated/TestKind";

export const EXACT_MAX = 20;
/** A verdict needs at least this many runs per side: with 3 the smallest possible p is 0.100. */
export const MIN_RUNS = 4;
export const ALPHA = 0.05;

export const ALL_METRICS: Metric[] = ["avgFps", "low1Fps", "low01Fps", "p99Ms", "stutters", "frameSdMs", "pingMs", "jitterMs", "lossPct"];

export const METRIC_LABEL: Record<Metric, string> = {
  avgFps: tr("ui.lib_benchStats.averageFps"),
  low1Fps: "1% low FPS",
  low01Fps: "0.1% low FPS",
  p99Ms: "P99 frame time (ms)",
  stutters: tr("ui.lib_benchStats.stutters"),
  frameSdMs: tr("ui.lib_benchStats.frameTimeVariationMs"),
  pingMs: tr("ui.lib_benchStats.pingMs"),
  jitterMs: tr("ui.lib_benchStats.jitterMs"),
  lossPct: tr("ui.lib_benchStats.packetLoss"),
};

export const higherIsBetter = (m: Metric) => m === "avgFps" || m === "low1Fps" || m === "low01Fps";

/** The smallest change that matters (Appendix B defaults; P99 and frame-time SD use 1 %, D-v3-20). */
export function threshold(m: Metric, meanA: number): number {
  switch (m) {
    case "avgFps":
    case "low1Fps":
    case "p99Ms":
    case "frameSdMs":
      return 0.01 * Math.abs(meanA);
    case "low01Fps":
      return 0.02 * Math.abs(meanA);
    case "stutters":
      return Math.max(1, 0.1 * Math.abs(meanA));
    case "pingMs":
      return 1;
    case "jitterMs":
      return 0.5;
    case "lossPct":
      return 0.2;
  }
}

export const GUARDS: Record<TestKind, Metric[]> = { fps: ["low1Fps", "stutters"], network: ["jitterMs", "lossPct"] };

export interface MannWhitney {
  u: number;
  p: number;
  exact: boolean;
}

/** Mid-ranks (1-based), doubled so they are whole numbers. */
function doubledRanks(all: number[]): number[] {
  const at = (k: number) => all[k]!;
  const idx = all.map((_, i) => i).sort((i, j) => at(i) - at(j));
  const r = new Array<number>(all.length).fill(0);
  let i = 0;
  while (i < idx.length) {
    let j = i;
    while (j + 1 < idx.length && at(idx[j + 1]!) === at(idx[i]!)) j++;
    for (let k = i; k <= j; k++) r[idx[k]!] = i + j + 2;
    i = j + 1;
  }
  return r;
}

/** Numerical Recipes' `erfcc` (relative error below 1.2e-7). */
export function erfc(x: number): number {
  const z = Math.abs(x);
  const t = 1 / (1 + 0.5 * z);
  const r =
    t *
    Math.exp(
      -z * z -
        1.26551223 +
        t * (1.00002368 + t * (0.37409196 + t * (0.09678418 + t * (-0.18628806 + t * (0.27886807 + t * (-1.13520398 + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277)))))))),
    );
  return x >= 0 ? r : 2 - r;
}

/** Exact two-sided test (permutation distribution of U, exact with ties) up to 20 runs per side;
 *  above that, the normal approximation with continuity and tie correction. */
export function mannWhitney(a: number[], b: number[]): MannWhitney | null {
  const na = a.length;
  const nb = b.length;
  if (na === 0 || nb === 0) return null;
  const all = [...a, ...b];
  const r2 = doubledRanks(all);
  const ra2 = r2.slice(0, na).reduce((s, x) => s + x, 0);
  const u = ra2 / 2 - (na * (na + 1)) / 2;
  const n = na + nb;
  if (na <= EXACT_MAX && nb <= EXACT_MAX) {
    const maxSum = r2.reduce((s, x) => s + x, 0);
    const counts: Float64Array[] = Array.from({ length: na + 1 }, () => new Float64Array(maxSum + 1));
    counts[0]![0] = 1;
    for (const r of r2) {
      for (let k = na; k >= 1; k--) {
        const lo = counts[k - 1]!;
        const hi = counts[k]!;
        for (let s = maxSum; s >= r; s--) {
          const add = lo[s - r]!;
          if (add !== 0) hi[s] = hi[s]! + add;
        }
      }
    }
    const dist = counts[na]!;
    let total = 0;
    let le = 0;
    let ge = 0;
    for (let s = 0; s <= maxSum; s++) {
      const c = dist[s]!;
      total += c;
      if (s <= ra2) le += c;
      if (s >= ra2) ge += c;
    }
    return { u, p: Math.min(1, (2 * Math.min(le, ge)) / total), exact: true };
  }
  const sorted = [...all].sort((x, y) => x - y);
  let tieTerm = 0;
  for (let i = 0; i < sorted.length; ) {
    let j = i;
    while (j + 1 < sorted.length && sorted[j + 1] === sorted[i]) j++;
    const t = j - i + 1;
    tieTerm += t * t * t - t;
    i = j + 1;
  }
  const mu = (na * nb) / 2;
  const v = ((na * nb) / 12) * (n + 1 - tieTerm / (n * (n - 1)));
  if (v <= 0) return { u, p: 1, exact: false };
  const z = (Math.abs(u - mu) - 0.5) / Math.sqrt(v);
  return { u, p: Math.min(1, erfc(z / Math.SQRT2)), exact: false };
}

function side(xs: number[]): SideStats {
  const n = xs.length;
  if (n === 0) return { n: 0, mean: 0, sd: 0, min: 0, max: 0 };
  const mean = xs.reduce((s, x) => s + x, 0) / n;
  const sd = n >= 2 ? Math.sqrt(xs.reduce((s, x) => s + (x - mean) ** 2, 0) / (n - 1)) : 0;
  return { n, mean, sd, min: Math.min(...xs), max: Math.max(...xs) };
}

const values = (runs: RunMetrics[], m: Metric) => runs.map((r) => r[m]).filter((v): v is number => v !== null && Number.isFinite(v));

interface Raw {
  r: MetricResult;
  sig: boolean;
  favourable: boolean;
  big: boolean;
}

function raw(m: Metric, a: number[], b: number[]): Raw {
  const sa = side(a);
  const sb = side(b);
  const na = a.length;
  const nb = b.length;
  const pooled = na + nb > 2 ? Math.sqrt((Math.max(0, na - 1) * sa.sd ** 2 + Math.max(0, nb - 1) * sb.sd ** 2) / (na + nb - 2)) : 0;
  const delta = sb.mean - sa.mean;
  const thr = threshold(m, sa.mean);
  const noiseBand = Math.max(2 * pooled, thr);
  const mw = mannWhitney(a, b);
  const enough = na >= MIN_RUNS && nb >= MIN_RUNS;
  return {
    r: {
      metric: m,
      a: sa,
      b: sb,
      delta,
      deltaPct: sa.mean !== 0 ? (100 * delta) / sa.mean : null,
      pooledSd: pooled,
      noiseBand,
      threshold: thr,
      u: mw?.u ?? null,
      p: mw?.p ?? null,
      verdict: enough ? "noDifference" : "notEnoughRuns",
    },
    sig: enough && mw !== null && mw.p <= ALPHA,
    favourable: higherIsBetter(m) ? delta > 0 : delta < 0,
    big: Math.abs(delta) >= noiseBand && delta !== 0,
  };
}

/** Side A (before / off) against side B (after / on). The report's verdict is `primary`'s. */
export function compareRuns(a: RunMetrics[], b: RunMetrics[], kind: TestKind, primary: Metric): AbReport {
  const raws = ALL_METRICS.map((m) => ({ m, va: values(a, m), vb: values(b, m) }))
    .filter(({ m, va, vb }) => m === primary || (va.length > 0 && vb.length > 0))
    .map(({ m, va, vb }) => raw(m, va, vb));
  const guardMoved = (me: Metric, worse: boolean) =>
    raws.some((g) => g.r.metric !== me && GUARDS[kind].includes(g.r.metric) && g.sig && g.favourable !== worse && Math.abs(g.r.delta) >= g.r.threshold);
  const metrics = raws.map((x) => {
    const r = { ...x.r };
    if (r.verdict !== "notEnoughRuns" && x.sig && x.big) {
      if (x.favourable && !guardMoved(r.metric, true)) r.verdict = "better";
      else if (!x.favourable && !guardMoved(r.metric, false)) r.verdict = "worse";
    }
    return r;
  });
  const verdict: AbVerdict = metrics.find((r) => r.metric === primary)?.verdict ?? "notEnoughRuns";
  return { kind, primary, verdict, metrics };
}

/** Interleaved A B B A A B B A … when the change can be toggled between runs; blocked (all A,
 *  then all B) when it needs a restart. The warm-up run comes first and doesn't count. */
export function runOrder(n: number, interleaved: boolean): ("A" | "B")[] {
  if (!interleaved) return [...Array<"A">(n).fill("A"), ...Array<"B">(n).fill("B")];
  const out: ("A" | "B")[] = [];
  let na = 0;
  let nb = 0;
  for (let i = 0; na < n || nb < n; i++) {
    const wantA = i % 4 === 0 || i % 4 === 3;
    if ((wantA && na < n) || nb >= n) {
      out.push("A");
      na++;
    } else {
      out.push("B");
      nb++;
    }
  }
  return out;
}

export const VERDICT_TEXT: Record<AbVerdict, string> = {
  better: tr("ui.lib_benchStats.better"),
  worse: tr("ui.lib_benchStats.worse"),
  noDifference: tr("ui.lib_benchStats.noMeasurableDifference"),
  notEnoughRuns: tr("ui.lib_benchStats.notEnoughRuns"),
};

/** Runs per side, from the metric measured in the most runs (average FPS is in every run with frames). */
const runsIn = (r: AbReport) => ({ a: Math.max(0, ...r.metrics.map((m) => m.a.n)), b: Math.max(0, ...r.metrics.map((m) => m.b.n)) });

/** Why a metric can be missing from a run that was measured. */
const NOT_MEASURED: Partial<Record<Metric, string>> = {
  low1Fps: "needs at least 1,000 frames per run",
  low01Fps: "needs at least 10,000 frames per run",
  pingMs: "needs ping replies",
  jitterMs: "needs ping replies",
  lossPct: "needs ping replies",
};

/** Plain-language summary of the primary metric, e.g. "1% low +4.1% (5 vs 5 runs, p = 0.008)".
 *  `runs` (runs per side) tells "too few runs" from "metric not measured". */
export function headline(r: AbReport, runs = runsIn(r)): string {
  const m = r.metrics.find((x) => x.metric === r.primary);
  const enoughRuns = runs.a >= MIN_RUNS && runs.b >= MIN_RUNS;
  if (enoughRuns && (!m || m.verdict === "notEnoughRuns")) {
    const why = NOT_MEASURED[r.primary];
    return tr("ui.lib_benchStats.wasnTMeasuredInEnough", { ms: METRIC_LABEL[r.primary].replace(/ \((ms|%)\)$/, ""), itwhy: why ? ` (it ${why})` : "" });
  }
  if (!m) return tr("ui.lib_benchStats.thisMetricWasnTMeasured");
  if (m.verdict === "notEnoughRuns") return tr("ui.lib_benchStats.needsAtLeastRunsPer", { MIN_RUNS: MIN_RUNS });
  const pct = m.deltaPct === null ? `${m.delta >= 0 ? "+" : ""}${m.delta.toFixed(2)}` : `${m.deltaPct >= 0 ? "+" : ""}${m.deltaPct.toFixed(1)}%`;
  const p = m.p === null ? "" : `, p = ${m.p < 0.001 ? "< 0.001" : m.p.toFixed(3)}`;
  return tr("ui.lib_benchStats.vsRuns", { ms: METRIC_LABEL[m.metric].replace(/ \((ms|%)\)$/, ""), pct: pct, n: m.a.n, n2: m.b.n, p: p });
}
