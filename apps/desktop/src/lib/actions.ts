/** App-wide actions shared by the tray (later), the command palette, hotkeys and pages. */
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
    ui().logActivity(`RAM cleanup skipped (${trigger}): memory is healthy`);
    return null;
  }
  const r = await backend.cleanRam(methods, trigger);
  ui().toast({
    tone: r.freedMB > 0 ? "ok" : "info",
    title: r.freedMB > 0 ? `${r.freedMB} MB more memory available` : "No measurable change",
    body: `Available: ${(r.availableBeforeMB / 1024).toFixed(1)} GB → ${(r.availableAfterMB / 1024).toFixed(1)} GB (measured before and after)`,
  });
  ui().logActivity(`RAM cleaned (${trigger}): ${r.freedMB} MB`);
  return r;
}

/** The command palette's "Clean RAM" opens the RAM Cleaner, which explains first when memory is healthy. */
export function openRamCleaner() {
  ui().go("boost", "ram");
}

export async function restoreInternet() {
  await backend.restoreInternet();
  ui().toast({ tone: "ok", title: "Normal internet restored", body: "All OTX.GNG firewall rules and QoS policies were removed." });
  ui().logActivity("Restored normal internet");
}

export async function revertEverything() {
  await backend.revertAll();
  ui().toast({ tone: "ok", title: "Everything reverted", body: "All OTX.GNG changes were undone from the saved snapshot." });
  ui().logActivity("Reverted everything to the snapshot");
}

export async function setFocus(on: boolean) {
  await backend.setFocusMode(on);
  ui().toast({ tone: on ? "ok" : "info", title: on ? "Focus mode on" : "Focus mode off" });
  ui().logActivity(on ? "Focus mode on" : "Focus mode off");
}
