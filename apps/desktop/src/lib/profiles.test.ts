import { describe, expect, it } from "vitest";
import { DEFAULT_PROFILE } from "../store/profiles";
import { applyTemplate, effectiveProfile, exportProfile, importProfile, isStrict, TEMPLATES } from "./profiles";
import { closeListFor, sessionProfileFrom } from "../backend/gameMode";
import { useSettings } from "../store/settings";

const vetNone = async (exes: string[]) => exes.map(() => null);

describe("Profiles 2.0", () => {
  it("round-trips through export and import", async () => {
    const p = { ...DEFAULT_PROFILE, cpuPriority: "above" as const, notes: "crosshair 0;P;c;5", closeApps: [{ exe: "Spotify.exe", force: false, relaunch: true }] };
    const r = await importProfile(exportProfile("Example", p), vetNone);
    expect(r.profile).toEqual(p);
    expect(r.notes).toEqual([]);
  });

  it("an import never turns the Mini HUD on (the editor's anti-cheat notice can't be skipped)", async () => {
    const r = await importProfile(exportProfile("Valorant", { ...DEFAULT_PROFILE, miniHud: true }), vetNone);
    expect(r.profile.miniHud).toBe(false);
    expect(r.notes.join(" ")).toMatch(/Mini HUD stays off/);
  });

  it("refuses files that aren't profiles", async () => {
    await expect(importProfile("{nope", vetNone)).rejects.toThrow("isn't JSON");
    await expect(importProfile(JSON.stringify({ profile: {} }), vetNone)).rejects.toThrow("isn't an OTX.GNG game profile");
  });

  it("drops values the schema doesn't allow (Realtime never exists) and unknown fields", async () => {
    const text = JSON.stringify({
      format: "otx-gng.profile",
      version: 1,
      profile: { cpuPriority: "realtime", closeApps: [{ exe: "C:/x/evil.exe", force: true, relaunch: false }], ramCleanWhen: "always", hack: 1 },
    });
    const r = await importProfile(text, vetNone);
    expect(r.profile.cpuPriority).toBe(DEFAULT_PROFILE.cpuPriority);
    expect(r.profile.closeApps).toEqual([]);
    expect(r.profile.ramCleanWhen).toBe("always");
    expect(r.notes.join(" ")).toMatch(/hack/);
    expect(r.notes.join(" ")).toMatch(/cpuPriority/);
  });

  it("re-checks apps against Part 3 on import", async () => {
    const p = { ...DEFAULT_PROFILE, backgroundApps: ["vgc.exe", "OneDrive.exe"], closeApps: [{ exe: "MsMpEng.exe", force: true, relaunch: false }] };
    const vet = async (exes: string[]) => exes.map((e) => (/vgc|msmpeng/i.test(e) ? "protected" : null));
    const r = await importProfile(exportProfile("x", p), vet);
    expect(r.profile.backgroundApps).toEqual(["OneDrive.exe"]);
    expect(r.profile.closeApps).toEqual([]);
    expect(r.notes.filter((n) => n.startsWith("Removed"))).toHaveLength(2);
  });

  it("templates set their fields and keep the rest", () => {
    const p = applyTemplate({ ...DEFAULT_PROFILE, notes: "keep me" }, "battery");
    expect(p.powerMode).toBe("leave");
    expect(p.cpuPriority).toBe("normal");
    expect(p.notes).toBe("keep me");
    expect(Object.keys(TEMPLATES)).toEqual(["competitive", "story", "battery"]);
  });

  it("is strict for kernel-level anti-cheat by default, and then makes no CPU core changes", () => {
    expect(isStrict(DEFAULT_PROFILE, "Riot Vanguard")).toBe(true);
    expect(isStrict(DEFAULT_PROFILE, "Valve Anti-Cheat")).toBe(false);
    expect(isStrict(DEFAULT_PROFILE, null)).toBe(false);
    expect(isStrict({ ...DEFAULT_PROFILE, boostPolicy: "strict" }, null)).toBe(true);
    expect(effectiveProfile({ ...DEFAULT_PROFILE, cpuSets: "performance-cores" }, { antiCheat: "BattlEye" }).cpuSets).toBe("off");
  });

  it("maps to what the Core applies", () => {
    useSettings.setState({ pauseServices: ["WSearch"], keepUntouched: ["Discord.exe"], closeDuringPlay: [{ exe: "OneDrive.exe", force: false, relaunch: false }] });
    const always = sessionProfileFrom({ ...DEFAULT_PROFILE, ramCleanWhen: "always" });
    expect(always.cleanMemoryAlways).toBe(true);
    expect(sessionProfileFrom({ ...DEFAULT_PROFILE, ramCleanOnLaunch: false, ramCleanWhen: "always" }).cleanMemoryAlways).toBe(false);
    expect(always.pauseServices).toEqual(["WSearch"]);
    expect(sessionProfileFrom({ ...DEFAULT_PROFILE, pauseServices: "off" }).pauseServices).toEqual([]);
    expect(sessionProfileFrom({ ...DEFAULT_PROFILE, powerMode: "leave" }).highPerformancePower).toBe(false);
    expect(sessionProfileFrom({ ...DEFAULT_PROFILE, tweakPreset: "default", powerMode: "performance" }).highPerformancePower).toBe(true);
    const close = closeListFor({ ...DEFAULT_PROFILE, closeApps: [{ exe: "Spotify.exe", force: true, relaunch: false }, { exe: "discord.exe", force: false, relaunch: false }] });
    expect(close.map((c) => c.exe)).toEqual(["Spotify.exe", "OneDrive.exe"]);
  });
});
