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

describe("restore checks (Step 16 review)", () => {
  it("settings: limits, fixed words, game marks and no prototype tricks", async () => {
    const { sanitizeImport } = await import("../store/settings");
    const out = sanitizeImport(JSON.parse('{"uiScale":0,"sessionsMax":50,"accent":"pink","windowSize":"1600x900","userMarks":{"game.exe":true,"../x":true,"a.exe":"yes"},"__proto__":{"dryRun":false},"closeDuringPlay":[{"exe":"discord.exe","force":true,"relaunch":false,"x":1},{"exe":1}]}'));
    expect(out.uiScale).toBeUndefined();
    expect(out.sessionsMax).toBe(50);
    expect(out.accent).toBeUndefined();
    expect(out.windowSize).toBe("1600x900");
    expect(out.userMarks).toEqual({ "game.exe": true });
    expect(out.closeDuringPlay).toEqual([{ exe: "discord.exe", force: true, relaunch: false }]);
    expect(Object.getPrototypeOf(out)).toBe(Object.prototype);
    expect((out as Record<string, unknown>).dryRun).toBeUndefined();
  });

  it("backups: names relays that can't come back and privacy switches they turn on", async () => {
    const b = makeBackup({ relays: [{ id: "r", address: "relay.example.org:51888", token: "t" }], idlePing: true }, {}, {});
    const r = await readBackup(JSON.stringify(b), allowAll);
    expect(r.notes.some((n) => /relay/i.test(n))).toBe(true);
    expect(r.notes.some((n) => n.includes("Live ping when no game runs"))).toBe(true);
    const evil = JSON.stringify(b).replace('"evidence":{}', '"evidence":{"__proto__":' + JSON.stringify({ ...result, cardId: "__proto__" }) + "}");
    const r2 = await readBackup(evil, allowAll);
    expect(Object.keys(r2.evidence)).toEqual([]);
  });
});
