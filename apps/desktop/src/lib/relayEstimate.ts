// Route Lab "Would a relay help?" (Step 11.8). An estimate only: the relay path is your ping to the
// relay plus the relay's own ping to the game server, plus a little overhead. Routing game traffic
// through a relay stays Not available in this version.

/** Extra delay a relay adds by itself (forwarding, an extra hop), in ms. */
export const RELAY_OVERHEAD_MS = 3;

export type RelayVerdict = "likely" | "small" | "no" | "unknown";

export interface RelayEstimate {
  verdict: RelayVerdict;
  /** Estimated ping through the relay, when both legs are known. */
  viaMs: number | null;
  /** Direct minus via (positive = the relay path is faster). */
  savingMs: number | null;
  text: string;
}

const r0 = (v: number) => Math.round(v);

export function relayEstimate(
  directMs: number | null,
  toRelayMs: number | null,
  relayToTargetMs: number | null,
): RelayEstimate {
  if (
    directMs === null ||
    !Number.isFinite(directMs) ||
    toRelayMs === null ||
    !Number.isFinite(toRelayMs)
  ) {
    return {
      verdict: "unknown",
      viaMs: null,
      savingMs: null,
      text: "Measure the route and ping a relay first.",
    };
  }
  if (toRelayMs + RELAY_OVERHEAD_MS >= directMs) {
    return {
      verdict: "no",
      viaMs: null,
      savingMs: null,
      text: `No: reaching the relay alone takes ${r0(toRelayMs)} ms, about as long as the direct path (${r0(directMs)} ms) or longer.`,
    };
  }
  if (relayToTargetMs === null || !Number.isFinite(relayToTargetMs)) {
    const budget = directMs - toRelayMs - RELAY_OVERHEAD_MS;
    return {
      verdict: "unknown",
      viaMs: null,
      savingMs: null,
      text: `Maybe: it could help only if the relay reaches the game server in under ${r0(budget)} ms. The relay's own ping to the game server isn't known (run Analyze route first, or the server ignores ICMP), so this can't be checked.`,
    };
  }
  const via = toRelayMs + relayToTargetMs + RELAY_OVERHEAD_MS;
  const saving = directMs - via;
  if (saving >= 10)
    return {
      verdict: "likely",
      viaMs: via,
      savingMs: saving,
      text: `Likely: about ${r0(via)} ms through the relay instead of ${r0(directMs)} ms direct (about ${r0(saving)} ms less).`,
    };
  if (saving >= 3)
    return {
      verdict: "small",
      viaMs: via,
      savingMs: saving,
      text: `A little: about ${r0(via)} ms through the relay instead of ${r0(directMs)} ms (${r0(saving)} ms less), which is within normal ping variation.`,
    };
  return {
    verdict: "no",
    viaMs: via,
    savingMs: saving,
    text: `No: about ${r0(via)} ms through the relay, not better than ${r0(directMs)} ms direct.`,
  };
}

export const RELAY_CAVEATS =
  "An estimate from a few pings, not a promise: game servers, relays and the paths between them change during the day, and a relay can only help when the slow part is between your ISP and the game network. Routing game traffic through a relay is Not available in this version.";
