/** Game-time etiquette (Step 14): non-critical messages wait while the user plays.
 *  The rules live in the app's Rust side (`etiquette.rs`, `notify_gate`); this decides what the UI
 *  does with a message, and what it shows once the wait is over. */

export interface Gate {
  /** Windows says the user is busy, a game is in front, or a game session runs. */
  queue: boolean;
  reason: string | null;
}

export const OPEN_GATE: Gate = { queue: false, reason: null };

/** Show now, or hold until the session ends. Critical messages and anything the user sees while
 *  looking at OTX.GNG's own window (feedback for what they just clicked) are shown at once. */
export function routeToast(gate: Gate, critical: boolean, windowFocused: boolean): "show" | "hold" {
  return critical || windowFocused || !gate.queue ? "show" : "hold";
}

/** Held messages, oldest first, at most this many. */
export const HELD_MAX = 20;

/** What to show when the wait is over: the last few as they were, the rest summed up in one. */
export function flushHeld<T extends { title: string }>(held: T[], show = 3): { shown: T[]; more: number } {
  const shown = held.slice(-show);
  return { shown, more: held.length - shown.length };
}
