/** Profiles 2.0 (MASTER_PROMPT Step 10): templates, the strict policy, and JSON import/export
 *  checked against the profile schema and Part 3 (protected apps are never closed or calmed). */
import anticheat from "../../../../data/anticheat.json";
import type { Game, GameProfile } from "../backend/types";
import { DEFAULT_PROFILE } from "../store/profiles";
import { EXE_RE, type CloseRule } from "./background";

export type TemplateId = "competitive" | "story" | "battery";

export const TEMPLATES: Record<TemplateId, { label: string; hint: string; profile: Partial<GameProfile> }> = {
  competitive: {
    label: "Competitive (latency)",
    hint: "High priority, best-performance power, Focus mode, background apps calmed. For shooters and ranked games.",
    profile: { cpuPriority: "high", powerMode: "performance", focusTemplate: "focus", networkProfile: "esports", ramCleanWhen: "pressure", pauseServices: "default", recordSession: "on" },
  },
  story: {
    label: "Story (smooth)",
    hint: "Above-normal priority and memory kept healthy; nothing aggressive. For single-player games.",
    profile: { cpuPriority: "above", powerMode: "auto", focusTemplate: "none", networkProfile: "none", ramCleanWhen: "pressure", pauseServices: "default" },
  },
  battery: {
    label: "Laptop on battery (efficient)",
    hint: "Normal priority and the power mode left alone, so the battery lasts. Background apps are still calmed.",
    profile: { cpuPriority: "normal", powerMode: "leave", focusTemplate: "none", networkProfile: "none", ramCleanWhen: "pressure", pauseServices: "off", gpuPreference: "power-saving" },
  },
};

export function applyTemplate(p: GameProfile, t: TemplateId): GameProfile {
  return { ...p, ...TEMPLATES[t].profile };
}

const KERNEL = new Set(
  (anticheat as { products: { name: string; kernelLevel?: boolean }[] }).products.filter((x) => x.kernelLevel).map((x) => x.name.toLowerCase()),
);

/** The strict policy (MASTER_PROMPT Part 3, line "Strict policy"): on for games with a
 *  kernel-level anti-cheat unless the profile says otherwise, or always when chosen. */
export function isStrict(p: GameProfile, antiCheat: string | null): boolean {
  return p.boostPolicy === "strict" || (antiCheat !== null && KERNEL.has(antiCheat.toLowerCase()));
}

/** What actually applies: under the strict policy CPU core changes are off. The Mini HUD needs
 *  the user's own per-game choice, which the editor only allows after a notice. */
export function effectiveProfile(p: GameProfile, game: Pick<Game, "antiCheat">): GameProfile {
  return isStrict(p, game.antiCheat) ? { ...p, cpuSets: "off" } : p;
}

const FORMAT = "otx-gng.profile";

export function exportProfile(gameName: string, p: GameProfile): string {
  return JSON.stringify({ format: FORMAT, version: 1, game: gameName, profile: p }, null, 2);
}

type Check = { [K in keyof GameProfile]: (v: unknown) => boolean };
const oneOf =
  (...xs: string[]) =>
  (v: unknown) =>
    typeof v === "string" && xs.includes(v);
const bool = (v: unknown) => typeof v === "boolean";
const exeList = (v: unknown) => Array.isArray(v) && v.length <= 100 && v.every((x) => typeof x === "string" && EXE_RE.test(x));
const closeList = (v: unknown) =>
  Array.isArray(v) &&
  v.length <= 50 &&
  v.every((x) => x && typeof x === "object" && typeof x.exe === "string" && EXE_RE.test(x.exe) && bool(x.force) && bool(x.relaunch));

/** The profile schema: every field, its allowed values. Unknown fields are refused. */
const SCHEMA: Check = {
  tweakPreset: oneOf("default", "onlyWhatWorks", "high", "custom"),
  ramCleanOnLaunch: bool,
  ramCleanWhen: oneOf("pressure", "always"),
  // Realtime is not a value here: it never exists in OTX.GNG (Part 3).
  cpuPriority: oneOf("normal", "above", "high"),
  cpuSets: oneOf("auto", "performance-cores", "off"),
  ioPriority: oneOf("normal", "high"),
  gpuPreference: oneOf("default", "power-saving", "high-performance"),
  disableFullscreenOptimizations: bool,
  networkProfile: oneOf("none", "focus", "esports", "streaming"),
  backgroundApps: exeList,
  boostPolicy: oneOf("auto", "strict"),
  miniHud: bool,
  recordSession: oneOf("default", "on", "off"),
  closeApps: closeList,
  pauseServices: oneOf("default", "off"),
  focusTemplate: oneOf("none", "focus"),
  wifiGameMode: bool,
  powerMode: oneOf("auto", "performance", "leave"),
  notes: (v) => typeof v === "string" && v.length <= 2000,
};

export interface Imported {
  profile: GameProfile;
  /** What was dropped or changed, in plain words. */
  notes: string[];
}

/** Reads an exported profile. Throws with a plain message when the file isn't one. Apps that
 *  Part 3 protects are removed from the close and calm lists (`vet` asks the app, which knows the
 *  protected and anti-cheat lists). */
export async function importProfile(text: string, vet: (exes: string[]) => Promise<(string | null)[]>): Promise<Imported> {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new Error("This file isn't JSON.");
  }
  const o = raw as { format?: unknown; version?: unknown; profile?: unknown };
  if (!o || o.format !== FORMAT || o.version !== 1 || !o.profile || typeof o.profile !== "object") {
    throw new Error("This isn't an OTX.GNG game profile (version 1).");
  }
  const src = o.profile as Record<string, unknown>;
  const notes: string[] = [];
  const unknown = Object.keys(src).filter((k) => !(k in SCHEMA));
  if (unknown.length) notes.push(`Ignored unknown settings: ${unknown.join(", ")}.`);
  const out: Record<string, unknown> = { ...DEFAULT_PROFILE };
  for (const [k, check] of Object.entries(SCHEMA) as [keyof GameProfile, (v: unknown) => boolean][]) {
    if (!(k in src)) continue;
    if (check(src[k])) out[k] = src[k];
    else notes.push(`"${k}" had a value OTX.GNG doesn't allow, so the default is used.`);
  }
  const p = out as unknown as GameProfile;
  // The Mini HUD is the user's own per-game choice, made in the editor (with the anti-cheat notice
  // for strict games), so an imported file can't turn it on.
  if (p.miniHud) {
    p.miniHud = false;
    notes.push("The Mini HUD stays off after an import: allow it in the profile if you want it.");
  }
  const exes = [...p.closeApps.map((c) => c.exe), ...p.backgroundApps];
  const why = exes.length ? await vet(exes) : [];
  const refused = new Map(exes.map((e, i) => [e.toLowerCase(), why[i] ?? null] as const).filter(([, w]) => w));
  if (refused.size) {
    for (const [e, w] of refused) notes.push(`Removed ${e}: ${w}.`);
    p.closeApps = p.closeApps.filter((c: CloseRule) => !refused.has(c.exe.toLowerCase()));
    p.backgroundApps = p.backgroundApps.filter((e) => !refused.has(e.toLowerCase()));
  }
  return { profile: p, notes };
}
