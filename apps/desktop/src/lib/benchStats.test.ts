/** Same SciPy reference values as the Rust tests (crates/otx-sessions/src/ab.rs). */
import { describe, expect, it } from "vitest";
import fixtures from "../../../../data/bench_fixtures.json";
import type { RunMetrics } from "../backend/generated/RunMetrics";
import { compareRuns, headline, mannWhitney, runOrder } from "./benchStats";

const empty: RunMetrics = { frames: 0, avgFps: null, low1Fps: null, low01Fps: null, p99Ms: null, stutters: null, frameSdMs: null, pingMs: null, jitterMs: null, lossPct: null };
const run = (p: Partial<RunMetrics>): RunMetrics => ({ ...empty, ...p });

describe("Mann–Whitney U", () => {
  it("matches the SciPy reference values", () => {
    expect(fixtures.cases.length).toBeGreaterThanOrEqual(15);
    for (const c of fixtures.cases) {
      const r = mannWhitney(c.a, c.b)!;
      expect(r.u, c.name).toBe(c.u);
      expect(r.exact, c.name).toBe(c.method !== "asymptotic");
      expect(Math.abs(r.p - c.p), c.name).toBeLessThanOrEqual(r.exact ? 1e-9 : 1e-6);
    }
  });

  it("3 runs per side can never reach significance", () => {
    expect(mannWhitney([1, 2, 3], [4, 5, 6])!.p).toBeCloseTo(0.1, 12);
    const r = compareRuns([100, 101, 100.5].map((f) => run({ avgFps: f })), [150, 151, 150.5].map((f) => run({ avgFps: f })), "fps", "avgFps");
    expect(r.verdict).toBe("notEnoughRuns");
    expect(headline(r)).toMatch(/with 3 the result can never/);
  });
});

/** Deterministic normal samples (xorshift + Box–Muller). */
function rng(seed: number) {
  let s = seed >>> 0 || 1;
  const uniform = () => {
    s ^= s << 13;
    s >>>= 0;
    s ^= s >>> 17;
    s ^= s << 5;
    s >>>= 0;
    return (s + 0.5) / 4294967296;
  };
  return (mean: number, sd: number) => mean + sd * Math.sqrt(-2 * Math.log(uniform())) * Math.cos(2 * Math.PI * uniform());
}

describe("verdicts", () => {
  const sim = (normal: ReturnType<typeof rng>, fps: number, noisePct: number) =>
    run({ frames: 8000, avgFps: normal(fps, (fps * noisePct) / 100), low1Fps: normal(fps * 0.7, (fps * 0.7 * noisePct * 1.5) / 100), stutters: Math.max(0, Math.round(normal(4, 1.5))) });

  it("no effect: 'No measurable difference' at least 95% of the time", () => {
    const normal = rng(20261207);
    let none = 0;
    const trials = 1500;
    for (let t = 0; t < trials; t++) {
      const a = Array.from({ length: 5 }, () => sim(normal, 144, 1.5));
      const b = Array.from({ length: 5 }, () => sim(normal, 144, 1.5));
      if (compareRuns(a, b, "fps", "avgFps").verdict === "noDifference") none++;
    }
    expect(none / trials).toBeGreaterThanOrEqual(0.95);
  });

  it("a clear effect is Better, the mirror is Worse", () => {
    const normal = rng(42);
    let better = 0;
    let worse = 0;
    for (let t = 0; t < 200; t++) {
      const a = Array.from({ length: 5 }, () => sim(normal, 144, 1));
      const b = Array.from({ length: 5 }, () => sim(normal, 158, 1));
      if (compareRuns(a, b, "fps", "avgFps").verdict === "better") better++;
      if (compareRuns(b, a, "fps", "avgFps").verdict === "worse") worse++;
    }
    expect(better).toBeGreaterThanOrEqual(190);
    expect(worse).toBeGreaterThanOrEqual(190);
  });

  it("a guard that got worse blocks Better", () => {
    const a = [[100, 2], [100.4, 3], [99.8, 2], [100.2, 3], [100.1, 2]].map(([f, s]) => run({ avgFps: f, stutters: s }));
    const b = [[110, 9], [110.3, 10], [109.8, 9], [110.1, 11], [110.2, 10]].map(([f, s]) => run({ avgFps: f, stutters: s }));
    const r = compareRuns(a, b, "fps", "avgFps");
    expect(r.verdict).toBe("noDifference");
    expect(r.metrics.find((m) => m.metric === "stutters")!.verdict).toBe("worse");
  });

  it("a significant change inside the practical threshold doesn't count", () => {
    const a = [100, 100.01, 100.02, 100.03, 100.04].map((f) => run({ avgFps: f }));
    const b = [100.5, 100.51, 100.52, 100.53, 100.54].map((f) => run({ avgFps: f }));
    const r = compareRuns(a, b, "fps", "avgFps");
    expect(r.metrics[0]!.p).toBeCloseTo(0.007936507937, 9);
    expect(r.verdict).toBe("noDifference");
  });

  it("network tests use ping with jitter and loss as guards", () => {
    const a = [30, 31, 30.5, 30.2, 31.2].map((p) => run({ pingMs: p, jitterMs: 1, lossPct: 0 }));
    const b = [25, 25.5, 24.8, 25.1, 25.3].map((p) => run({ pingMs: p, jitterMs: 1, lossPct: 0 }));
    const r = compareRuns(a, b, "network", "pingMs");
    expect(r.verdict).toBe("better");
    expect(headline(r)).toMatch(/^Ping -1\d\.\d% \(5 vs 5 runs, p = 0\.008\)$/);
  });

  it("a metric missing from runs isn't called 'not enough runs'", () => {
    const a = [100, 101, 100.5, 100.2].map((f) => run({ avgFps: f }));
    const b = [105, 105.5, 104.8, 105.2].map((f) => run({ avgFps: f }));
    expect(headline(compareRuns(a, b, "fps", "low01Fps"))).toBe("0.1% low FPS wasn't measured in enough runs (it needs at least 10,000 frames per run).");
    expect(headline(compareRuns(a, b, "network", "pingMs"))).toMatch(/^Ping wasn't measured in enough runs \(it needs ping replies\)\.$/);
  });

  it("run orders", () => {
    expect(runOrder(5, true).join("")).toBe("ABBAABBAAB");
    expect(runOrder(4, false).join("")).toBe("AAAABBBB");
    expect(runOrder(7, true).filter((x) => x === "A")).toHaveLength(7);
  });
});
