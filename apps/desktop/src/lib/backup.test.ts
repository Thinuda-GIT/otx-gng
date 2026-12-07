import { describe, expect, it } from "vitest";
import { DEFAULT_PROFILE } from "../store/profiles";
import { checkEvidence, makeBackup, readBackup } from "./backup";
import type { CardResult } from "./benchProtocol";

const result: CardResult = { cardId: "nagle", verdict: "noDifference", headline: "Ping +0.2% (5 vs 5 runs, p = 0.6)", at: 1, windowsBuild: 26100, gpuDrivers: ["32.0.15.6094"], reverted: false };
const allowAll = async (exes: string[]) => exes.map(() => null);

describe("backups (Step 16)", () => {
  it("never writes relay tokens", () => {
    const b = makeBackup({ relays: [{ id: "r", address: "relay.example.org:51888", token: "secret-token-123456" }], uiScale: 1 }, {}, {});
    expect(JSON.stringify(b)).not.toContain("secret-token-123456");
    expect((b.settings.relays as { address: string }[])[0]!.address).toBe("relay.example.org:51888");
  });

  it("round-trips settings, profiles and evidence", async () => {
    const b = makeBackup({ uiScale: 1.2 }, { valorant: { ...DEFAULT_PROFILE, cpuPriority: "above" } }, { nagle: result });
    const r = await readBackup(JSON.stringify(b), allowAll);
    expect(r.settings.uiScale).toBe(1.2);
    expect(r.profiles.valorant!.cpuPriority).toBe("above");
    expect(r.evidence.nagle).toEqual(result);
  });

  it("checks every part on the way in", async () => {
    const b = makeBackup({}, { "bad id/..": DEFAULT_PROFILE, cs2: { ...DEFAULT_PROFILE, cpuPriority: "realtime" as never, miniHud: true } }, { x: { ...result, verdict: "amazing" } as never });
    const r = await readBackup(JSON.stringify(b), async (exes) => exes.map(() => "protected"));
    expect(Object.keys(r.profiles)).toEqual(["cs2"]);
    expect(r.profiles.cs2!.cpuPriority).toBe(DEFAULT_PROFILE.cpuPriority); // Realtime never exists
    expect(r.profiles.cs2!.miniHud).toBe(false); // the HUD is the user's own choice
    expect(r.evidence).toEqual({});
    expect(r.notes.length).toBeGreaterThanOrEqual(3);
    await expect(readBackup("{}", allowAll)).rejects.toThrow(/backup/);
    await expect(readBackup("not json", allowAll)).rejects.toThrow(/JSON/);
  });

  it("keeps only the known fields of a result", () => {
    expect(checkEvidence({ ...result, extra: "<script>" })).toEqual(result);
    expect(checkEvidence({ ...result, headline: "x".repeat(301) })).toBeNull();
  });
});
