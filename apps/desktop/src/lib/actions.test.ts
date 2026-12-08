import { afterEach, describe, expect, it } from "vitest";
import { autoRamMethods } from "./actions";
import { useSettings } from "../store/settings";

describe("automatic RAM cleanups (8.2; Step 8 review S3)", () => {
  afterEach(() => useSettings.getState().set("ramSmartMode", true));

  it("never act on healthy memory, and purge the standby list only when critical", () => {
    for (const smart of [true, false]) {
      useSettings.getState().set("ramSmartMode", smart);
      expect(autoRamMethods("healthy")).toEqual([]);
      expect(autoRamMethods("pressure")).not.toContain("purgeStandby");
      expect(autoRamMethods("critical").length).toBeGreaterThan(0);
    }
    useSettings.getState().set("ramSmartMode", false);
    expect(autoRamMethods("critical")).toContain("purgeStandby");
  });
});
