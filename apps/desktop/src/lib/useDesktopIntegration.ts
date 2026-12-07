/** Wires settings to the desktop shell (tray, close-to-tray, global hotkeys, autostart) and
 *  reacts to tray menu and hotkey events. Does nothing in the browser preview. */
import { useEffect } from "react";
import { notifyGate, onDesktopEvent, setAutostart, setCloseToTray, setShortcuts } from "../backend/tauri";
import { OPEN_GATE } from "./etiquette";
import { isTauri } from "./tauri";
import { useBench } from "../store/bench";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";
import { useLive } from "../store/live";
import { useRamRoutine } from "./useRamRoutine";
import { useGameWatcher } from "./useGameWatcher";
import { useFailover } from "./useFailover";

export function useDesktopIntegration(): void {
  useRamRoutine();
  useGameWatcher();
  useFailover();
  const minimizeToTray = useSettings((s) => s.minimizeToTray);
  const restart = useSettings((s) => s.restartShortcut);
  const restore = useSettings((s) => s.restoreShortcut);
  const bench = useSettings((s) => s.benchShortcut);
  const hud = useSettings((s) => s.hudShortcut);
  const restartOn = useSettings((s) => s.restartShortcutOn);
  const restoreOn = useSettings((s) => s.restoreShortcutOn);
  const hudOn = useSettings((s) => s.hudShortcutOn);
  const benchActive = useBench((s) => s.hotkeyActive);
  const launchOnStartup = useSettings((s) => s.launchOnStartup);
  const firstRunDone = useSettings((s) => s.firstRunDone);

  useEffect(() => {
    if (isTauri()) void setCloseToTray(minimizeToTray);
  }, [minimizeToTray]);

  useEffect(() => {
    if (!isTauri()) return;
    // Only the hotkeys the user turned on (Step 14); the Benchmark Lab one only during a test.
    const on: [string, string][] = [];
    if (restartOn) on.push(["restartConnections", restart]);
    if (restoreOn) on.push(["restoreInternet", restore]);
    if (hudOn) on.push(["hudToggle", hud]);
    if (benchActive) on.push(["benchRun", bench]);
    void setShortcuts(on).then((failed) => {
      useUi.getState().setShortcutFailures(failed);
      if (failed.length)
        useUi.getState().toast({ tone: "warn", title: "Shortcut unavailable", body: `${failed.join(", ")} is already used by another app or is not valid. Pick another in General Settings.` });
    });
  }, [restart, restore, bench, benchActive, hud, restartOn, restoreOn, hudOn]);

  // Step 14: ask the app (Windows' notification state, game in front, session) every 2 s.
  useEffect(() => {
    if (!isTauri()) return;
    const tick = () => void notifyGate().then((g) => useUi.getState().setGate(g), () => useUi.getState().setGate(OPEN_GATE));
    tick();
    const id = setInterval(tick, 2000);
    // Held messages wait until the user looks at the window, not only until the game closes.
    const seen = () => useUi.getState().flushHeld();
    window.addEventListener("focus", seen);
    document.addEventListener("visibilitychange", seen);
    return () => {
      clearInterval(id);
      window.removeEventListener("focus", seen);
      document.removeEventListener("visibilitychange", seen);
    };
  }, []);

  // Autostart is only touched after the first-run wizard asked the question.
  useEffect(() => {
    if (!isTauri() || !firstRunDone) return;
    setAutostart(launchOnStartup).catch((e: unknown) =>
      useUi.getState().toast({ tone: "error", title: "Could not change startup setting", body: String(e) }),
    );
  }, [launchOnStartup, firstRunDone]);

  useEffect(() => {
    if (!isTauri()) return;
    const offs: Promise<() => void>[] = [
      // The tray menu and the restore hotkey act in Rust (they work with the window closed); these
      // only tell the user what happened.
      onDesktopEvent<string[]>("boost-ended", (reopened) => {
        useLive.getState().setBoostSince(null);
        const again = reopened.length ? ` Reopened: ${reopened.join(", ")}.` : "";
        useUi.getState().toast({ tone: "info", title: "Boost ended", body: `Everything it changed was put back.${again}` });
      }),
      onDesktopEvent("reverted-all", () => {
        useLive.getState().setBoostSince(null);
        useUi.getState().toast({ tone: "ok", title: "Everything reverted", body: "All OTX.GNG changes were undone from the saved snapshot." });
        useUi.getState().logActivity("Reverted everything to the snapshot (tray)");
      }),
      onDesktopEvent<string>("reverted-all-failed", (msg) => useUi.getState().toast({ tone: "error", title: "Revert everything didn't finish", body: msg, critical: true })),
      onDesktopEvent("internet-restored", () => {
        useUi.getState().toast({ tone: "ok", title: "Normal internet restored", body: "Every OTX.GNG firewall rule and QoS limit was removed." });
        useUi.getState().logActivity("Restored normal internet (hotkey)");
      }),
      // The Mini HUD hotkey is handled in Rust (it works with the window closed); this only says
      // why nothing appeared.
      onDesktopEvent<[boolean, boolean | null]>("hud-toggled", ([hidden, allowed]) => {
        if (hidden) return;
        if (allowed === null) useUi.getState().toast({ tone: "info", title: "Mini HUD", body: "It shows while a game runs whose profile allows it." });
        else if (!allowed) useUi.getState().toast({ tone: "info", title: "Mini HUD is off for this game", body: "Allow it in Library → the game → Profile." });
      }),
      onDesktopEvent("shortcut", (a) => {
        if (a === "restartConnections")
          useUi.getState().toast({ tone: "info", title: "Restart connections", body: "Relay connections arrive in Phase 9. Nothing to restart yet." });
      }),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, []);
}
