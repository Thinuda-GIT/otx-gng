/** PC Boost → Startup (MASTER_PROMPT 8.4). Items are turned off and on the way Task Manager
 *  does it, so Task Manager shows the same state. Nothing is deleted or uninstalled. */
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
  runUser: "Run key (you)",
  run32User: "Run key, 32-bit (you)",
  runOnceUser: "Run once (you)",
  runMachine: "Run key (all users)",
  run32Machine: "Run key, 32-bit (all users)",
  runOnceMachine: "Run once (all users)",
  startupFolderUser: "Your Startup folder",
  startupFolderCommon: "All users' Startup folder",
  task: "Task Scheduler (at sign-in)",
  service: "Service",
  packaged: "Store app",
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
      if (r.dryRun) toast({ tone: "info", title: dryRun ? "Dry run" : "Nothing to change", body: r.changes.join("\n") });
      else {
        toast({ tone: "ok", title: done, body: "Undo it in Home → What OTX.GNG changed. It stays as you set it if you uninstall OTX." });
        logActivity(done);
      }
      load();
    } catch (e) {
      toast({ tone: "error", title: `Couldn't change ${i.display}`, body: String(e) });
    } finally {
      setBusy(null);
    }
  };

  const toggle = (i: StartupItem, on: boolean) =>
    void run(i, () => backend.setStartup(i.location, i.name, on, dryRun), on ? `${i.display} starts with Windows again` : `${i.display} won't start with Windows`);
  const delay = (i: StartupItem, d: boolean) =>
    void run(i, () => backend.setServiceDelayed(i.name, d, dryRun), d ? `${i.display} starts a little after sign-in` : `${i.display} starts right away again`);

  if (error) return <EmptyState title="Couldn't read the startup list">{error}</EmptyState>;
  if (!view) return <div className="h-40 text-t2">Reading what starts with Windows…</div>;

  const publisher = (i: StartupItem) => i.signer ?? kb[fileName(i.exe)]?.publisher ?? null;

  const row = (i: StartupItem, control: React.ReactNode) => (
    <li key={key(i)} className="flex flex-wrap items-center gap-x-4 gap-y-1 py-2.5" aria-label={i.display}>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className={`truncate font-medium ${i.enabled ? "text-t1" : "text-t2"}`}>{i.display}</span>
          {!i.enabled && i.control !== "delayedStart" && <GlassBadge tone="neutral">Off</GlassBadge>}
          {i.delayed && <GlassBadge tone="info">Delayed start</GlassBadge>}
        </div>
        <div className="truncate text-[12px] text-t2">
          {publisher(i) ?? "Publisher unknown"} · {LOCATION[i.location]}
        </div>
      </div>
      <span className="w-28 whitespace-nowrap text-[12px] text-t2" title="Shown only after OTX measured this item's CPU and disk use after sign-in.">
        Impact: unknown
      </span>
      <GlassButton size="sm" kind="ghost" icon={<Info size={14} />} onClick={() => setInfo(i)}>
        What is this?<span className="sr-only"> ({i.display})</span>
      </GlassButton>
      {control}
    </li>
  );

  return (
    <div className="space-y-5">
      <p className="text-[13px] text-t2">
        Turning an item off works like Task Manager's Startup apps: the program stays installed and still works when you open it; it just doesn't start by
        itself. For Run-key and Startup-folder items, Task Manager and Settings show the same state; sign-in tasks show as Disabled in Task Scheduler. Anti-cheat
        and security software is listed but never changed.
      </p>
      {!view.core && (
        <p className="text-[13px] text-warn" role="note">
          The OTX.GNG Core service isn't running: items for all users are shown but can't be changed. Your own items can.
        </p>
      )}
      {dryRun && <p className="text-[13px] text-warn">Dry run is on: changes only report what they would do.</p>}

      <Panel title={`Apps that start when you sign in (${groups.apps.length})`}>
        {groups.apps.length === 0 ? (
          <p className="text-t2">Nothing starts with Windows.</p>
        ) : (
          <ul className="divide-y divide-white/[0.06]" aria-label="Startup apps">
            {groups.apps.map((i) =>
              row(
                i,
                <GlassToggle label={`${i.display} starts with Windows`} checked={i.enabled} loading={busy === key(i)} disabled={!canChange(i) || busy !== null} onChange={(v) => toggle(i, v)} />,
              ),
            )}
          </ul>
        )}
      </Panel>

      <Panel
        title={`Services that start automatically (${groups.services.length})`}
        right={<GlassTooltip text="Third-party services only. They can't be turned off here; a delayed start lets Windows and your apps start first. Windows' own services are never listed." />}
      >
        {groups.services.length === 0 ? (
          <p className="text-t2">No third-party services start automatically.</p>
        ) : (
          <ul className="divide-y divide-white/[0.06]" aria-label="Automatic services">
            {groups.services.map((i) =>
              row(
                i,
                <label className="flex items-center gap-2 text-[13px] text-t2">
                  Delay
                  <GlassToggle label={`Delay ${i.display}`} checked={i.delayed === true} loading={busy === key(i)} disabled={!view.core || busy !== null} onChange={(v) => delay(i, v)} />
                </label>,
              ),
            )}
          </ul>
        )}
      </Panel>

      {groups.viewOnly.length > 0 && (
        <Panel title="View only" right={<GlassTooltip text="Run-once entries run a single time and remove themselves. Store apps' startup is changed in Settings → Apps → Startup." />}>
          <ul className="divide-y divide-white/[0.06]" aria-label="View-only startup items">
            {groups.viewOnly.map((i) => row(i, <span className="w-[52px] text-right text-[12px] text-t2">{i.enabled ? "On" : "Off"}</span>))}
          </ul>
          <p className="mt-3 text-[13px] text-t2">Store apps: open Settings → Apps → Startup to turn them off.</p>
        </Panel>
      )}

      <GlassModal open={info !== null} onClose={() => setInfo(null)} title={info?.display ?? ""} footer={<GlassButton onClick={() => setInfo(null)}>Close</GlassButton>}>
        {info && (
          <div className="space-y-3 text-[13px]">
            <p className="text-t1">{kb[fileName(info.exe)]?.desc ?? "Not in OTX.GNG's offline knowledge file. Check the publisher and the path before turning it off."}</p>
            <dl className="grid grid-cols-[110px_1fr] gap-x-3 gap-y-1.5">
              <dt className="text-t2">Publisher</dt>
              <dd className="text-t1">{info.signer ? `${info.signer} (signed)` : (publisher(info) ?? "Unknown (no signature found)")}</dd>
              <dt className="text-t2">Starts from</dt>
              <dd className="text-t1">{LOCATION[info.location]}</dd>
              <dt className="text-t2">Command</dt>
              <dd className="num break-all text-t1">{info.command || "—"}</dd>
            </dl>
            {info.exe && (
              <a className="inline-flex items-center gap-1 text-t2 underline underline-offset-2 hover:text-t1" href={`https://www.bing.com/search?q=${encodeURIComponent(fileName(info.exe))}`} target="_blank" rel="noreferrer noopener">
                Search the web for {fileName(info.exe)} <ExternalLink size={12} aria-hidden />
              </a>
            )}
          </div>
        )}
      </GlassModal>
    </div>
  );
}
