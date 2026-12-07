/** Backups (Step 16): settings, game profiles and Benchmark Lab evidence in one file. Every part
 *  is checked on the way in, the same way as a single profile or settings import; relay tokens are
 *  never written to a backup. */
import { NETWORK_REQUESTS } from "./privacy";
import "../i18n/ui/pages_settings_privacyPanel";
import { tr } from "../i18n";
import "../i18n/ui/lib_backup";
import type { GameProfile } from "../backend/types";
import type { CardResult } from "./benchProtocol";
import { exportProfile, importProfile } from "./profiles";

export const BACKUP_FORMAT = "otx-gng-backup";

export interface Backup {
  format: typeof BACKUP_FORMAT;
  version: 1;
  createdAt: string;
  settings: Record<string, unknown>;
  profiles: Record<string, GameProfile>;
  evidence: Record<string, CardResult>;
}

export function makeBackup(settings: Record<string, unknown>, profiles: Record<string, GameProfile>, evidence: Record<string, CardResult>, now = new Date()): Backup {
  const { relays, ...rest } = settings;
  // Relays without their tokens: the token is a secret between the player and the relay host.
  const safeRelays = Array.isArray(relays) ? relays.map((r) => ({ ...(r as Record<string, unknown>), token: "" })) : [];
  return { format: BACKUP_FORMAT, version: 1, createdAt: now.toISOString(), settings: { ...rest, relays: safeRelays }, profiles, evidence };
}

const VERDICTS = ["better", "worse", "noDifference", "notEnoughRuns"];

/** A Benchmark Lab result as saved on a Tweak Card, or null if anything is off. */
export function checkEvidence(v: unknown): CardResult | null {
  if (!v || typeof v !== "object") return null;
  const r = v as Record<string, unknown>;
  const ok =
    typeof r.cardId === "string" &&
    /^[a-z0-9._-]{1,64}$/i.test(r.cardId) &&
    typeof r.verdict === "string" &&
    VERDICTS.includes(r.verdict) &&
    typeof r.headline === "string" &&
    r.headline.length <= 300 &&
    typeof r.at === "number" &&
    Number.isFinite(r.at) &&
    (r.windowsBuild === null || typeof r.windowsBuild === "number") &&
    Array.isArray(r.gpuDrivers) &&
    r.gpuDrivers.length <= 8 &&
    r.gpuDrivers.every((d) => typeof d === "string" && d.length <= 64) &&
    typeof r.reverted === "boolean" &&
    (r.previewData === undefined || typeof r.previewData === "boolean");
  if (!ok) return null;
  const known = ["cardId", "verdict", "headline", "at", "windowsBuild", "gpuDrivers", "reverted", "previewData"];
  return Object.fromEntries(Object.entries(r).filter(([k]) => known.includes(k))) as unknown as CardResult;
}

export interface RestoredBackup {
  settings: Record<string, unknown>;
  profiles: Record<string, GameProfile>;
  evidence: Record<string, CardResult>;
  notes: string[];
}

const UNSAFE_KEYS = new Set(["__proto__", "constructor", "prototype"]);

/** Reads a backup file. Throws with a plain message when it isn't one. */
export async function readBackup(text: string, vet: (exes: string[]) => Promise<(string | null)[]>): Promise<RestoredBackup> {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new Error(tr("ui.lib_backup.thisFileIsnTJson"));
  }
  const b = raw as Partial<Backup> | null;
  if (!b || b.format !== BACKUP_FORMAT || b.version !== 1) throw new Error(tr("ui.lib_backup.thisIsnTAnOtx"));
  const notes: string[] = [];
  // Maps without a prototype, and the names that could reach one are refused outright.
  const profiles = Object.create(null) as Record<string, GameProfile>;
  for (const [id, p] of Object.entries(b.profiles ?? {})) {
    if (!/^[a-z0-9._:-]{1,80}$/i.test(id) || UNSAFE_KEYS.has(id)) {
      notes.push(tr("ui.lib_backup.skippedAProfileWithAn"));
      continue;
    }
    try {
      const r = await importProfile(exportProfile(id, p as GameProfile), vet);
      profiles[id] = r.profile;
      notes.push(...r.notes.map((n) => `${id}: ${n}`));
    } catch (e) {
      notes.push(`${id}: ${String((e as Error).message ?? e)}`);
    }
  }
  const evidence = Object.create(null) as Record<string, CardResult>;
  let dropped = 0;
  for (const v of Object.values(b.evidence ?? {})) {
    const r = checkEvidence(v);
    if (r && !UNSAFE_KEYS.has(r.cardId)) evidence[r.cardId] = r;
    else dropped++;
  }
  if (dropped) notes.push(tr("ui.lib_backup.testResultSWereNot", { dropped: dropped }));
  const settings = b.settings && typeof b.settings === "object" && !Array.isArray(b.settings) ? (b.settings as Record<string, unknown>) : {};
  // Relays travel without their tokens, so they can't be restored; say so instead of dropping them quietly.
  if (Array.isArray(settings.relays) && settings.relays.length > 0) notes.push(tr("ui.lib_backup.relaysNotRestored", { count: settings.relays.length }));
  // Optional network requests the backup would turn on are named, never switched on silently.
  for (const r of NETWORK_REQUESTS) if (r.setting && settings[r.setting] === true) notes.push(tr("ui.lib_backup.turnsOn", { name: tr(`ui.pages_settings_privacyPanel.${r.id}`) }));
  return { settings, profiles: { ...profiles }, evidence: { ...evidence }, notes };
}
