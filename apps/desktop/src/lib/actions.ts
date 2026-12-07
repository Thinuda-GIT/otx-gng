/** App-wide actions shared by the tray (later), the command palette, hotkeys and pages. */
import { tr } from "../i18n";
import "../i18n/ui/lib_actions";
import { backend } from "../backend";
import type { RamMethod } from "../backend/types";
import { smartMethods, type RamLevel } from "./ramPolicy";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const ui = () => useUi.getState();

/** Methods for an automatic cleanup (routine, game launch, Boost). Smart mode acts only when
 *  memory is under pressure; it returns [] on healthy memory, and the caller then does nothing. */
export function autoRamMethods(level: RamLevel): RamMethod[] {
  if (useSettings.getState().ramSmartMode) return smartMethods(level);
  // The standby list is Windows' cache: purge it only when memory is critical (8.2).
  if (level === "healthy") return [];
  return level === "critical" ? ["memoryPriority", "trimWorkingSets", "flushModified", "purgeStandby"] : ["memoryPriority", "trimWorkingSets", "flushModified"];
}

/** Automatic cleanup: measures first and skips healthy memory (MASTER_PROMPT 8.2). */
export async function cleanRamAuto(trigger: "boost" | "status" | "schedule") {
  const st = await backend.getRamStatus();
  const methods = autoRamMethods(st.status);
  if (methods.length === 0) {
    ui().logActivity(tr("ui.lib_actions.ramCleanupSkippedMemoryIs", { trigger: trigger }));
    return null;
  }
  const r = await backend.cleanRam(methods, trigger);
  ui().toast({
    tone: r.freedMB > 0 ? "ok" : "info",
    title: r.freedMB > 0 ? tr("ui.lib_actions.mbMoreMemoryAvailable", { freedMB: r.freedMB }) : tr("ui.lib_actions.noMeasurableChange"),
    body: tr("ui.lib_actions.availableGbGbMeasuredBefore", { beforeGb: (r.availableBeforeMB / 1024).toFixed(1), afterGb: (r.availableAfterMB / 1024).toFixed(1) }),
  });
  ui().logActivity(tr("ui.lib_actions.ramCleanedMb", { trigger: trigger, freedMB: r.freedMB }));
  return r;
}

/** The command palette's "Clean RAM" opens the RAM Cleaner, which explains first when memory is healthy. */
export function openRamCleaner() {
  ui().go("boost", "ram");
}

export async function restoreInternet() {
  await backend.restoreInternet();
  ui().toast({ tone: "ok", title: tr("ui.lib_actions.normalInternetRestored"), body: tr("ui.lib_actions.allOtxGngFirewallRules") });
  ui().logActivity(tr("ui.lib_actions.restoredNormalInternet"));
}

export async function revertEverything() {
  await backend.revertAll();
  ui().toast({ tone: "ok", title: tr("ui.lib_actions.everythingReverted"), body: tr("ui.lib_actions.allOtxGngChangesWere") });
  ui().logActivity(tr("ui.lib_actions.revertedEverythingToTheSnapshot"));
}

export async function setFocus(on: boolean) {
  await backend.setFocusMode(on);
  ui().toast({ tone: on ? "ok" : "info", title: on ? tr("ui.lib_actions.focusModeOn") : tr("ui.lib_actions.focusModeOff") });
  ui().logActivity(on ? tr("ui.lib_actions.focusModeOn") : tr("ui.lib_actions.focusModeOff"));
}
