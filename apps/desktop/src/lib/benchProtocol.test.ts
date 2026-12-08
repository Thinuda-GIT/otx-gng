import { describe, expect, it } from "vitest";
import { TWEAK_CARDS } from "../backend/cards";
import type { BenchRun } from "../backend/generated/BenchRun";
import type { RunMetrics } from "../backend/generated/RunMetrics";
import type { SystemInfo } from "../backend/generated/SystemInfo";
import { MOCK_SYSTEM } from "../backend/mockData";
import { cardResult, counted, exportCsv, exportHtml, interleavable, needsRetest, personal, plan, restartNote, sessionRuns, systemFacts, testFor, whyNotTestable, type TestRecord } from "./benchProtocol";
import { compareRuns } from "./benchStats";

const card = (id: string) => TWEAK_CARDS.find((c) => c.id === id)!;
const m = (p: Partial<RunMetrics>): RunMetrics => ({ frames: 5000, avgFps: null, low1Fps: null, low01Fps: null, p99Ms: null, stutters: null, frameSdMs: null, pingMs: null, jitterMs: null, lossPct: null, ...p });
const run = (p: Partial<RunMetrics>, flags: string[] = []): BenchRun => ({ metrics: m(p), flags, seconds: 60 });

describe("what a card's test measures", () => {
  it("maps success metrics to the main metric", () => {
    expect(testFor(card("game-mode"))).toEqual({ kind: "fps", primary: "low1Fps" });
    expect(testFor(card("game-dvr"))).toEqual({ kind: "fps", primary: "avgFps" });
    expect(testFor(card("core-unpark"))?.primary).toBe("low1Fps");
    expect(testFor(card("nagle"))).toEqual({ kind: "network", primary: "pingMs" });
    expect(testFor(card("nic-power"))).toEqual({ kind: "network", primary: "jitterMs" });
    expect(testFor(card("do-bandwidth-limit"))).toEqual({ kind: "network", primary: "pingMs" });
    expect(testFor(card("windowed-optimizations"))?.primary).toBe("p99Ms");
  });

  it("says why some cards can't be tested with game runs", () => {
    expect(whyNotTestable(card("mouse-accel"))).toMatch(/doesn't show in game runs/);
    expect(whyNotTestable(card("sysmain"))).toMatch(/doesn't show/);
    expect(whyNotTestable(card("net-throttle"))).toMatch(/doesn't show/);
    expect(whyNotTestable(card("power-mode-best"))).toMatch(/Baseline vs Boosted/);
    expect(whyNotTestable(card("gpu-pref"))).toMatch(/profile setting/);
    expect(whyNotTestable(card("msi-mode"))).toMatch(/held back/);
    expect(whyNotTestable(card("nagle"))).toMatch(/ICMP/);
    expect(whyNotTestable(card("nic-power"))).toMatch(/awake/);
    expect(whyNotTestable(card("fg-boost"))).toMatch(/background apps/);
    expect(whyNotTestable(card("game-mode"))).toBeNull();
  });
});

describe("run plan", () => {
  it("starts with a warm-up and uses blocked order for restarts", () => {
    expect(plan(5, true).join("")).toBe("WABBAABBAAB");
    expect(interleavable(card("game-mode"))).toBe(true);
    expect(interleavable(card("hags"))).toBe(false);
    expect(interleavable(null)).toBe(false); // Baseline vs Boosted: closed apps stay closed
    expect(plan(4, interleavable(card("hags"))).join("")).toBe("WAAAABBBB");
    expect(restartNote(card("hags"))).toMatch(/Restart the PC/);
    expect(restartNote(card("windowed-optimizations"))).toMatch(/Restart the game/);
    expect(restartNote(card("game-mode"))).toBeNull();
  });

  it("the warm-up never counts", () => {
    const c = counted([
      { step: "W", run: run({ avgFps: 1 }) },
      { step: "A", run: run({ avgFps: 2 }) },
      { step: "B", run: run({ avgFps: 3 }) },
    ]);
    expect(c.a.map((x) => x.avgFps)).toEqual([2]);
    expect(c.b.map((x) => x.avgFps)).toEqual([3]);
  });

  it("sessions compare stutters per minute", () => {
    const [r] = sessionRuns([{ id: 1, gameId: "g", name: "G", exe: "g.exe", startedMs: 0, durationMs: 600_000, frames: 60_000, avgFps: 100, low1Fps: 70, low01Fps: null, p99Ms: 14, stutters: 20, pingMedianMs: 30, pingTarget: null, frameNote: null } as never]);
    expect(r!.stutters).toBe(2);
    expect(r!.pingMs).toBe(30);
  });
});

describe("Tweak Card results (5.3)", () => {
  const sys = structuredClone(MOCK_SYSTEM.info) as SystemInfo;
  const a = [100, 101, 100.5, 100.2, 100.8].map((f) => m({ low1Fps: f }));
  const b = [105, 105.5, 104.8, 105.2, 105.9].map((f) => m({ low1Fps: f }));
  const report = compareRuns(a, b, "fps", "low1Fps");

  it("shows the headline on the card, like the spec's example", () => {
    const r = cardResult("game-mode", report, sys, false, Date.UTC(2026, 11, 12));
    const p = personal(r, sys)!;
    expect(p.result).toBe("helped");
    expect(p.detail).toMatch(/^1% low FPS \+4\.\d% \(5 vs 5 runs, p = 0\.008\), /);
  });

  it("asks for a re-test after a Windows feature update or a GPU driver change", () => {
    const r = cardResult("game-mode", report, sys, false);
    expect(needsRetest(r, sys)).toBe(false);
    const updated = structuredClone(sys);
    updated.os.build += 1;
    expect(personal(r, updated)?.result).toBe("retest");
    const driver = structuredClone(sys);
    driver.gpus[0]!.driverVersion = "32.0.15.9999";
    expect(needsRetest(r, driver)).toBe(true);
  });

  it("preview results say so on the card", () => {
    const r = cardResult("game-mode", report, sys, false, Date.UTC(2026, 11, 12), true);
    expect(personal(r, sys)?.detail).toMatch(/^Preview data \(generated, not measured\): 1% low/);
  });

  it("not enough runs shows nothing on the card", () => {
    const few = compareRuns(a.slice(0, 3), b.slice(0, 3), "fps", "low1Fps");
    expect(personal(cardResult("x", few, sys, false), sys)).toBeUndefined();
  });
});

describe("exports", () => {
  const sys = structuredClone(MOCK_SYSTEM.info) as SystemInfo;
  const done = [
    { step: "W" as const, run: run({ avgFps: 140 }) },
    { step: "A" as const, run: run({ avgFps: 144 }, ['Other apps, "busy"']) },
    { step: "B" as const, run: run({ avgFps: 150 }) },
  ];
  const { a, b } = counted(done);
  const t: TestRecord = {
    mode: "boost",
    title: "Benchmark Lab: <Baseline> vs Boosted",
    game: "cs2.exe",
    scene: "Practice range",
    secondsPerRun: 60,
    runsPerSide: 1,
    interleaved: true,
    sideA: "Baseline",
    sideB: "Boosted",
    done,
    report: compareRuns(a, b, "fps", "avgFps"),
    system: systemFacts(sys),
    previewData: true,
    at: 0,
  };

  it("CSV has one row per run and quotes awkward text", () => {
    const csv = exportCsv(t);
    expect(csv.split("\n")[1]).toMatch(/^run,warm-up,A,/);
    expect(csv).toContain('"Other apps, ""busy"""');
    expect(csv.trimEnd().split("\n").at(-1)).toBe('note,"PREVIEW DATA (generated, not measured)"');
  });

  it("HTML is self-contained, escaped, and labels preview data", () => {
    const html = exportHtml(t);
    expect(html).toContain("&lt;Baseline&gt;");
    expect(html).not.toMatch(/<script|https?:\/\//);
    expect(html).toContain("PREVIEW DATA");
    expect(html).toContain(sys.cpu.model);
  });

  it("system facts carry no personal data", () => {
    const f = JSON.stringify(systemFacts(sys));
    expect(Object.keys(systemFacts(sys)).sort()).toEqual(["cpu", "gpus", "ramGb", "windows"]);
    expect(f).not.toMatch(/\\Users\\|@/);
  });
});
