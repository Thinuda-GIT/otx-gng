import { describe, expect, it } from "vitest";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import { compareSessions, duration, sessionLabel } from "./sessions";

const base: MatchSummary = {
  id: 1, gameId: "g", name: "G", exe: "g.exe", startedMs: 0, durationMs: 600_000, frames: 100_000,
  avgFps: 100, low1Fps: 60, low01Fps: null, p99Ms: 20, stutters: 10, pingMedianMs: 30, pingTarget: null, pingTargetKind: null, frameNote: null,
};

describe("sessions helpers", () => {
  it("formats durations", () => {
    expect(duration(45_000)).toBe("45 s");
    expect(duration(125_000)).toBe("2 min 5 s");
    expect(duration(3_900_000)).toBe("1 h 5 min");
  });

  it("labels sessions without frames honestly", () => {
    expect(sessionLabel({ ...base, avgFps: null }, 60_000)).toContain("no frame data");
  });

  it("compares with the right direction per metric", () => {
    const rows = compareSessions({ ...base, avgFps: 110, p99Ms: 25, stutters: 5 }, base);
    const by = Object.fromEntries(rows.map((r) => [r.label, r]));
    expect(by["Average FPS"]!.tone).toBe("good");
    expect(by["Average FPS"]!.diff).toBe("+10 (+10%)");
    expect(by["P99 frame time"]!.tone).toBe("bad");
    expect(by["Stutters per minute"]!.tone).toBe("good");
    expect(by["0.1% low"]!.diff).toBe("—");
    expect(by["Ping"]!.tone).toBe("neutral");
  });
});

import { hexToRgb } from "../design-system/LiveChart";

describe("chart colours", () => {
  it("turns hex tokens into canvas-ready r g b", () => {
    expect(hexToRgb("#1ef2a0")).toBe("30 242 160");
    expect(hexToRgb("#fff")).toBe("255 255 255");
    expect(hexToRgb("45 226 255")).toBe("45 226 255");
  });
});
