import { describe, expect, it } from "vitest";
import { mockCheckupReport } from "../backend/mockCheckup";
import type { RepairId } from "../backend/generated/RepairId";
import { CATEGORIES, checkupScore, repairOf, safeFixes, sortFindings, summarize } from "./checkup";
import { computeHealth } from "./healthScore";

const base = { ramAvailablePct: 50, commitPct: 40, backgroundCpuPct: 2, backgroundGpuPct: 1, diskActivePct: 5, pingMs: 20, jitterMs: 2, lossPct: 0, powerPlan: "high" as const, startupApps: 3 };

describe("PC Checkup helpers", () => {
  it("every finding belongs to a known category", () => {
    const r = mockCheckupReport(true, new Set());
    const ids = new Set(CATEGORIES.map((c) => c.id));
    for (const f of r.findings) expect(ids.has(f.category)).toBe(true);
  });

  it("summarize counts each status and can skip what the Health Score measures already", () => {
    const r = mockCheckupReport(false, new Set());
    const all = summarize(r.findings);
    expect(all.problems + all.canImprove + all.ok + all.unknown).toBe(r.findings.length);
    const own = summarize(r.findings, true);
    // power.plan (problem) and drivers.startup (canImprove) are counted by their own factors.
    expect(own.problems).toBe(all.problems - 1);
    expect(own.canImprove).toBe(all.canImprove - 1);
  });

  it("checkupScore is 100 with nothing to fix and never below 0", () => {
    expect(checkupScore({ problems: 0, canImprove: 0 })).toBe(100);
    expect(checkupScore({ problems: 1, canImprove: 1 })).toBe(67);
    expect(checkupScore({ problems: 9, canImprove: 9 })).toBe(0);
  });

  it("Fix all safe items takes only Safe + Documented repairs, once each, and never the refresh rate", () => {
    const r = mockCheckupReport(false, new Set());
    const fixes = safeFixes(r);
    const ids = fixes.map((f) => f.repair.id);
    expect(ids).not.toContain("refreshRate");
    expect(ids).not.toContain("platformclock"); // Moderate: asked for one by one
    expect(new Set(ids).size).toBe(ids.length);
    for (const f of fixes) {
      expect(f.repair.risk).toBe("safe");
      expect(f.repair.documented).toBe(true);
      expect(["problem", "canImprove"]).toContain(f.finding.status);
    }
    expect(ids).toEqual(expect.arrayContaining(["trim", "pagefile", "wuauserv", "tcpAutotuning", "powerSaver", "gameMode"]));
  });

  it("fixed items drop out of the safe list", () => {
    const all = safeFixes(mockCheckupReport(false, new Set())).map((f) => f.repair.id);
    const after = safeFixes(mockCheckupReport(false, new Set<RepairId>(all)));
    expect(after).toHaveLength(0);
  });

  it("repairOf finds the repair for a finding and null for guided fixes", () => {
    const r = mockCheckupReport(false, new Set());
    expect(repairOf(r.findings.find((f) => f.id === "storage.trim")!, r)?.id).toBe("trim");
    expect(repairOf(r.findings.find((f) => f.id === "memory.speed")!, r)).toBeNull();
  });

  it("sortFindings puts problems first", () => {
    const r = mockCheckupReport(false, new Set());
    const s = sortFindings(r.findings);
    expect(s[0]!.status).toBe("problem");
    expect(s.at(-1)!.status).toBe("ok");
  });

  it("the Health Score gains a checkup factor only after a checkup", () => {
    expect(computeHealth(base).factors.some((f) => f.id === "checkup")).toBe(false);
    const clean = computeHealth({ ...base, checkup: { problems: 0, canImprove: 0 } });
    const broken = computeHealth({ ...base, checkup: { problems: 3, canImprove: 2 } });
    expect(clean.factors.find((f) => f.id === "checkup")!.score).toBe(100);
    expect(broken.score).toBeLessThan(clean.score);
  });
});
