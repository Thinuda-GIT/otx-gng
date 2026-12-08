/** Wires settings to the desktop shell (tray, close-to-tray, global hotkeys, autostart) and
 *  reacts to tray menu and hotkey events. Does nothing in the browser preview. */
import { tr } from "../i18n";
import "../i18n/ui/lib_useDesktopIntegration";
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
import { backend } from "../backend";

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
        useUi.getState().toast({ tone: "warn", title: tr("ui.lib_useDesktopIntegration.shortcutUnavailable"), body: tr("ui.lib_useDesktopIntegration.isAlreadyUsedByAnother", { v: failed.join(", ") }) });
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

  // Step 17: with automatic checks on (off by default), one update check a day, a minute after
  // start. A found update is only announced; installing is always the user's choice.
  useEffect(() => {
    if (!isTauri()) return;
    const id = setTimeout(() => {
      const s = useSettings.getState();
      if (!s.updateAutoCheck || Date.now() - s.updateLastCheck < 24 * 3600_000) return;
      void (async () => {
        // Without an update key the check fails before any request; the catch below keeps it quiet.
        useSettings.getState().set("updateLastCheck", Date.now());
        const found = await backend.checkUpdate(useSettings.getState().updateChannel);
        if (found)
          useUi.getState().toast({ tone: "info", title: tr("ui.lib_useDesktopIntegration.updateAvailable", { version: found.version }), body: tr("ui.lib_useDesktopIntegration.updateAvailableBody") });
      })().catch(() => undefined); // a failed automatic check stays quiet; "Check for updates" shows errors
    }, 60_000);
    return () => clearTimeout(id);
  }, []);

  // Autostart is only touched after the first-run wizard asked the question.
  useEffect(() => {
    if (!isTauri() || !firstRunDone) return;
    setAutostart(launchOnStartup).catch((e: unknown) =>
      useUi.getState().toast({ tone: "error", title: tr("ui.lib_useDesktopIntegration.couldNotChangeStartupSetting"), body: String(e) }),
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
        useUi.getState().toast({ tone: "info", title: tr("ui.lib_useDesktopIntegration.boostEnded"), body: tr("ui.lib_useDesktopIntegration.everythingItChangedWasPut", { again: again }) });
      }),
      onDesktopEvent("reverted-all", () => {
        useLive.getState().setBoostSince(null);
        useUi.getState().toast({ tone: "ok", title: tr("ui.lib_useDesktopIntegration.everythingReverted"), body: tr("ui.lib_useDesktopIntegration.allOtxGngChangesWere") });
        useUi.getState().logActivity(tr("ui.lib_useDesktopIntegration.revertedEverythingToTheSnapshot"));
      }),
      onDesktopEvent<string>("reverted-all-failed", (msg) => useUi.getState().toast({ tone: "error", title: tr("ui.lib_useDesktopIntegration.revertEverythingDidnTFinish"), body: msg, critical: true })),
      onDesktopEvent("internet-restored", () => {
        useUi.getState().toast({ tone: "ok", title: tr("ui.lib_useDesktopIntegration.normalInternetRestored"), body: tr("ui.lib_useDesktopIntegration.everyOtxGngFirewallRule") });
        useUi.getState().logActivity(tr("ui.lib_useDesktopIntegration.restoredNormalInternetHotkey"));
      }),
      // The Mini HUD hotkey is handled in Rust (it works with the window closed); this only says
      // why nothing appeared.
      onDesktopEvent<[boolean, boolean | null]>("hud-toggled", ([hidden, allowed]) => {
        if (hidden) return;
        if (allowed === null) useUi.getState().toast({ tone: "info", title: tr("ui.lib_useDesktopIntegration.miniHud"), body: tr("ui.lib_useDesktopIntegration.itShowsWhileAGame") });
        else if (!allowed) useUi.getState().toast({ tone: "info", title: tr("ui.lib_useDesktopIntegration.miniHudIsOffFor"), body: tr("ui.lib_useDesktopIntegration.allowItInLibraryThe") });
      }),
      onDesktopEvent("shortcut", (a) => {
        if (a === "restartConnections")
          useUi.getState().toast({ tone: "info", title: tr("ui.lib_useDesktopIntegration.restartConnections"), body: tr("ui.lib_useDesktopIntegration.relayConnectionsArriveInPhase") });
      }),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, []);
}
