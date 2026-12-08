/** Live data: system info, a rolling metrics history and the effective glass tier. */
import { create } from "zustand";
import type { CoreConnection, Metrics, SystemSnapshot } from "../backend/types";
import type { EffectiveGlass, GpuTier } from "../lib/glassQuality";
import type { RunningGame } from "../backend/gameMode";

export const HISTORY = 120; // samples kept for charts

interface LiveStore {
  system: SystemSnapshot | null;
  core: CoreConnection | null;
  latest: Metrics | null;
  history: Metrics[];
  gpuTier: GpuTier;
  glass: EffectiveGlass;
  paused: boolean;
  /** A library or known game currently running (detected by exe name). */
  runningGame: RunningGame | null;
  setRunningGame: (g: RunningGame | null) => void;
  /** Increments when a new session report was saved (pages reload their list). */
  sessionsVersion: number;
  bumpSessions: () => void;
  /** When Game Mode (Boost) started for the running game, ms since epoch; null when not active. */
  boostSince: number | null;
  setBoostSince: (t: number | null) => void;
  setSystem: (s: SystemSnapshot) => void;
  setCore: (c: CoreConnection) => void;
  push: (m: Metrics) => void;
  setGpuTier: (t: GpuTier) => void;
  setGlass: (g: EffectiveGlass) => void;
  setPaused: (p: boolean) => void;
}

export const useLive = create<LiveStore>()((set) => ({
  system: null,
  core: null,
  latest: null,
  history: [],
  gpuTier: "unknown",
  glass: "full",
  paused: false,
  runningGame: null,
  // A game that closes also ends its Boost.
  sessionsVersion: 0,
  bumpSessions: () => set((s) => ({ sessionsVersion: s.sessionsVersion + 1 })),
  setRunningGame: (runningGame) => set(runningGame ? { runningGame } : { runningGame, boostSince: null }),
  boostSince: null,
  setBoostSince: (boostSince) => set({ boostSince }),
  setSystem: (system) => set({ system }),
  setCore: (core) => set({ core }),
  push: (m) => set((s) => ({ latest: m, history: [...s.history.slice(-(HISTORY - 1)), m] })),
  setGpuTier: (gpuTier) => set({ gpuTier }),
  setGlass: (glass) => set({ glass }),
  setPaused: (paused) => set({ paused }),
}));
