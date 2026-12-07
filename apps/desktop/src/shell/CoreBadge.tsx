import { tr } from "../i18n";
import "../i18n/ui/shell_coreBadge";
import type { CoreConnection } from "../backend/types";
import { GlassBadge } from "../design-system";

/** One-line Core service state, shared by Settings, the wizard and the top bar. */
export function coreLabel(core: CoreConnection | null): { text: string; tone: "ok" | "warn" | "danger" | "neutral" } {
  if (!core) return { text: tr("ui.shell_coreBadge.checking"), tone: "neutral" };
  switch (core.link) {
    case "connected": {
      const st = core.status;
      if (st?.safeMode) return { text: tr("ui.shell_coreBadge.connectedSafeMode"), tone: "warn" };
      if (st?.mode === "console") return { text: tr("ui.shell_coreBadge.connectedDeveloperConsole"), tone: "warn" };
      return { text: tr("ui.shell_coreBadge.connected"), tone: "ok" };
    }
    case "notRunning":
      return { text: tr("ui.shell_coreBadge.notRunning"), tone: "neutral" };
    case "untrusted":
      return { text: tr("ui.shell_coreBadge.untrustedPipeNotConnected"), tone: "danger" };
    case "rejected":
      return { text: tr("ui.shell_coreBadge.refusedByTheCore"), tone: "danger" };
    case "needsRepair":
      return { text: tr("ui.shell_coreBadge.otxNeedsToBeRepaired"), tone: "warn" };
    default:
      return { text: tr("ui.shell_coreBadge.error"), tone: "danger" };
  }
}

export function CoreBadge({ core }: { core: CoreConnection | null }) {
  const l = coreLabel(core);
  return (
    <span title={core?.message ?? undefined}>
      <GlassBadge tone={l.tone}>{l.text}</GlassBadge>
    </span>
  );
}
