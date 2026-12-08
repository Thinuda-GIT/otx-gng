/** PC Checkup (Step 7): a read-only scan with plain findings. Every fix is shown before it runs,
 *  is journaled, and can be undone from "What OTX.GNG changed". Security items are read-only. */
import { tr } from "../i18n";
import "../i18n/ui/pages_pcCheckup";
import { ExternalLink, Stethoscope, Wrench } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { backend } from "../backend";
import type { Finding } from "../backend/generated/Finding";
import type { Repair } from "../backend/generated/Repair";
import { PageHeader, Panel } from "../components/ui";
import { ConfirmDialog, EmptyState, GlassBadge, GlassButton, GlassModal, GlassSegmented, StatTile } from "../design-system";
import { CATEGORIES, STATUS_VIEW, repairOf, safeFixes, sortFindings, summarize } from "../lib/checkup";
import { timeAgo } from "../lib/format";
import { useCheckup } from "../store/checkup";
import { useSettings } from "../store/settings";
import { useUi, type PageId } from "../store/ui";

const KEEP_SECONDS = 15;
const DEEP_SECONDS = 60;

/** Appendix D: which games need what (shown with the security findings). */
const GAME_REQUIREMENTS: { text: string; url: string }[] = [
  { text: tr("ui.pages_pcCheckup.battlefield6SecureBoot"), url: "https://www.ea.com/games/battlefield/battlefield-6/news/secure-boot-information" },
  { text: tr("ui.pages_pcCheckup.callOfDutyBlackOps"), url: "https://hothardware.com/news/cod-black-ops-7-battlefield-6-require-tpm-20-secure-boot" },
  { text: tr("ui.pages_pcCheckup.faceitSecureBootAndTpm"), url: "https://support.faceit.com/hc/en-us/articles/9394666828188" },
  { text: tr("ui.pages_pcCheckup.riotVanguardPreCheckWindows"), url: "https://www.riotgames.com/en/news/vanguard-on-demand" },
];

type Filter = "attention" | "all";

export function PcCheckup() {
  const report = useCheckup((s) => s.last);
  const setReport = useCheckup((s) => s.setLast);
  const dryRun = useSettings((s) => s.dryRun);
  const toast = useUi((s) => s.toast);
  const go = useUi((s) => s.go);
  const [scanning, setScanning] = useState<null | "quick" | "deep">(null);
  const [deepLeft, setDeepLeft] = useState(0);
  const [filter, setFilter] = useState<Filter>("attention");
  const [confirm, setConfirm] = useState<{ repairs: Repair[]; preview: string[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const [keep, setKeep] = useState<{ device: string; prev: number; hz: number; left: number } | null>(null);

  const scan = async (deep: boolean) => {
    setScanning(deep ? "deep" : "quick");
    setDeepLeft(deep ? DEEP_SECONDS : 0);
    try {
      setReport(await backend.runCheckup(deep, null));
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_pcCheckup.theCheckupDidnTFinish"), body: String(e) });
    } finally {
      setScanning(null);
    }
  };

  // Deep-scan countdown (the latency trace takes a fixed 60 s).
  useEffect(() => {
    if (scanning !== "deep") return;
    const t = setInterval(() => setDeepLeft((s) => Math.max(0, s - 1)), 1000);
    return () => clearInterval(t);
  }, [scanning]);

  const counts = report ? summarize(report.findings) : null;
  const safe = useMemo(() => (report ? safeFixes(report) : []), [report]);

  /** Shows what the repairs would change (a dry run each), then asks. */
  const ask = async (repairs: Repair[]) => {
    setBusy(true);
    try {
      const preview: string[] = [];
      for (const r of repairs) {
        try {
          const a = await backend.checkupRepair(r.id, true);
          preview.push(...a.changes.map((c) => `${r.title}: ${c}`));
        } catch (e) {
          preview.push(`${r.title}: ${String(e)}`);
        }
        if (r.reboot) preview.push(`${r.title}: takes effect after a restart`);
      }
      setConfirm({ repairs, preview });
    } finally {
      setBusy(false);
    }
  };

  const apply = async (repairs: Repair[]) => {
    setConfirm(null);
    setBusy(true);
    let ok = 0;
    let reboot = false;
    for (const r of repairs) {
      try {
        const a = await backend.checkupRepair(r.id, dryRun);
        ok++;
        reboot ||= r.reboot && !dryRun;
        if (dryRun) toast({ tone: "info", title: tr("ui.pages_pcCheckup.dryRun", { title: r.title }), body: a.changes.join("\n") });
      } catch (e) {
        toast({ tone: "error", title: tr("ui.pages_pcCheckup.didnTApply", { title: r.title }), body: String(e) });
      }
    }
    setBusy(false);
    if (!dryRun && ok > 0) {
      toast({
        tone: "ok",
        title: ok === 1 ? tr("ui.pages_pcCheckup.fixed1Item") : tr("ui.pages_pcCheckup.fixedItems", { ok: ok }),
        body: tr("ui.pages_pcCheckup.undoAnyOfThemIn", { v: reboot ? " Restart the PC for the page file or boot change to take effect." : "" }),
      });
      await scan(false);
    }
  };

  const fixRefresh = async () => {
    const d = report?.facts.display.displays.find((x) => x.maxHz > x.hz);
    if (!d) return;
    if (dryRun) {
      toast({ tone: "info", title: tr("ui.pages_pcCheckup.dryRunRefreshRate"), body: tr("ui.pages_pcCheckup.hzHz", { name: d.name, hz: d.hz, maxHz: d.maxHz }) });
      return;
    }
    try {
      const prev = await backend.setDisplayRefresh(d.device, d.maxHz);
      setKeep({ device: d.device, prev, hz: d.maxHz, left: KEEP_SECONDS });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_pcCheckup.theRefreshRateDidnT"), body: String(e) });
    }
  };

  const fix = (f: Finding) => {
    if (!report) return;
    const r = repairOf(f, report);
    if (!r) return;
    if (r.id === "refreshRate") void fixRefresh();
    else void ask([r]);
  };

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_pcCheckup.pcCheckup")}
        subtitle={tr("ui.pages_pcCheckup.aReadOnlyScanNothing")}
        actions={
          <div className="flex flex-wrap gap-2">
            <GlassButton kind="primary" onClick={() => void scan(false)} disabled={scanning !== null || busy}>
              {scanning === "quick" ? tr("ui.pages_pcCheckup.scanning") : tr("ui.pages_pcCheckup.quickScan")}
            </GlassButton>
            <GlassButton onClick={() => void scan(true)} disabled={scanning !== null || busy}>
              {scanning === "deep" ? tr("ui.pages_pcCheckup.deepScanS", { deepLeft: deepLeft }) : tr("ui.pages_pcCheckup.deepScanAbout1Min")}
            </GlassButton>
          </div>
        }
      />

      {!report && (
        <EmptyState
          icon={<Stethoscope size={28} aria-hidden />}
          title={scanning ? tr("ui.pages_pcCheckup.scanningYourPc") : tr("ui.pages_pcCheckup.noCheckupYet")}
          action={
            !scanning && (
              <GlassButton kind="primary" onClick={() => void scan(false)}>
                {tr("ui.pages_pcCheckup.runAQuickScan")}
              </GlassButton>
            )
          }
        >
          {tr("ui.pages_pcCheckup.checksPowerDisplayMemoryStorage")}
        </EmptyState>
      )}

      {report && counts && (
        <>
          <div className="mb-5 grid grid-cols-2 gap-4 lg:grid-cols-4">
            <StatTile label={tr("ui.pages_pcCheckup.problems")} value={counts.problems} color="var(--danger)" />
            <StatTile label={tr("ui.pages_pcCheckup.canImprove")} value={counts.canImprove} color="var(--warn)" />
            <StatTile label="OK" value={counts.ok} color="var(--success)" />
            <StatTile label={tr("ui.pages_pcCheckup.unknown")} value={counts.unknown} color="var(--text-2)" hint={tr("ui.pages_pcCheckup.factsThisPcDidnT")} />
          </div>

          <div className="mb-5 flex flex-wrap items-center gap-3">
            <span className="text-[13px] text-t2" role="status">
              {report.deep ? tr("ui.pages_pcCheckup.deepScan") : tr("ui.pages_pcCheckup.quickScan")} {timeAgo(report.finishedUnix * 1000)}{tr("ui.pages_pcCheckup.took")}{" "}{(report.durationMs / 1000).toFixed(1)} s
            </span>
            <span className="grow" />
            <GlassSegmented<Filter>
              label={tr("ui.pages_pcCheckup.show")}
              size="sm"
              value={filter}
              onChange={setFilter}
              options={[
                { value: "attention", label: tr("ui.pages_pcCheckup.needsAttention") },
                { value: "all", label: tr("ui.pages_pcCheckup.allChecks") },
              ]}
            />
            <GlassButton kind="primary" disabled={safe.length === 0 || busy} onClick={() => void ask(safe.map((s) => s.repair))}>
              <Wrench size={14} aria-hidden />{" "}{tr("ui.pages_pcCheckup.fixAllSafeItems")}{safe.length})
            </GlassButton>
          </div>
          {dryRun && <p className="mb-4 text-[13px] text-warn">{tr("ui.pages_pcCheckup.dryRunIsOnPc")}</p>}

          {CATEGORIES.map((c) => {
            const all = report.findings.filter((f) => f.category === c.id);
            const shown = sortFindings(filter === "all" ? all : all.filter((f) => f.status === "problem" || f.status === "canImprove"));
            if (all.length === 0 || (filter === "attention" && shown.length === 0 && c.id !== "security")) return null;
            return (
              <Panel key={c.id} title={`${c.letter}. ${c.label}`} className="mb-4">
                {shown.length === 0 ? (
                  <p className="text-[13px] text-t2">{tr("ui.pages_pcCheckup.nothingNeedsAttentionHere")}</p>
                ) : (
                  <ul className="divide-y divide-[var(--line)]">
                    {shown.map((f) => (
                      <FindingRow key={f.id} f={f} repair={repairOf(f, report)} onFix={() => fix(f)} onPage={(p, t) => go(p as PageId, t ?? undefined)} busy={busy} />
                    ))}
                  </ul>
                )}
                {c.id === "security" && (
                  <details className="mt-3 text-[13px]">
                    <summary className="cursor-pointer text-t2 hover:text-t1">{tr("ui.pages_pcCheckup.whichGamesNeedWhat")}</summary>
                    <ul className="mt-2 space-y-1">
                      {GAME_REQUIREMENTS.map((g) => (
                        <li key={g.url}>
                          <a className="underline underline-offset-2 hover:text-t1" href={g.url} target="_blank" rel="noreferrer noopener">
                            {g.text}
                          </a>
                        </li>
                      ))}
                    </ul>
                    <p className="mt-2 text-t2">{tr("ui.pages_pcCheckup.otxNeverChangesFirmwareOr")}</p>
                  </details>
                )}
              </Panel>
            );
          })}
        </>
      )}

      <ConfirmDialog
        open={confirm !== null}
        title={confirm && confirm.repairs.length > 1 ? tr("ui.pages_pcCheckup.fixSafeItems", { length: confirm.repairs.length }) : (confirm?.repairs[0]?.title ?? "")}
        intro={
          confirm
            ? confirm.repairs.length > 1
              ? "Only Safe repairs documented by Microsoft are included. Each one is journaled and can be undone on its own."
              : confirm.repairs[0]!.explain
            : undefined
        }
        changes={confirm?.preview ?? []}
        confirmLabel={dryRun ? tr("ui.pages_pcCheckup.runDry") : confirm && confirm.repairs.length > 1 ? tr("ui.pages_pcCheckup.fixAll") : tr("ui.pages_pcCheckup.fixIt")}
        onConfirm={() => confirm && void apply(confirm.repairs)}
        onCancel={() => setConfirm(null)}
      />

      {keep && (
        <KeepDialog
          keep={keep}
          onDone={async (kept) => {
            const k = keep;
            setKeep(null);
            if (!kept) {
              try {
                await backend.setDisplayRefresh(k.device, k.prev);
              } catch (e) {
                toast({ tone: "error", title: tr("ui.pages_pcCheckup.couldnTSwitchBack"), body: String(e) });
              }
              toast({ tone: "info", title: tr("ui.pages_pcCheckup.backToHz", { prev: k.prev }) });
            } else {
              toast({ tone: "ok", title: tr("ui.pages_pcCheckup.refreshRateSetToHz", { hz: k.hz }), body: tr("ui.pages_pcCheckup.changeItBackAnyTime") });
            }
            await scan(false);
          }}
        />
      )}
    </div>
  );
}

function FindingRow({
  f,
  repair,
  onFix,
  onPage,
  busy,
}: {
  f: Finding;
  repair: Repair | null;
  onFix: () => void;
  onPage: (page: string, tab: string | null) => void;
  busy: boolean;
}) {
  const s = STATUS_VIEW[f.status];
  const needs = f.status === "problem" || f.status === "canImprove";
  return (
    <li className="py-3 first:pt-0 last:pb-0" aria-label={`${f.title}: ${s.label}`}>
      <div className="flex flex-wrap items-center gap-2">
        <GlassBadge tone={s.tone}>{s.label}</GlassBadge>
        <span className="font-medium text-t1">{f.title}</span>
        {f.experimental && (
          <GlassBadge tone="beta" title={tr("ui.pages_pcCheckup.experimentalAShortPassiveMeasurement")}>
            {tr("ui.pages_pcCheckup.experimental")}
          </GlassBadge>
        )}
        <span className="grow" />
        <span className="num text-[13px] text-t1">{f.value}</span>
      </div>
      <p className="mt-1 text-[13px] text-t2">{f.why}</p>
      <div className="mt-2 flex flex-wrap items-center gap-2">
        {needs && f.fix?.kind === "repair" && repair && (
          <>
            <GlassButton size="sm" kind="primary" onClick={onFix} disabled={busy}>
              {repair.id === "refreshRate" ? tr("ui.pages_pcCheckup.switchAndConfirm") : tr("ui.pages_pcCheckup.fix")}
            </GlassButton>
            <GlassBadge tone={repair.risk === "safe" ? "ok" : "warn"}>{repair.risk === "safe" ? tr("ui.pages_pcCheckup.safe") : tr("ui.pages_pcCheckup.moderate")}</GlassBadge>
            {repair.reboot && <GlassBadge tone="neutral">{tr("ui.pages_pcCheckup.restartNeeded")}</GlassBadge>}
          </>
        )}
        {f.fix?.kind === "page" && (
          <GlassButton size="sm" onClick={() => f.fix?.kind === "page" && onPage(f.fix.page, f.fix.tab)}>
            {f.fix.label}
          </GlassButton>
        )}
        {f.source && (
          <a className="inline-flex items-center gap-1 text-[13px] text-t2 underline underline-offset-2 hover:text-t1" href={f.source} target="_blank" rel="noreferrer noopener">
            {tr("ui.pages_pcCheckup.source")}{" "}<ExternalLink size={12} aria-hidden />
          </a>
        )}
      </div>
      {f.fix?.kind === "guided" && (
        <details className="mt-2 text-[13px]">
          <summary className="cursor-pointer text-t2 hover:text-t1">{tr("ui.pages_pcCheckup.howToFixItYourself")}</summary>
          <ol className="mt-2 list-decimal space-y-1 pl-5 text-t1">
            {f.fix.steps.map((st) => (
              <li key={st}>{st}</li>
            ))}
          </ol>
        </details>
      )}
    </li>
  );
}

/** Windows-style "Keep these display settings?" with an automatic revert. */
function KeepDialog({ keep, onDone }: { keep: { prev: number; hz: number; left: number }; onDone: (kept: boolean) => void }) {
  const [left, setLeft] = useState(keep.left);
  const done = useRef(false);
  const finish = (kept: boolean) => {
    if (done.current) return;
    done.current = true;
    onDone(kept);
  };
  useEffect(() => {
    const t = setInterval(() => setLeft((s) => s - 1), 1000);
    return () => clearInterval(t);
  }, []);
  useEffect(() => {
    if (left <= 0) finish(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- finish is stable for this dialog's lifetime
  }, [left]);
  return (
    <GlassModal
      open
      onClose={() => finish(false)}
      title={tr("ui.pages_pcCheckup.keepTheseDisplaySettings")}
      footer={
        <>
          <GlassButton kind="ghost" onClick={() => finish(false)}>
            {tr("ui.pages_pcCheckup.revert")}
          </GlassButton>
          <GlassButton kind="primary" onClick={() => finish(true)}>
            {tr("ui.pages_pcCheckup.keep")}{" "}{keep.hz}{" "}{tr("ui.pages_pcCheckup.hz")}
          </GlassButton>
        </>
      }
    >
      <p role="timer" aria-live="polite">
        {tr("ui.pages_pcCheckup.theDisplayNowRunsAt")}{" "}{keep.hz}{" "}{tr("ui.pages_pcCheckup.hzIfThePictureLooks")}{" "}{keep.prev}{" "}{tr("ui.pages_pcCheckup.hzIn")}{" "}{Math.max(0, left)}{" "}{tr("ui.pages_pcCheckup.seconds")}
      </p>
    </GlassModal>
  );
}
