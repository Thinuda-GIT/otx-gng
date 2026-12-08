import { describe, expect, it } from "vitest";
import { RELAY_CAVEATS, relayEstimate } from "./relayEstimate";

describe("relay estimate", () => {
  it("needs both measurements", () => {
    expect(relayEstimate(null, 20, null).verdict).toBe("unknown");
    expect(relayEstimate(80, null, null).verdict).toBe("unknown");
    expect(relayEstimate(Number.NaN, 20, 10).verdict).toBe("unknown");
  });

  it("says no when the relay alone is as slow as the direct path", () => {
    const e = relayEstimate(40, 38, null);
    expect(e.verdict).toBe("no");
    expect(e.text).toContain("38 ms");
  });

  it("gives the budget when the relay's own leg is unknown", () => {
    const e = relayEstimate(90, 20, null);
    expect(e.verdict).toBe("unknown");
    expect(e.text).toContain("under 67 ms");
  });

  it("estimates when both legs are known", () => {
    expect(relayEstimate(90, 20, 30)).toMatchObject({
      verdict: "likely",
      viaMs: 53,
      savingMs: 37,
    });
    expect(relayEstimate(60, 20, 30)).toMatchObject({
      verdict: "small",
      viaMs: 53,
      savingMs: 7,
    });
    expect(relayEstimate(55, 20, 30).verdict).toBe("no");
  });

  it("never promises and says routing isn't available", () => {
    expect(RELAY_CAVEATS).toMatch(/not a promise/);
    expect(RELAY_CAVEATS).toMatch(/Not available/);
    expect(relayEstimate(200, 10, 10).text).not.toMatch(
      /guarantee|will (fix|lower)/i,
    );
  });
});

describe("relay probe and client IDs (Step 15)", () => {
  it("explains every probe outcome that leaves the estimate unavailable", async () => {
    const { probeText } = await import("../pages/Connections");
    expect(probeText("ok", 12)).toBeNull();
    expect(probeText("ok", null)).toMatch(/doesn't answer the relay's ICMP/);
    expect(probeText("refused", null)).toMatch(/private or reserved/);
    expect(probeText("rateLimited", null)).toMatch(/one probe a second/);
    expect(probeText("noReply", null)).toMatch(/client ID and token/);
    expect(probeText("noReply", null)).toMatch(/clock/);
    // The relay can't ping where it runs: never blamed on the game server.
    expect(probeText("unavailable", null)).toMatch(/says nothing about the game server/);
    expect(probeText("badRequest", null)).toMatch(/rejected/);
  });
  it("accepts only hex client IDs", async () => {
    const { isValidClientId } = await import("../pages/CommunityServers");
    expect(isValidClientId("1a2B3c")).toBe(true);
    expect(isValidClientId("0123456789abcdef")).toBe(true);
    expect(isValidClientId("0123456789abcdef0")).toBe(false);
    expect(isValidClientId("xyz")).toBe(false);
    expect(isValidClientId("")).toBe(false);
  });
});
