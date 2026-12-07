import { describe, expect, it } from "vitest";
import { hudLines, SAMPLE } from "./hud";

const text = (lines: ReturnType<typeof hudLines>) => lines.map((l) => l.map((s) => s.text).join(""));

describe("Mini HUD preview matches the native HUD (same strings as crates/otx-hud/src/logic.rs)", () => {
  it("both styles", () => {
    expect(text(hudLines("minimal", SAMPLE))).toEqual(["144 FPS   1% 97   7.0 ms   CPU 34%   GPU 92% 71°C   Ping 28 ms"]);
    expect(text(hudLines("neon", SAMPLE))).toEqual(["144 FPS   1% low 97   7.0 ms", "CPU 34%   GPU 92% 71°C   Ping 28 ms"]);
    expect(text(hudLines("minimal", { ...SAMPLE, pingIsHop: true }))[0]).toMatch(/ISP ping 28 ms$/);
  });
  it("dashes for missing values", () => {
    const none = { fps: null, low1Fps: null, frameMs: null, cpuPct: null, gpuPct: null, gpuTempC: null, pingMs: null, pingIsHop: false };
    expect(text(hudLines("minimal", none))).toEqual(["— FPS   1% —   — ms   CPU —%   GPU —% —°C   Ping — ms"]);
  });
});
