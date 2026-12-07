import { tr } from "../i18n";
import "../i18n/ui/lib_relayEstimate";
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
      text: tr("ui.lib_relayEstimate.measureTheRouteAndPing"),
    };
  }
  if (toRelayMs + RELAY_OVERHEAD_MS >= directMs) {
    return {
      verdict: "no",
      viaMs: null,
      savingMs: null,
      text: tr("ui.lib_relayEstimate.noReachingTheRelayAlone", { toRelayMs: r0(toRelayMs), directMs: r0(directMs) }),
    };
  }
  if (relayToTargetMs === null || !Number.isFinite(relayToTargetMs)) {
    const budget = directMs - toRelayMs - RELAY_OVERHEAD_MS;
    return {
      verdict: "unknown",
      viaMs: null,
      savingMs: null,
      text: tr("ui.lib_relayEstimate.maybeItCouldHelpOnly", { budget: r0(budget) }),
    };
  }
  const via = toRelayMs + relayToTargetMs + RELAY_OVERHEAD_MS;
  const saving = directMs - via;
  if (saving >= 10)
    return {
      verdict: "likely",
      viaMs: via,
      savingMs: saving,
      text: tr("ui.lib_relayEstimate.likelyAboutMsThroughThe", { via: r0(via), directMs: r0(directMs), saving: r0(saving) }),
    };
  if (saving >= 3)
    return {
      verdict: "small",
      viaMs: via,
      savingMs: saving,
      text: tr("ui.lib_relayEstimate.aLittleAboutMsThrough", { via: r0(via), directMs: r0(directMs), saving: r0(saving) }),
    };
  return {
    verdict: "no",
    viaMs: via,
    savingMs: saving,
    text: tr("ui.lib_relayEstimate.noAboutMsThroughThe", { via: r0(via), directMs: r0(directMs) }),
  };
}

export const RELAY_CAVEATS = tr("ui.lib_relayEstimate.caveats");
