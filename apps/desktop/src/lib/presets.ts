/** Tweak presets (MASTER_PROMPT 5.4). Pure: decides which tweaks a preset turns on. */
import type { Tweak, TweakPreset } from "../backend/types";

export const PRESET_VIEW: Record<Exclude<TweakPreset, "custom">, { label: string; help: string }> = {
  default: { label: "Default", help: "Undoes only what OTX.GNG changed. It never guesses Windows defaults." },
  onlyWhatWorks: {
    label: "Only what works",
    help: "Safe tweaks with documented evidence whose conditions fit this PC, plus tweaks your own A/B tests showed help here.",
  },
  high: { label: "High performance", help: "A wider curated set, including Moderate tweaks. Read each card first." },
};

/** "Only what works": Safe + Documented, switchable, nothing in "Not recommended if" matches this
 *  PC — or proven on this PC by the user's own A/B test. */
export function qualifiesOnlyWhatWorks(t: Tweak, provenHere: ReadonlySet<string> = new Set()): boolean {
  if (!t.supported) return false;
  if (provenHere.has(t.id)) return true;
  return t.risk === "safe" && t.evidence === "documented" && !t.notRecommendedIf.some((r) => r.matches);
}

/** The tweaks a preset turns on. Default turns nothing on. Presets only add: they never switch
 *  off a tweak the user turned on (Default is the way back). */
export function presetTargets(preset: Exclude<TweakPreset, "custom">, tweaks: Tweak[], provenHere: ReadonlySet<string> = new Set()): Set<string> {
  if (preset === "default") return new Set();
  const pick = preset === "high" ? (t: Tweak) => t.supported && t.inHighPerformance : (t: Tweak) => qualifiesOnlyWhatWorks(t, provenHere);
  return new Set(tweaks.filter(pick).map((t) => t.id));
}

/** The on/off calls a preset makes from the current state. */
export function presetPlan(preset: Exclude<TweakPreset, "custom">, tweaks: Tweak[], provenHere?: ReadonlySet<string>): { id: string; on: boolean }[] {
  if (preset === "default") return tweaks.filter((t) => t.supported && t.enabled).map((t) => ({ id: t.id, on: false }));
  const want = presetTargets(preset, tweaks, provenHere);
  return tweaks.filter((t) => want.has(t.id) && !t.enabled).map((t) => ({ id: t.id, on: true }));
}
