/** Same fixtures as the Rust tests (crates/otx-sessions/src/bottleneck.rs): both ports must agree. */
import { describe, expect, it } from "vitest";
import fixtures from "../../../../data/bottleneck_fixtures.json";
import { analyzeBottleneck, type BnSample, type BnWindow } from "./bottleneck";

interface Gen {
  seconds: number;
  gpu?: number;
  core?: number;
  cpu?: number;
  ram?: number;
  fps?: number;
  jitterPct?: number;
  capFps?: number;
  stutterEveryS?: number;
  diskLatencyAtStutters?: number;
  hardFaultsAtStutters?: number;
  vram?: number;
  cpuLimit?: number;
  gpuTemp?: number;
  gpuTempWarn?: number;
  ping?: number;
  pingJitterWhenBusy?: number;
  netBusyEveryS?: number;
}

const every = (e: number | undefined, n: number, offset: number) => {
  const out: number[] = [];
  if (e === undefined) return out;
  for (let k = 1; k * e * 1000 + offset < n * 1000; k++) out.push(k * e * 1000 + offset);
  return out;
};

/** Mirrors `expand` in the Rust test. */
function expand(g: Gen): BnWindow {
  const n = g.seconds;
  const stutters = every(g.stutterEveryS, n, 400);
  const busy = every(g.netBusyEveryS, n, 0);
  const atStutter = (i: number) => stutters.some((t) => Math.abs(t - i * 1000) <= 1000);
  const atBusy = (i: number) => busy.some((t) => Math.abs(t - i * 1000) <= 1000);
  const samples: BnSample[] = Array.from({ length: n }, (_, i) => ({
    cpu: g.cpu ?? 0,
    busiestCore: g.core ?? 0,
    gpu: g.gpu ?? null,
    ramAvailablePct: g.ram ?? 40,
    hardFaults: atStutter(i) ? (g.hardFaultsAtStutters ?? 5) : 5,
    diskLatencyMs: atStutter(i) ? (g.diskLatencyAtStutters ?? 1) : 1,
    pingMs: g.ping === undefined ? null : g.ping + (atBusy(i) && i % 2 === 0 ? (g.pingJitterWhenBusy ?? 0) : 0),
    vramPct: g.vram ?? null,
    cpuLimitPct: g.cpuLimit ?? null,
    gpuTempC: g.gpuTemp ?? null,
    gpuTempWarnC: g.gpuTempWarn ?? null,
  }));
  const frameTimes: number[] = [];
  if (g.fps !== undefined) {
    const ft = 1000 / g.fps;
    const count = Math.floor(n * g.fps);
    for (let k = 0; k < count; k++) frameTimes.push(ft * (1 + ((g.jitterPct ?? 0) / 100) * [0, 1, 0, -1][k % 4]!));
  }
  return { samples, frameTimes, stutterMs: stutters, netBusyMs: busy, capFps: g.capFps ?? null };
}

describe("bottleneck analyzer (shared fixtures)", () => {
  for (const f of fixtures as { name: string; gen: Gen; expect: string; confidence?: string; also?: string[] }[]) {
    it(f.name, () => {
      const v = analyzeBottleneck(expand(f.gen));
      expect(v.id).toBe(f.expect);
      if (f.confidence) expect(v.confidence).toBe(f.confidence);
      if (f.also) expect(v.also).toEqual(f.also);
      expect(v.how.length).toBeGreaterThan(0);
    });
  }

  it("names missing data", () => {
    const v = analyzeBottleneck(expand({ seconds: 40, gpu: 90, core: 70, cpu: 40 }));
    expect(v.missing).toEqual(expect.arrayContaining(["frame times (start a session or a Benchmark Lab capture)", "VRAM budget", "ping to the game server"]));
  });
});
