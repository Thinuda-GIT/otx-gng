/** Browser preview / Playwright data for the Sessions page: deterministic, realistic sessions
 *  (two of the same game so Compare works, one with too few frames for the 1 % low). */
import type { BgEvent } from "./generated/BgEvent";
import type { MatchRecord } from "./generated/MatchRecord";
import type { MatchSample } from "./generated/MatchSample";
import { analyzeBottleneck, windowOfSession } from "../lib/bottleneck";

function rng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

interface Spec {
  id: number;
  gameId: string;
  name: string;
  exe: string;
  ago: number; // hours
  minutes: number;
  fps: number;
  stutterEvery: number; // seconds
  oneDrive: boolean;
  gpu: number;
}

function make(sp: Spec): MatchRecord {
  const r = rng(sp.id * 7919);
  const durationMs = sp.minutes * 60_000;
  const samples: MatchSample[] = [];
  const events: BgEvent[] = [];
  const stutterMs: number[] = [];
  for (let t = 5_000; t < durationMs; t += sp.stutterEvery * 1000 * (0.6 + r() * 0.8)) stutterMs.push(Math.round(t));
  for (let s = 1; s * 1000 < durationMs; s++) {
    const t = s * 1000;
    const near = stutterMs.some((x) => Math.abs(x - t) < 1000);
    samples.push({
      tMs: t,
      cpu: 38 + r() * 14 + (near ? 8 : 0),
      gameCpu: 24 + r() * 8,
      busiestCore: 70 + r() * 25,
      gpu: sp.gpu + r() * 4,
      ramAvailablePct: 41 + r() * 3,
      commitPct: 58 + r() * 2,
      hardFaults: near ? 20 + r() * 40 : r() * 20,
      diskReadMbs: near && sp.oneDrive ? 60 + r() * 40 : r() * 3,
      diskWriteMbs: r() * 2,
      diskLatencyMs: near && sp.oneDrive ? 12 + r() * 10 : 0.6 + r(),
      pingMs: r() < 0.01 ? null : 22 + r() * 6 + (near ? 4 : 0),
    });
    if (s % 37 === 0) events.push({ tMs: t, kind: "cpu", process: "Discord.exe", detail: `CPU ${(10 + r() * 4).toFixed(0)}%` });
  }
  if (sp.oneDrive) stutterMs.slice(0, Math.ceil(stutterMs.length * 0.8)).forEach((t) => events.push({ tMs: t + 300, kind: "disk", process: "OneDrive.exe", detail: "disk/file I/O 74 MB/s" }));
  events.push({ tMs: 2_000, kind: "otx", process: "OTX.GNG", detail: "Game Mode: Raise game priority (Above Normal)" });
  events.sort((a, b) => a.tMs - b.tMs);
  const frames = Math.round((sp.fps * durationMs) / 1000);
  const chart: [number, number][] = [];
  for (let i = 0; i < 600; i++) {
    const t = Math.round((i / 600) * durationMs);
    const st = stutterMs.some((x) => x >= t && x < t + durationMs / 600);
    chart.push([t, st ? 45 + r() * 40 : 1000 / sp.fps + r() * 2.5]);
  }
  // Synthetic frame times matching the summary (the analyzer needs at least 100).
  const ft = Array.from({ length: Math.min(frames, 5000) }, (_, i) => (1000 / sp.fps) * (1 + 0.08 * [0, 1, 0, -1][i % 4]!));
  const verdict = analyzeBottleneck(windowOfSession(samples, events, ft, stutterMs));
  const near = stutterMs.filter((s) => events.some((e) => e.kind === "disk" && Math.abs(e.tMs - s) <= 1000)).length;
  return {
    summary: {
      id: sp.id,
      gameId: sp.gameId,
      name: sp.name,
      exe: sp.exe,
      startedMs: Date.now() - sp.ago * 3_600_000,
      durationMs,
      frames,
      avgFps: sp.fps - 1.4,
      low1Fps: frames >= 1000 ? sp.fps * 0.58 : null,
      low01Fps: frames >= 10_000 ? sp.fps * 0.31 : null,
      p99Ms: (1000 / sp.fps) * 1.9,
      stutters: stutterMs.length,
      pingMedianMs: 24,
      pingTarget: "203.0.113.24",
      pingTargetKind: "server",
      frameNote: null,
    },
    samples,
    events,
    stutterMs,
    whatHappened: sp.oneDrive
      ? [
          { kind: "disk", process: "OneDrive.exe", text: `${near} of ${stutterMs.length} stutters started within 1 s of heavy disk use by OneDrive.exe (likely related)`, near, stutters: stutterMs.length, ratio: 9.4, likely: true },
          { kind: "cpu", process: "Discord.exe", text: `2 of ${stutterMs.length} stutters started within 1 s of heavy CPU use by Discord.exe (probably coincidence)`, near: 2, stutters: stutterMs.length, ratio: 1.1, likely: false },
        ]
      : [],
    changes: ["Game Mode: Raise game priority (Above Normal)", "Game Mode: Calm background apps (2 apps calmed)"],
    frameChart: chart,
    verdict,
  };
}

export const MOCK_SESSIONS: MatchRecord[] = [
  make({ id: 3, gameId: "steam:730", name: "Counter-Strike 2", exe: "cs2.exe", ago: 3, minutes: 6, fps: 240, stutterEvery: 28, oneDrive: true, gpu: 80 }),
  make({ id: 2, gameId: "steam:730", name: "Counter-Strike 2", exe: "cs2.exe", ago: 27, minutes: 5, fps: 236, stutterEvery: 70, oneDrive: false, gpu: 95 }),
  make({ id: 1, gameId: "riot:valorant", name: "VALORANT", exe: "VALORANT-Win64-Shipping.exe", ago: 50, minutes: 1, fps: 12, stutterEvery: 20, oneDrive: false, gpu: 70 }),
];
