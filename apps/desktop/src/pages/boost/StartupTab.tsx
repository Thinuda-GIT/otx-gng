/** PC Boost → Startup (MASTER_PROMPT 8.4). Items are turned off and on the way Task Manager
 *  does it, so Task Manager shows the same state. Nothing is deleted or uninstalled. */
import { tr } from "../../i18n";
import "../../i18n/ui/pages_boost_startupTab";
import { ExternalLink, Info } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../../backend";
import type { StartupItem } from "../../backend/generated/StartupItem";
import type { StartupLocation } from "../../backend/generated/StartupLocation";
import { Panel } from "../../components/ui";
import { EmptyState, GlassBadge, GlassButton, GlassModal, GlassToggle, GlassTooltip } from "../../design-system";
import { useSettings } from "../../store/settings";
import { useUi } from "../../store/ui";

const LOCATION: Record<StartupLocation, string> = {
  runUser: tr("ui.pages_boost_startupTab.runKeyYou"),
  run32User: tr("ui.pages_boost_startupTab.runKey32BitYou"),
  runOnceUser: tr("ui.pages_boost_startupTab.runOnceYou"),
  runMachine: tr("ui.pages_boost_startupTab.runKeyAllUsers"),
  run32Machine: tr("ui.pages_boost_startupTab.runKey32BitAll"),
  runOnceMachine: tr("ui.pages_boost_startupTab.runOnceAllUsers"),
  startupFolderUser: tr("ui.pages_boost_startupTab.yourStartupFolder"),
  startupFolderCommon: tr("ui.pages_boost_startupTab.allUsersStartupFolder"),
  task: tr("ui.pages_boost_startupTab.taskSchedulerAtSignIn"),
  service: "Service",
  packaged: tr("ui.pages_boost_startupTab.storeApp"),
};
const PER_USER = new Set<StartupLocation>(["runUser", "run32User", "runOnceUser", "startupFolderUser", "packaged"]);

interface Knowledge {
  name: string;
  publisher?: string;
  desc?: string;
}

const fileName = (p: string | null) => (p ? (p.split(/[\\/]/).pop() ?? p).toLowerCase() : "");

export function StartupTab() {
  const [view, setView] = useState<{ items: StartupItem[]; core: boolean } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [info, setInfo] = useState<StartupItem | null>(null);
  const [kb, setKb] = useState<Record<string, Knowledge>>({});
  const dryRun = useSettings((s) => s.dryRun);
  const toast = useUi((s) => s.toast);
  const logActivity = useUi((s) => s.logActivity);

  const load = () =>
    void backend
      .listStartup()
      .then((v) => {
        setView(v);
        setError(null);
      })
      .catch((e: unknown) => setError(String(e)));
  useEffect(() => {
    load();
    // "What is this?" uses OTX's offline knowledge file, loaded only for this tab.
    void import("../../../../../data/processes.json").then((m) => setKb((m.default as { processes: Record<string, Knowledge> }).processes));
  }, []);

  const groups = useMemo(() => {
    const items = view?.items ?? [];
    const by = (pred: (i: StartupItem) => boolean) =>
      items.filter(pred).sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.display.localeCompare(b.display));
    return {
      apps: by((i) => i.control === "approved" || i.control === "task"),
      services: by((i) => i.control === "delayedStart"),
      viewOnly: by((i) => i.control === "viewOnly"),
    };
  }, [view]);

  const key = (i: StartupItem) => `${i.location}:${i.name}`;
  const canChange = (i: StartupItem) => PER_USER.has(i.location) || view?.core === true;

  const run = async (i: StartupItem, act: () => Promise<{ dryRun: boolean; changes: string[] }>, done: string) => {
    setBusy(key(i));
    try {
      const r = await act();
      if (r.dryRun) toast({ tone: "info", title: dryRun ? tr("ui.pages_boost_startupTab.dryRun") : tr("ui.pages_boost_startupTab.nothingToChange"), body: r.changes.join("\n") });
      else {
        toast({ tone: "ok", title: done, body: tr("ui.pages_boost_startupTab.undoItInHomeWhat") });
        logActivity(done);
      }
      load();
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_boost_startupTab.couldnTChange", { display: i.display }), body: String(e) });
    } finally {
      setBusy(null);
    }
  };

  const toggle = (i: StartupItem, on: boolean) =>
    void run(i, () => backend.setStartup(i.location, i.name, on, dryRun), on ? `${i.display} starts with Windows again` : `${i.display} won't start with Windows`);
  const delay = (i: StartupItem, d: boolean) =>
    void run(i, () => backend.setServiceDelayed(i.name, d, dryRun), d ? `${i.display} starts a little after sign-in` : `${i.display} starts right away again`);

  if (error) return <EmptyState title={tr("ui.pages_boost_startupTab.couldnTReadTheStartup")}>{error}</EmptyState>;
  if (!view) return <div className="h-40 text-t2">{tr("ui.pages_boost_startupTab.readingWhatStartsWithWindows")}</div>;

  const publisher = (i: StartupItem) => i.signer ?? kb[fileName(i.exe)]?.publisher ?? null;

  const row = (i: StartupItem, control: React.ReactNode) => (
    <li key={key(i)} className="flex flex-wrap items-center gap-x-4 gap-y-1 py-2.5" aria-label={i.display}>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className={`truncate font-medium ${i.enabled ? "text-t1" : "text-t2"}`}>{i.display}</span>
          {!i.enabled && i.control !== "delayedStart" && <GlassBadge tone="neutral">{tr("ui.pages_boost_startupTab.off")}</GlassBadge>}
          {i.delayed && <GlassBadge tone="info">{tr("ui.pages_boost_startupTab.delayedStart")}</GlassBadge>}
        </div>
        <div className="truncate text-[12px] text-t2">
          {publisher(i) ?? tr("ui.pages_boost_startupTab.publisherUnknown")} · {LOCATION[i.location]}
        </div>
      </div>
      <span className="w-28 whitespace-nowrap text-[12px] text-t2" title={tr("ui.pages_boost_startupTab.shownOnlyAfterOtxMeasured")}>
        {tr("ui.pages_boost_startupTab.impactUnknown")}
      </span>
      <GlassButton size="sm" kind="ghost" icon={<Info size={14} />} onClick={() => setInfo(i)}>
        {tr("ui.pages_boost_startupTab.whatIsThis")}<span className="sr-only"> ({i.display})</span>
      </GlassButton>
      {control}
    </li>
  );

  return (
    <div className="space-y-5">
      <p className="text-[13px] text-t2">
        {tr("ui.pages_boost_startupTab.turningAnItemOffWorks")}
      </p>
      {!view.core && (
        <p className="text-[13px] text-warn" role="note">
          {tr("ui.pages_boost_startupTab.theOtxGngCoreService")}
        </p>
      )}
      {dryRun && <p className="text-[13px] text-warn">{tr("ui.pages_boost_startupTab.dryRunIsOnChanges")}</p>}

      <Panel title={tr("ui.pages_boost_startupTab.appsThatStartWhenYou", { length: groups.apps.length })}>
        {groups.apps.length === 0 ? (
          <p className="text-t2">{tr("ui.pages_boost_startupTab.nothingStartsWithWindows")}</p>
        ) : (
          <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_boost_startupTab.startupApps")}>
            {groups.apps.map((i) =>
              row(
                i,
                <GlassToggle label={tr("ui.pages_boost_startupTab.startsWithWindows", { display: i.display })} checked={i.enabled} loading={busy === key(i)} disabled={!canChange(i) || busy !== null} onChange={(v) => toggle(i, v)} />,
              ),
            )}
          </ul>
        )}
      </Panel>

      <Panel
        title={tr("ui.pages_boost_startupTab.servicesThatStartAutomatically", { length: groups.services.length })}
        right={<GlassTooltip text={tr("ui.pages_boost_startupTab.thirdPartyServicesOnlyThey")} />}
      >
        {groups.services.length === 0 ? (
          <p className="text-t2">{tr("ui.pages_boost_startupTab.noThirdPartyServicesStart")}</p>
        ) : (
          <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_boost_startupTab.automaticServices")}>
            {groups.services.map((i) =>
              row(
                i,
                <label className="flex items-center gap-2 text-[13px] text-t2">
                  {tr("ui.pages_boost_startupTab.delay")}
                  <GlassToggle label={tr("ui.pages_boost_startupTab.delay2", { display: i.display })} checked={i.delayed === true} loading={busy === key(i)} disabled={!view.core || busy !== null} onChange={(v) => delay(i, v)} />
                </label>,
              ),
            )}
          </ul>
        )}
      </Panel>

      {groups.viewOnly.length > 0 && (
        <Panel title={tr("ui.pages_boost_startupTab.viewOnly")} right={<GlassTooltip text={tr("ui.pages_boost_startupTab.runOnceEntriesRunA")} />}>
          <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_boost_startupTab.viewOnlyStartupItems")}>
            {groups.viewOnly.map((i) => row(i, <span className="w-[52px] text-right text-[12px] text-t2">{i.enabled ? tr("ui.pages_boost_startupTab.on") : tr("ui.pages_boost_startupTab.off")}</span>))}
          </ul>
          <p className="mt-3 text-[13px] text-t2">{tr("ui.pages_boost_startupTab.storeAppsOpenSettingsApps")}</p>
        </Panel>
      )}

      <GlassModal open={info !== null} onClose={() => setInfo(null)} title={info?.display ?? ""} footer={<GlassButton onClick={() => setInfo(null)}>{tr("ui.pages_boost_startupTab.close")}</GlassButton>}>
        {info && (
          <div className="space-y-3 text-[13px]">
            <p className="text-t1">{kb[fileName(info.exe)]?.desc ?? tr("ui.pages_boost_startupTab.notInOtxGngS")}</p>
            <dl className="grid grid-cols-[110px_1fr] gap-x-3 gap-y-1.5">
              <dt className="text-t2">{tr("ui.pages_boost_startupTab.publisher")}</dt>
              <dd className="text-t1">{info.signer ? tr("ui.pages_boost_startupTab.signed", { signer: info.signer }) : (publisher(info) ?? tr("ui.pages_boost_startupTab.unknownNoSignatureFound"))}</dd>
              <dt className="text-t2">{tr("ui.pages_boost_startupTab.startsFrom")}</dt>
              <dd className="text-t1">{LOCATION[info.location]}</dd>
              <dt className="text-t2">{tr("ui.pages_boost_startupTab.command")}</dt>
              <dd className="num break-all text-t1">{info.command || "—"}</dd>
            </dl>
            {info.exe && (
              <a className="inline-flex items-center gap-1 text-t2 underline underline-offset-2 hover:text-t1" href={`https://www.bing.com/search?q=${encodeURIComponent(fileName(info.exe))}`} target="_blank" rel="noreferrer noopener">
                {tr("ui.pages_boost_startupTab.searchTheWebFor")}{" "}{fileName(info.exe)} <ExternalLink size={12} aria-hidden />
              </a>
            )}
          </div>
        )}
      </GlassModal>
    </div>
  );
}
