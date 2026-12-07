/** RAM Cleaner rules (MASTER_PROMPT 8.2). Mirrors `Memory::level` and `Memory::smart_methods` in
 *  crates/otx-core/src/pipeline.rs — keep both in step. */
import { tr } from "../i18n";
import "../i18n/ui/lib_ramPolicy";
import type { RamMethod, RamStatus } from "../backend/types";

export type RamLevel = "healthy" | "pressure" | "critical";

/** Checked in this order: Critical, then Under pressure, else Healthy. */
export function ramLevel(availablePct: number, commitPct: number): RamLevel {
  if (availablePct < 5 || commitPct >= 95) return "critical";
  if (availablePct < 10 || commitPct >= 90) return "pressure";
  return "healthy";
}

export const LEVEL_VIEW: Record<RamLevel, { label: string; tone: "ok" | "warn" | "danger" }> = {
  healthy: { label: tr("ui.lib_ramPolicy.healthy"), tone: "ok" },
  pressure: { label: tr("ui.lib_ramPolicy.underPressure"), tone: "warn" },
  critical: { label: tr("ui.lib_ramPolicy.critical"), tone: "danger" },
};

const GENTLE: RamMethod[] = ["memoryPriority", "trimWorkingSets", "flushModified"];

/** Smart mode (automatic): nothing on healthy memory; the standby list only when Critical,
 *  low-priority pages first (the Core purges the full list only if memory is still Critical). */
export function smartMethods(level: RamLevel): RamMethod[] {
  if (level === "healthy") return [];
  if (level === "pressure") return [...GENTLE];
  return [...GENTLE, "purgeLowPriorityStandby", "purgeStandby"];
}

/** A manual Clean in Smart mode always does something: the gentle methods, plus the standby
 *  steps when Critical. */
export function manualSmartMethods(level: RamLevel): RamMethod[] {
  return level === "critical" ? smartMethods(level) : [...GENTLE];
}

export function levelReason(level: RamLevel, availablePct: number, commitPct: number): string {
  const a = `${availablePct.toFixed(0)}% available`;
  const c = `commit ${commitPct.toFixed(0)}% of the limit`;
  if (level === "healthy") return tr("ui.lib_ramPolicy.windowsCacheIsHelpingYou", { a: a, c: c });
  if (level === "critical") return tr("ui.lib_ramPolicy.programsMaySlowDownOr", { a: a, c: c });
  return tr("ui.lib_ramPolicy.windowsIsStartingToPage", { a: a, c: c });
}

/** The RAM status (MASTER_PROMPT 8.2), shared with the mock: the rules above. */
export function ramStatusFrom(totalMB: number, availableMB: number, commitMB: number, commitLimitMB: number, standbyMB: number, hardFaultsPerSec: number | null = null): RamStatus {
  const availPct = (availableMB / totalMB) * 100;
  const commitPct = (commitMB / commitLimitMB) * 100;
  const status = ramLevel(availPct, commitPct);
  return { totalMB, usedMB: totalMB - availableMB, availableMB, standbyMB, modifiedMB: 0, commitPct, status, reason: levelReason(status, availPct, commitPct), hardFaultsPerSec };
}
