/** Home Boost hero (Step 4): Ready → Boosting (live steps) → Active (timer, changes, mini stats)
 *  → Reverting → Ready. Dry run ends in "dry" (nothing changed). Pure so every path is tested. */
import { tr } from "../i18n";
import "../i18n/ui/lib_boostFlow";
import type { BoostStep } from "../backend/types";
import type { StepState } from "../design-system";
import type { HealthResult } from "./healthScore";
import type { PageId } from "../store/ui";

export type BoostPhase = "ready" | "boosting" | "active" | "reverting" | "dry";
export type BoostEvent = "start" | "applied" | "appliedDry" | "failed" | "end" | "reverted" | "gameClosed" | "revertedAll";

export function nextPhase(phase: BoostPhase, ev: BoostEvent): BoostPhase {
  switch (ev) {
    case "start":
      return phase === "ready" || phase === "dry" ? "boosting" : phase;
    case "applied":
      return phase === "boosting" ? "active" : phase;
    case "appliedDry":
      return phase === "boosting" ? "dry" : phase;
    case "failed":
      return phase === "boosting" ? "ready" : phase;
    case "end":
      return phase === "active" ? "reverting" : phase === "dry" ? "ready" : phase;
    case "reverted":
      return phase === "reverting" ? "ready" : phase;
    // The Core's watchdog reverts on its own when the game closes; Revert everything does too.
    case "gameClosed":
    case "revertedAll":
      return phase === "active" || phase === "reverting" ? "ready" : phase;
  }
}

/** Boost step status → Stepper state. */
export function stepState(s: BoostStep["status"]): StepState {
  return ({ pending: "todo", running: "active", done: "done", skipped: "skipped", failed: "failed" } as const)[s];
}

export interface Finding {
  id: string;
  label: string;
  value: string;
  score: number;
  /** Where the user can fix or learn more. */
  go: { page: PageId; tab?: string; text: string };
}

const FIX: Record<string, Finding["go"]> = {
  memory: { page: "boost", tab: "ram", text: tr("ui.lib_boostFlow.openRamCleaner") },
  bgcpu: { page: "usage", text: tr("ui.lib_boostFlow.seeWhatUsesTheCpu") },
  bggpu: { page: "usage", text: tr("ui.lib_boostFlow.seeWhatUsesTheGpu") },
  disk: { page: "usage", text: tr("ui.lib_boostFlow.seeDiskActivity") },
  network: { page: "network", text: tr("ui.lib_boostFlow.checkTheConnection") },
  power: { page: "boost", text: tr("ui.lib_boostFlow.howToChangeThePower") },
  startup: { page: "usage", text: tr("ui.lib_boostFlow.howToTrimStartupApps") },
};

/** The three weakest health factors below 75, weakest first (until PC Checkup arrives in Step 7). */
export function topFindings(h: HealthResult | null, n = 3): Finding[] {
  if (!h) return [];
  return h.factors
    .filter((f) => f.score < 75)
    .sort((a, b) => a.score - b.score)
    .slice(0, n)
    .map((f) => ({ id: f.id, label: f.label, value: f.value, score: f.score, go: FIX[f.id] ?? { page: "usage", text: tr("ui.lib_boostFlow.details") } }));
}
