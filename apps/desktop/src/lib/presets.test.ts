import { describe, expect, it } from "vitest";
import type { Tweak } from "../backend/types";
import { presetPlan, presetTargets, qualifiesOnlyWhatWorks } from "./presets";

const t = (id: string, over: Partial<Tweak> = {}): Tweak => ({
  id,
  group: "system",
  title: id,
  description: "",
  icon: "Cpu",
  risk: "safe",
  evidence: "documented",
  beta: false,
  requiresReboot: false,
  appliesTo: ["win10", "win11"],
  inHighPerformance: false,
  enabled: false,
  supported: true,
  notRecommendedIf: [],
  ...over,
});

describe("tweak presets (5.4)", () => {
  const list = [
    t("safe-doc"),
    t("safe-community", { evidence: "community", inHighPerformance: true }),
    t("moderate-doc", { risk: "moderate", inHighPerformance: true }),
    t("safe-doc-laptop", { notRecommendedIf: [{ label: "Laptop on battery", matches: true }] }),
    t("held-back", { supported: false, inHighPerformance: true }),
    t("on-already", { enabled: true }),
  ];

  it("Only what works = Safe + Documented + fits this PC, or proven here", () => {
    expect([...presetTargets("onlyWhatWorks", list)].sort()).toEqual(["on-already", "safe-doc"]);
    expect(qualifiesOnlyWhatWorks(list[1]!, new Set(["safe-community"]))).toBe(true);
    expect(qualifiesOnlyWhatWorks(list[4]!, new Set(["held-back"]))).toBe(false);
  });

  it("presets only add; Default undoes what is on", () => {
    expect(presetPlan("onlyWhatWorks", list)).toEqual([{ id: "safe-doc", on: true }]);
    expect(presetPlan("high", list).map((p) => p.id).sort()).toEqual(["moderate-doc", "safe-community"]);
    expect(presetPlan("default", list)).toEqual([{ id: "on-already", on: false }]);
  });
});
