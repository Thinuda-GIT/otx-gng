import { describe, expect, it } from "vitest";
import { isSwitchable, TWEAK_CARDS, tweaksFromCards } from "./cards";

describe("Tweak Cards in the UI", () => {
  it("has one card per tweak with the honesty labels filled in", () => {
    const ids = TWEAK_CARDS.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const c of TWEAK_CARDS) {
      expect(c.mechanism.docsUrl.startsWith("https://")).toBe(true);
      expect(c.successMetric.testPlan.length).toBeGreaterThan(0);
      if (!isSwitchable(c)) expect(c.statusReason).toBeTruthy();
    }
  });

  it("greys out held-back and profile-only tweaks with their reason", () => {
    const t = tweaksFromCards();
    const ue = t.find((x) => x.id === "ue-config")!;
    expect(ue.supported).toBe(false);
    expect(ue.unsupportedReason).toMatch(/never modifies game files/);
    expect(t.find((x) => x.id === "gpu-pref")!.supported).toBe(false);
    expect(t.find((x) => x.id === "hags")!.supported).toBe(true);
    expect(t.find((x) => x.id === "nic-power")!.requiresReboot).toBe(true);
  });
});
