import { describe, expect, it } from "vitest";
import type { QualityResult, TrafficApp } from "../backend/types";
import {
  analyse,
  compare,
  GRADE_SCALE,
  gradeFor,
  isPoor,
  routerGuide,
  sqmLimit,
  topUploaders,
} from "./bufferbloat";

const res = (
  idleMs: number,
  loadedDownMs: number,
  loadedUpMs: number,
  extra: Partial<QualityResult> = {},
): QualityResult => ({
  target: "x",
  method: "ICMP",
  pingMs: idleMs,
  jitterMs: 1,
  lossPct: 0,
  idleMs,
  loadedDownMs,
  loadedUpMs,
  dataUsedMB: 35,
  ...extra,
});

describe("bufferbloat grading", () => {
  it("follows the spec scale at every boundary", () => {
    expect(
      [0, 4.9, 5, 29.9, 30, 59.9, 60, 199, 200, 399, 400, 2000].map(gradeFor),
    ).toEqual(["A+", "A+", "A", "A", "B", "B", "C", "C", "D", "D", "F", "F"]);
    expect(gradeFor(-3)).toBe("A+");
    expect(GRADE_SCALE.map((g) => g.grade)).toEqual([
      "A+",
      "A",
      "B",
      "C",
      "D",
      "F",
    ]);
    expect(["C", "D", "F"].every((g) => isPoor(g as never))).toBe(true);
    expect(isPoor("B")).toBe(false);
  });

  it("grades the worse direction and survives a failed half", () => {
    const b = analyse(res(20, 45, 180));
    expect(b).toMatchObject({
      downMs: 25,
      upMs: 160,
      worstMs: 160,
      grade: "C",
      worse: "upload",
    });
    expect(analyse(res(20, 30, Number.NaN))).toMatchObject({
      grade: "A",
      worse: "download",
    });
    expect(analyse(res(20, Number.NaN, Number.NaN)).grade).toBeNull();
    expect(analyse(res(Number.NaN, 50, 60)).grade).toBeNull();
    expect(analyse(res(30, 25, 28)).grade).toBe("A+"); // faster under load counts as 0
  });

  it("suggests ~90% limits and never claims OTX fixes the router", () => {
    expect(sqmLimit(500)).toBe(450);
    expect(sqmLimit(48)).toBe(43);
    expect(sqmLimit(9)).toBe(8);
    expect(sqmLimit(undefined)).toBeNull();
    const g = routerGuide({ downMbps: 500, upMbps: 48 }).join(" ");
    expect(g).toContain("about 450 Mbps");
    expect(g).toContain("about 43 Mbps");
    expect(g).toMatch(/SQM/);
    expect(routerGuide({}).join(" ")).toContain("about 90%");
    expect(g.toLowerCase()).not.toMatch(/otx\.gng (fixes|removes|cures)/);
  });

  it("compares a re-test", () => {
    expect(compare(res(20, 60, 300), res(20, 25, 30)).text).toBe(
      "Better: grade D → A, added latency under load 280 → 10 ms.",
    );
    expect(compare(res(20, 60, 30), res(20, 62, 30)).text).toMatch(
      /^About the same: grade B/,
    );
    expect(compare(res(20, 25, 30), res(20, 120, 30)).text).toMatch(/^Worse/);
    expect(
      compare(res(20, Number.NaN, Number.NaN), res(20, 25, 30)).text,
    ).toMatch(/can't be compared/);
  });

  it("lists other apps that uploaded during the test, not OTX.GNG or the game", () => {
    const app = (
      name: string,
      upKbps: number,
      purpose: TrafficApp["purpose"] = "cloud-sync",
    ): TrafficApp => ({
      id: name,
      name,
      downKbps: 0,
      upKbps,
      purpose,
      history: [],
    });
    const top = topUploaders([
      app("OneDrive", 9000),
      app("msedgewebview2.exe", 90000, "browser"),
      app("cs2", 400, "game"),
      app("Discord", 800, "voice"),
      app("Dropbox", 3000),
      app("idle", 20),
    ]);
    expect(top.map((a) => a.name)).toEqual(["OneDrive", "Dropbox"]);
  });
});
