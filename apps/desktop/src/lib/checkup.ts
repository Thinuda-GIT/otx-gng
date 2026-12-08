/** PC Checkup helpers (Step 7): summaries, the "Fix all safe items" list and the Health Score link. */
import { tr } from "../i18n";
import "../i18n/ui/lib_checkup";
import type { CheckCategory } from "../backend/generated/CheckCategory";
import type { CheckStatus } from "../backend/generated/CheckStatus";
import type { CheckupReport } from "../backend/generated/CheckupReport";
import type { Finding } from "../backend/generated/Finding";
import type { Repair } from "../backend/generated/Repair";
import type { BadgeTone } from "../design-system";

export const CATEGORIES: { id: CheckCategory; letter: string; label: string }[] = [
  { id: "power", letter: "A", label: tr("ui.lib_checkup.powerAndPerformance") },
  { id: "display", letter: "B", label: tr("ui.lib_checkup.display") },
  { id: "memory", letter: "C", label: tr("ui.lib_checkup.memory") },
  { id: "storage", letter: "D", label: tr("ui.lib_checkup.storage") },
  { id: "drivers", letter: "E", label: tr("ui.lib_checkup.driversAndSoftware") },
  { id: "leftovers", letter: "F", label: tr("ui.lib_checkup.leftoversFromOtherFpsPacks") },
  { id: "security", letter: "G", label: tr("ui.lib_checkup.securityAndAntiCheatReadiness") },
  { id: "network", letter: "H", label: tr("ui.lib_checkup.networkQuickChecks") },
  { id: "latency", letter: "I", label: tr("ui.lib_checkup.driverLatencyDeepCheck") },
];

export const STATUS_VIEW: Record<CheckStatus, { tone: BadgeTone; label: string; rank: number }> = {
  problem: { tone: "danger", label: tr("ui.lib_checkup.problem"), rank: 0 },
  canImprove: { tone: "warn", label: tr("ui.lib_checkup.canImprove"), rank: 1 },
  unknown: { tone: "neutral", label: tr("ui.lib_checkup.unknown"), rank: 2 },
  info: { tone: "info", label: tr("ui.lib_checkup.info"), rank: 3 },
  ok: { tone: "ok", label: "OK", rank: 4 },
};

/** Findings the Health Score already measures with its own factors (power plan, startup load). */
export const COUNTED_ELSEWHERE = new Set(["power.plan", "power.mode", "drivers.startup"]);

export interface CheckupSummary {
  problems: number;
  canImprove: number;
  ok: number;
  unknown: number;
}

export function summarize(findings: Finding[], excludeCountedElsewhere = false): CheckupSummary {
  const s: CheckupSummary = { problems: 0, canImprove: 0, ok: 0, unknown: 0 };
  for (const f of findings) {
    if (excludeCountedElsewhere && COUNTED_ELSEWHERE.has(f.id)) continue;
    if (f.status === "problem") s.problems++;
    else if (f.status === "canImprove") s.canImprove++;
    else if (f.status === "unknown") s.unknown++;
    else s.ok++;
  }
  return s;
}

/** Health Score factor value for the last checkup: 100 with nothing to fix. */
export function checkupScore(s: Pick<CheckupSummary, "problems" | "canImprove">): number {
  return Math.max(0, 100 - 25 * s.problems - 8 * s.canImprove);
}

export function repairOf(f: Finding, report: Pick<CheckupReport, "repairs">): Repair | null {
  if (f.fix?.kind !== "repair") return null;
  const id = f.fix.id;
  return report.repairs.find((r) => r.id === id) ?? null;
}

/** "Fix all safe items": repairs that are Safe + Documented, for findings that need fixing.
 *  The refresh rate is left out: it needs the user to confirm the picture within 15 seconds. */
export function safeFixes(report: Pick<CheckupReport, "findings" | "repairs">): { finding: Finding; repair: Repair }[] {
  const out: { finding: Finding; repair: Repair }[] = [];
  for (const f of report.findings) {
    if (f.status !== "problem" && f.status !== "canImprove") continue;
    const r = repairOf(f, report);
    if (!r || r.risk !== "safe" || !r.documented || r.id === "refreshRate") continue;
    if (out.some((o) => o.repair.id === r.id)) continue;
    out.push({ finding: f, repair: r });
  }
  return out;
}

export function sortFindings(list: Finding[]): Finding[] {
  return [...list].sort((a, b) => STATUS_VIEW[a.status].rank - STATUS_VIEW[b.status].rank);
}
