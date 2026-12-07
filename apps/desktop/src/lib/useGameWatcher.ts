/** Game detection and automatic Game Mode run in the app's Rust side (so they keep working while
 *  the window is closed to the tray). This hook only mirrors their events into the UI and pushes
 *  the current settings and profiles down. */
import { tr } from "../i18n";
import "../i18n/ui/lib_useGameWatcher";
import { invoke } from "@tauri-apps/api/core";
import { useEffect } from "react";
import { closeListFor, sessionProfileFrom, type RunningGame } from "../backend/gameMode";
import type { CloseRule } from "./background";
import { backend } from "../backend";
import { useShaper } from "../store/shaper";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import type { SessionReport } from "../backend/generated/SessionReport";
import { onDesktopEvent } from "../backend/tauri";
import { isTauri } from "./tauri";
import { useLive } from "../store/live";
import { DEFAULT_PROFILE, useProfiles } from "../store/profiles";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

export function sameGame(a: RunningGame | null, b: RunningGame | null): boolean {
  return a?.gameId === b?.gameId && a?.process.pid === b?.process.pid && a?.process.createTime === b?.process.createTime;
}

/** Focus mode was turned on by a game's profile (and goes off with the game). */
let focusByProfile = false;

export function useGameWatcher(): void {
  const autoGameMode = useSettings((s) => s.autoGameMode);
  const allow = useSettings((s) => s.ramAllowList);
  const profiles = useProfiles((s) => s.profiles);
  const recordSessions = useSettings((s) => s.recordSessions);
  const sessionsMax = useSettings((s) => s.sessionsMax);
  const sessionsMaxMb = useSettings((s) => s.sessionsMaxMb);
  const userMarks = useSettings((s) => s.userMarks);
  const keepUntouched = useSettings((s) => s.keepUntouched);
  const closeDuringPlay = useSettings((s) => s.closeDuringPlay);
  const pauseServices = useSettings((s) => s.pauseServices);
  const pauseNetwork = useSettings((s) => s.pauseNetwork);
  const runningExe = useLive((s) => s.runningGame?.exe ?? null);
  const hudCorner = useSettings((s) => s.hudCorner);
  const hudStyle = useSettings((s) => s.hudStyle);
  const dryRun = useSettings((s) => s.dryRun);

  // Push automation settings to Rust whenever they change.
  useEffect(() => {
    if (!isTauri()) return;
    const map: Record<string, ReturnType<typeof sessionProfileFrom>> = { default: sessionProfileFrom(DEFAULT_PROFILE) };
    const extras: Record<string, { close: CloseRule[]; record: boolean | null; hud: boolean }> = {};
    for (const [id, saved] of Object.entries(profiles)) {
      const p = { ...DEFAULT_PROFILE, ...saved };
      map[id] = sessionProfileFrom(p);
      // The Mini HUD only for games whose own profile allows it (strict games: after the notice).
      extras[id] = { close: closeListFor(p), record: p.recordSession === "default" ? null : p.recordSession === "on", hud: p.miniHud };
    }
    const defClose = closeListFor(DEFAULT_PROFILE);
    if (defClose.length) extras.default = { close: defClose, record: null, hud: false };
    const hud = { corner: hudCorner, style: hudStyle };
    const config = { autoGameMode, profiles: map, userMarks, recordSessions, sessionsMax, sessionsMaxMb, extras, keep: keepUntouched, hud, dryRun };
    void invoke("set_automation", { config }).catch(() => undefined);
  }, [autoGameMode, allow, profiles, userMarks, recordSessions, sessionsMax, sessionsMaxMb, keepUntouched, closeDuringPlay, pauseServices, pauseNetwork, hudCorner, hudStyle, dryRun]);

  // Focus mode: tell the Core which game runs, so its rules (and launchers') are held back even
  // without a Boost session, and come back when it closes.
  useEffect(() => {
    if (!isTauri() || !useShaper.getState().focus) return;
    void backend.setFocusMode(true).catch(() => undefined);
  }, [runningExe]);

  // Mirror events into the UI.
  useEffect(() => {
    if (!isTauri()) return;
    void invoke<RunningGame | null>("running_game").then((g) => useLive.getState().setRunningGame(g)).catch(() => undefined);
    const ui = () => useUi.getState();
    const offs = [
      onDesktopEvent<RunningGame>("game-started", (g) => {
        if (!sameGame(useLive.getState().runningGame, g)) useLive.getState().setRunningGame(g);
        ui().logActivity(tr("ui.lib_useGameWatcher.started", { exe: g.exe }));
      }),
      onDesktopEvent<RunningGame>("game-closed", (g) => {
        useLive.getState().setRunningGame(null);
        if (focusByProfile) {
          focusByProfile = false;
          void backend.setFocusMode(false).catch(() => undefined);
        }
        ui().toast({ tone: "info", title: tr("ui.lib_useGameWatcher.closed", { exe: g.exe }), body: tr("ui.lib_useGameWatcher.gameModeChangesWereReverted") });
        ui().logActivity(tr("ui.lib_useGameWatcher.closedSessionReverted", { exe: g.exe }));
      }),
      onDesktopEvent<[string, SessionReport]>("game-mode-started", ([exe, r]) => {
        useLive.getState().setBoostSince(Date.now());
        // Profiles 2.0 Focus template: Focus mode for this game only, off again when it closes.
        const game = useLive.getState().runningGame;
        const p = useProfiles.getState().get(game?.gameId ?? "default");
        if (p.focusTemplate === "focus" && !useShaper.getState().focus) {
          focusByProfile = true;
          void backend.setFocusMode(true).catch(() => (focusByProfile = false));
        }
        const failed = r.steps.filter((s) => s.status === "failed");
        ui().toast({
          tone: failed.length ? "warn" : "ok",
          title: exe ? tr("ui.lib_useGameWatcher.gameModeOnFor", { exe: exe }) : tr("ui.lib_useGameWatcher.boostOn"),
          body: failed.length ? failed.map((f) => `${f.label}: ${f.detail}`).join("; ") : tr("ui.lib_useGameWatcher.mbFreedEverythingRevertsWhen", { freedMb: Math.max(0, r.freedMb) }),
        });
      }),
      onDesktopEvent<MatchSummary>("session-recorded", (m) => {
        ui().toast({ tone: "info", title: tr("ui.lib_useGameWatcher.sessionSaved", { name: m.name }), body: m.avgFps !== null ? tr("ui.lib_useGameWatcher.fpsAverageStuttersOpenSessions", { avgFps: Math.round(m.avgFps), stutters: m.stutters }) : tr("ui.lib_useGameWatcher.openSessionsForTheReport") });
        ui().logActivity(tr("ui.lib_useGameWatcher.sessionSaved2", { name: m.name }));
        useLive.getState().bumpSessions();
      }),
      onDesktopEvent<[string, string]>("game-mode-failed", ([exe, msg]) => ui().toast({ tone: "error", title: tr("ui.lib_useGameWatcher.gameModeCouldNotStart", { exe: exe }), body: msg, critical: true })),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, []);
}
