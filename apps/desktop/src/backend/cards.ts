import cardsJson from "../../../../crates/otx-tweaks/data/cards.json";
import type { Tweak } from "./types";

/** A Tweak Card (MASTER_PROMPT 5.1). The data lives in crates/otx-tweaks/data/cards.json and is
 *  shared with the Core, the app backend and docs/TWEAKS.md, so all of them say the same thing. */
export interface TweakCard {
  id: string;
  name: string;
  description: string;
  category: Tweak["group"];
  icon: string;
  problem: string;
  mechanism: { summary: string; changes: string[]; docsUrl: string };
  helpsWhen: string[];
  doesNotHelpWhen: string[];
  risk: Tweak["risk"];
  sideEffects: string[];
  evidence: Tweak["evidence"];
  sources: string[];
  successMetric: { kind: "fps" | "latency" | "input" | "storage" | "network"; measure: string; testPlan: string };
  scope: "session" | "persistent" | "repair" | "user_choice";
  restart: "none" | "game" | "app" | "reboot";
  preconditions: string[];
  appliesTo: ("win10" | "win11")[];
  appliedFrom: "pcBoost" | "gameProfile" | "gameSession";
  status: "works" | "experimental" | "notAvailable" | "heldBack";
  statusReason: string | null;
  inHighPerformance: boolean;
  note?: string;
}

export const TWEAK_CARDS = cardsJson as TweakCard[];

/** Part 5.2 gate as the UI sees it (the Rust side also checks that every field is filled). */
export function isSwitchable(c: TweakCard): boolean {
  return (c.status === "works" || c.status === "experimental") && c.appliedFrom === "pcBoost";
}

/** PC Boost list entries, before the live on/off state is known. */
export function tweaksFromCards(cards: TweakCard[] = TWEAK_CARDS): Omit<Tweak, "enabled" | "notRecommendedIf">[] {
  return cards.map((c) => ({
    id: c.id,
    group: c.category,
    icon: c.icon,
    title: c.name,
    description: c.description,
    risk: c.risk,
    evidence: c.evidence,
    beta: c.status === "experimental",
    requiresReboot: c.restart === "reboot",
    appliesTo: c.appliesTo,
    inHighPerformance: c.inHighPerformance,
    supported: isSwitchable(c),
    unsupportedReason: isSwitchable(c) ? undefined : (c.statusReason ?? undefined),
    conflictNote: c.note,
  }));
}
