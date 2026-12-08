/** Benchmark Lab (Step 12): the test in progress (kept across an app or PC restart, so a blocked
 *  test that needs a reboot can continue), the last finished test, and per-card results shown on
 *  the Tweak Cards (5.3). Stored locally only. */
import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import type { Metric } from "../backend/generated/Metric";
import type { TestKind } from "../backend/generated/TestKind";
import type { CardResult, DoneRun, Mode, Step, TestRecord } from "../lib/benchProtocol";

export interface Progress {
  mode: Mode;
  cardId: string | null;
  /** Game exe (the running game is measured). */
  game: string;
  kind: TestKind;
  primary: Metric;
  runsPerSide: number;
  seconds: number;
  scene: string;
  interleaved: boolean;
  plan: Step[];
  done: DoneRun[];
  /** The card's state before the test (put back at the end unless the verdict says otherwise). */
  tweakWasOn: boolean | null;
  startedAt: number;
  /** The side the PC is set to now (null: not known yet). */
  side?: "A" | "B" | null;
  /** The PC was switched to a side that needs a restart (game, app or PC) before the next run. */
  pendingRestart?: boolean;
  /** Network tests: the address every run pings (picked by the first run). */
  pingTarget?: string | null;
}

interface BenchState {
  progress: Progress | null;
  last: TestRecord | null;
  results: Record<string, CardResult>;
  /** A run is being measured or counted down: the start/stop hotkey is registered. */
  hotkeyActive: boolean;
  setProgress: (p: Progress | null) => void;
  patch: (p: Partial<Progress>) => void;
  addRun: (d: DoneRun) => void;
  /** Drops the most recent run (repeat it). */
  dropLast: () => void;
  finish: (t: TestRecord, result?: CardResult) => void;
  setHotkeyActive: (v: boolean) => void;
}

export const useBench = create<BenchState>()(
  persist(
    (set) => ({
      progress: null,
      last: null,
      results: {},
      hotkeyActive: false,
      setProgress: (progress) => set({ progress }),
      patch: (x) => set((s) => (s.progress ? { progress: { ...s.progress, ...x } } : s)),
      addRun: (d) => set((s) => (s.progress ? { progress: { ...s.progress, done: [...s.progress.done, d] } } : s)),
      dropLast: () => set((s) => (s.progress ? { progress: { ...s.progress, done: s.progress.done.slice(0, -1) } } : s)),
      finish: (t, result) =>
        set((s) => ({ progress: null, last: t, results: result ? { ...s.results, [result.cardId]: result } : s.results })),
      setHotkeyActive: (hotkeyActive) => set({ hotkeyActive }),
    }),
    {
      name: "otx-bench",
      storage: createJSONStorage(() => localStorage),
      version: 1,
      partialize: (s) => ({ progress: s.progress, last: s.last, results: s.results }),
    },
  ),
);
