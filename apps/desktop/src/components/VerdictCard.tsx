/** Bottleneck verdict (Step 6): verdict, confidence, what to do, the evidence numbers, "How we
 *  decided" and what data was missing. Used live (Usage Monitor, active game card) and in reports. */
import { tr } from "../i18n";
import "../i18n/ui/components_verdictCard";
import type { Verdict } from "../backend/generated/Verdict";
import type { VerdictId } from "../backend/generated/VerdictId";
import { GlassBadge, GlassButton } from "../design-system";
import { TITLE } from "../lib/bottleneck";
import { useUi, type PageId } from "../store/ui";

const TONE: Record<VerdictId, "ok" | "warn" | "danger" | "info" | "neutral"> = {
  capped: "ok",
  noClearLimit: "ok",
  gpuLimited: "info",
  cpuLimited: "warn",
  ramPressure: "warn",
  vramFull: "warn",
  throttling: "danger",
  storageHitches: "warn",
  network: "warn",
  unknown: "neutral",
};

/** Where the matching fix or test lives. */
const NEXT: Partial<Record<VerdictId, { page: PageId; tab?: string; label: string }>> = {
  cpuLimited: { page: "usage", label: tr("ui.components_verdictCard.seeWhatUsesTheCpu") },
  ramPressure: { page: "usage", label: tr("ui.components_verdictCard.reviewMemoryHeavyApps") },
  throttling: { page: "boost", label: tr("ui.components_verdictCard.checkThePowerMode") },
  storageHitches: { page: "library", label: tr("ui.components_verdictCard.checkWhereYourGamesAre") },
  network: { page: "network", label: tr("ui.components_verdictCard.testYourConnection") },
  gpuLimited: { page: "benchmark", label: tr("ui.components_verdictCard.measureASettingsChange") },
  noClearLimit: { page: "benchmark", label: tr("ui.components_verdictCard.measureASettingsChange") },
};

export function VerdictCard({ verdict, compact = false }: { verdict: Verdict; compact?: boolean }) {
  const go = useUi((s) => s.go);
  const next = NEXT[verdict.id];
  return (
    <div className="space-y-3" aria-label={tr("ui.components_verdictCard.bottleneck", { title: verdict.title })} role="group">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-head text-xl font-bold">{verdict.title}</span>
        <GlassBadge tone={TONE[verdict.id]}>{verdict.confidence[0]!.toUpperCase() + verdict.confidence.slice(1)} confidence</GlassBadge>
        {verdict.also.map((a) => (
          <GlassBadge key={a} tone="neutral" title={tr("ui.components_verdictCard.alsoMatched")}>
            {tr("ui.components_verdictCard.also")}{" "}{TITLE[a]}
          </GlassBadge>
        ))}
      </div>
      <p className="text-t1">{verdict.advice}</p>
      {!compact && verdict.evidence.length > 0 && (
        <dl className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-6 gap-y-1 text-[13px]">
          {verdict.evidence.map(([k, v]) => (
            <div key={k} className="contents">
              <dt className="text-t2">{k}</dt>
              <dd className="num m-0 text-right text-t1">{v}</dd>
            </div>
          ))}
        </dl>
      )}
      <details className="text-[13px]">
        <summary className="cursor-pointer text-t2 hover:text-t1">{tr("ui.components_verdictCard.howWeDecided")}</summary>
        <ul className="mt-2 space-y-1 text-t1">
          {verdict.how.map((h) => (
            <li key={h}>• {h}</li>
          ))}
        </ul>
        {verdict.missing.length > 0 && <p className="mt-2 text-t2">{tr("ui.components_verdictCard.notAvailable")}{" "}{verdict.missing.join(", ")}.</p>}
      </details>
      {next && !compact && (
        <GlassButton size="sm" onClick={() => go(next.page, next.tab)}>
          {next.label}
        </GlassButton>
      )}
    </div>
  );
}
