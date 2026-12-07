/** PC Boost → Background (MASTER_PROMPT 8.5): what Game Mode does to each app during play.
 *  Pure helpers; the Core enforces the protected list and the keep-untouched list itself. */
import { tr } from "../i18n";
import "../i18n/ui/lib_background";
import type { BoostStep } from "../backend/types";

export interface CloseRule {
  exe: string;
  /** End it if it doesn't close within 10 s (through the Core, never for protected apps). */
  force: boolean;
  /** Start it again when the session ends. */
  relaunch: boolean;
}

/** What the user chose for one app. "protected" is never a choice: OTX decides that. */
export type Treatment = "protected" | "keep" | "close" | "calm" | "leave";

export const TREATMENT_VIEW: Record<Treatment, { label: string; hint: string }> = {
  protected: { label: tr("ui.lib_background.protected"), hint: tr("ui.lib_background.neverTouchedWindowsSecurityAnti") },
  keep: { label: tr("ui.lib_background.keepUntouched"), hint: tr("ui.lib_background.neverCalmedTrimmedClosedOr") },
  close: { label: tr("ui.lib_background.closeDuringPlay"), hint: tr("ui.lib_background.askedToCloseWhenGame") },
  calm: { label: tr("ui.lib_background.calm"), hint: tr("ui.lib_background.belowNormalPriorityAndEfficiency") },
  leave: { label: tr("ui.lib_background.leaveRunning"), hint: tr("ui.lib_background.runsAsUsual") },
};

/** Categories from data/processes.json that are on the never-touch list (3.3). */
export const PROTECTED_CATEGORIES = new Set(["system", "security", "anticheat", "voice", "streaming", "peripheral", "audio", "accessibility", "game", "launcher"]);

export const EXE_RE = /^[\w .()+-]+\.exe$/i;

const has = (list: string[], exe: string) => list.some((x) => x.toLowerCase() === exe.toLowerCase());

export function treatmentOf(exe: string, o: { protected: boolean; keep: string[]; close: CloseRule[]; calm: string[] }): Treatment {
  if (o.protected) return "protected";
  if (has(o.keep, exe)) return "keep";
  if (o.close.some((c) => c.exe.toLowerCase() === exe.toLowerCase())) return "close";
  if (has(o.calm, exe)) return "calm";
  return "leave";
}

/** The three lists after choosing `t` for `exe` (each app is in at most one list). */
export function choose(exe: string, t: Exclude<Treatment, "protected">, o: { keep: string[]; close: CloseRule[]; calm: string[] }) {
  const not = (x: string) => x.toLowerCase() !== exe.toLowerCase();
  const prevClose = o.close.find((c) => !not(c.exe));
  return {
    keep: [...o.keep.filter(not), ...(t === "keep" ? [exe] : [])],
    close: [...o.close.filter((c) => not(c.exe)), ...(t === "close" ? [prevClose ?? { exe, force: false, relaunch: false }] : [])],
    calm: [...o.calm.filter(not), ...(t === "calm" ? [exe] : [])],
  };
}

export interface Closed {
  exe: string;
  closed: boolean;
  forced: boolean;
  note: string;
}

/** The Game Mode step for "Close during play". */
export function closeStep(r: Closed[], dry: boolean): BoostStep {
  const label = tr("ui.lib_background.closeAppsDuringPlay");
  const closed = r.filter((x) => x.closed);
  const left = r.filter((x) => !x.closed && x.note !== "Not running");
  const parts: string[] = [];
  if (closed.length) {
    const apps = closed.map((x) => (x.forced ? tr("ui.lib_background.appEnded", { exe: x.exe }) : x.exe)).join(", ");
    parts.push(dry ? tr("ui.lib_background.wouldClose", { apps }) : tr("ui.lib_background.closed", { apps }));
  }
  if (left.length) parts.push(left.map((x) => `${x.exe}: ${x.note}`).join("; "));
  if (!parts.length) parts.push(tr("ui.lib_background.noneOfThemIsRunning"));
  return { id: "close", label, status: closed.length ? "done" : left.length ? "failed" : "skipped", detail: parts.join("; ") };
}
