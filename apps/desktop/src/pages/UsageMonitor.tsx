import { tr } from "../i18n";
import "../i18n/ui/pages_usageMonitor";
import { Ban, Feather, Flame, Leaf, Lock, ShieldAlert, ShieldCheck, ShieldQuestion, Stethoscope, Timer } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend, hasRealSystemInfo } from "../backend";
import type { ActionResult, ProcessCategory, ProcessDetails, ProcessGroup } from "../backend/types";
import { PageHeader, Panel, Stat } from "../components/ui";
import { Glass, GlassBadge, GlassButton, GlassModal, GlassSegmented, GlassTable, LiveChart, type Column } from "../design-system";
import { analyzeBottleneck, liveWindow } from "../lib/bottleneck";
import type { Verdict } from "../backend/generated/Verdict";
import { VerdictCard } from "../components/VerdictCard";
import { SensorsPanel } from "../components/SensorsPanel";
import { formatGB, formatMB, formatRate } from "../lib/format";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const CAT_TONE: Record<ProcessCategory, "ok" | "info" | "violet" | "neutral" | "warn" | "danger"> = {
  game: "ok",
  launcher: "info",
  browser: "violet",
  voice: "info",
  system: "neutral",
  background: "neutral",
  unknown: "warn",
};

const PRIORITY_LABEL: Record<string, string> = { idle: tr("ui.pages_usageMonitor.low"), belowNormal: tr("ui.pages_usageMonitor.belowNormal"), normal: tr("ui.pages_usageMonitor.normal"), aboveNormal: tr("ui.pages_usageMonitor.aboveNormal"), high: tr("ui.pages_usageMonitor.high") };

type ChartTab = "cpu" | "gpu" | "ram" | "disk" | "net";

export function UsageMonitor() {
  const history = useLive((s) => s.history);
  const latest = useLive((s) => s.latest);
  const paused = useLive((s) => s.paused);
  const core = useLive((s) => s.core);
  const hwMon = useSettings((s) => s.hardwareMonitoring);
  const dryRun = useSettings((s) => s.dryRun);
  const go = useUi((s) => s.go);
  const toast = useUi((s) => s.toast);
  const logActivity = useUi((s) => s.logActivity);
  const [procs, setProcs] = useState<ProcessGroup[]>([]);
  const [sel, setSel] = useState<string | null>(null);
  const [details, setDetails] = useState<ProcessDetails | null>(null);
  const [chart, setChart] = useState<ChartTab>("cpu");
  const [confirmEnd, setConfirmEnd] = useState<ProcessGroup | null>(null);
  const [verdict, setVerdict] = useState<Verdict | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (paused) return;
    let alive = true;
    const load = () =>
      void backend
        .getProcesses()
        .then((p) => alive && setProcs(p))
        .catch(() => undefined);
    load();
    const h = setInterval(load, 2000);
    return () => {
      alive = false;
      clearInterval(h);
    };
  }, [paused]);

  const selected = procs.find((p) => p.id === sel) ?? null;
  useEffect(() => {
    setDetails(null);
    if (!selected) return;
    let alive = true;
    void backend.getProcessDetails(selected).then((d) => alive && setDetails(d));
    return () => {
      alive = false;
    };
    // Details depend on the selected app, not on every refresh of its numbers.
    // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed on the selection id on purpose
  }, [sel]);

  const last = (f: (m: (typeof history)[number]) => number) => history.map(f);
  const coreReady = !hasRealSystemInfo || core?.link === "connected";

  const columns = useMemo<Column<ProcessGroup>[]>(
    () => [
      {
        key: "name",
        header: tr("ui.pages_usageMonitor.app"),
        width: "minmax(200px,2.2fr)",
        sortValue: (p) => p.name.toLowerCase(),
        render: (p) => (
          <span className="flex items-center gap-2">
            {p.protected && <Lock size={13} className="shrink-0 text-t2" aria-label={tr("ui.pages_usageMonitor.protected")} />}
            <span className="truncate text-t1">{p.name}</span>
            {p.processes.length > 1 && <span className="num text-[12px] text-t2">×{p.processes.length}</span>}
            {p.hog && (
              <span title={tr("ui.pages_usageMonitor.resourceHogHighCpuMemory")}>
                <Flame size={14} className="text-warn" aria-label={tr("ui.pages_usageMonitor.resourceHog")} />
              </span>
            )}
          </span>
        ),
      },
      { key: "cat", header: tr("ui.pages_usageMonitor.category"), width: "110px", sortValue: (p) => p.category, render: (p) => <GlassBadge tone={CAT_TONE[p.category]}>{p.category}</GlassBadge> },
      { key: "cpu", header: "CPU", width: "70px", align: "right", sortValue: (p) => p.cpu, render: (p) => `${p.cpu.toFixed(1)}%` },
      { key: "gpu", header: "GPU", width: "120px", align: "right", sortValue: (p) => p.gpu, render: (p) => (p.gpu > 0.05 ? `${p.gpu.toFixed(1)}% ${p.gpuEngine ?? ""}` : "-") },
      { key: "mem", header: tr("ui.pages_usageMonitor.memory"), width: "90px", align: "right", sortValue: (p) => p.memoryMb, render: (p) => formatMB(p.memoryMb) },
      { key: "io", header: "I/O", width: "100px", align: "right", sortValue: (p) => p.ioReadKbs + p.ioWriteKbs, render: (p) => `${((p.ioReadKbs + p.ioWriteKbs) / 1024).toFixed(1)} MB/s` },
      { key: "prio", header: tr("ui.pages_usageMonitor.priority2"), width: "110px", sortValue: (p) => p.priority ?? "", render: (p) => <span className="text-t2">{p.priority ? PRIORITY_LABEL[p.priority] : "-"}</span> },
    ],
    [],
  );

  const act = async (fn: () => Promise<ActionResult>) => {
    setBusy(true);
    try {
      const r = await fn();
      toast({
        tone: "ok",
        title: r.dryRun ? tr("ui.pages_usageMonitor.dryRunNothingChanged") : r.changes[0] ?? tr("ui.pages_usageMonitor.done"),
        body: r.dryRun ? r.changes.join("; ") : r.changes.length > 1 ? tr("ui.pages_usageMonitor.processesChangedUndoneFromHome", { length: r.changes.length }) : tr("ui.pages_usageMonitor.undoneFromHomeOrAutomatically"),
      });
      if (!r.dryRun) logActivity(r.changes[0] ?? tr("ui.pages_usageMonitor.processChanged"));
      setProcs(await backend.getProcesses());
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_usageMonitor.notChanged"), body: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const [windowSeconds, setWindowSeconds] = useState(0);
  const runAnalyzer = () => {
    const w = liveWindow(history, 30);
    setWindowSeconds(w.samples.length);
    setVerdict(analyzeBottleneck(w));
  };

  const mbs = (v: number | null) => (v === null ? "-" : `${v.toFixed(1)} MB/s`);

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_usageMonitor.usageMonitor")}
        subtitle={tr("ui.pages_usageMonitor.whatEveryAppIsUsing")}
        tier={0}
        actions={
          <>
            <GlassButton icon={<Stethoscope size={16} />} kind="primary" onClick={runAnalyzer}>
              {tr("ui.pages_usageMonitor.bottleneckAnalyzer")}
            </GlassButton>
            <GlassButton icon={<Timer size={16} />} onClick={() => go("benchmark")}>
              {tr("ui.pages_usageMonitor.benchmarkLab")}
            </GlassButton>
          </>
        }
      />

      <Glass className="mb-5 p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <GlassSegmented<ChartTab>
            role="tabs"
            size="sm"
            label={tr("ui.pages_usageMonitor.chart")}
            value={chart}
            onChange={setChart}
            options={[
              { value: "cpu", label: "CPU" },
              { value: "gpu", label: "GPU", disabled: latest ? !latest.gpuAvailable : false },
              { value: "ram", label: "RAM" },
              { value: "disk", label: tr("ui.pages_usageMonitor.disk") },
              { value: "net", label: tr("ui.pages_usageMonitor.network") },
            ]}
          />
          {latest && (
            <div className="flex flex-wrap gap-6">
              {chart === "cpu" && <Stat label={tr("ui.pages_usageMonitor.total")} value={`${latest.cpu.toFixed(0)}%`} />}
              {chart === "gpu" && (
                <>
                  <Stat label="3D" value={`${latest.gpu.d3.toFixed(0)}%`} color="var(--accent-violet)" />
                  <Stat label={tr("ui.pages_usageMonitor.compute")} value={`${latest.gpu.compute.toFixed(0)}%`} />
                  <Stat label={tr("ui.pages_usageMonitor.copy")} value={`${latest.gpu.copy.toFixed(0)}%`} />
                  <Stat label={tr("ui.pages_usageMonitor.videoDecode")} value={`${latest.gpu.videoDecode.toFixed(0)}%`} />
                </>
              )}
              {chart === "ram" && (
                <>
                  <Stat label={tr("ui.pages_usageMonitor.inUse")} value={formatGB(latest.ram.usedMB)} />
                  <Stat label={tr("ui.pages_usageMonitor.available")} value={formatGB(latest.ram.availableMB)} color="var(--accent-green)" />
                  <Stat label={tr("ui.pages_usageMonitor.commit")} value={`${formatGB(latest.ram.commitMB)} / ${formatGB(latest.ram.commitLimitMB)}`} />
                  <Stat label={tr("ui.pages_usageMonitor.standby")} value={latest.ram.standbyMB === null ? "-" : formatGB(latest.ram.standbyMB)} />
                </>
              )}
              {chart === "disk" && (
                <>
                  <Stat label={tr("ui.pages_usageMonitor.read")} value={mbs(latest.disk.readMBs)} />
                  <Stat label={tr("ui.pages_usageMonitor.write")} value={mbs(latest.disk.writeMBs)} />
                  <Stat label={tr("ui.pages_usageMonitor.active")} value={latest.disk.activePct === null ? "-" : `${latest.disk.activePct.toFixed(0)}%`} />
                </>
              )}
              {chart === "net" && (
                <>
                  <Stat label={tr("ui.pages_usageMonitor.down")} value={formatRate(latest.net.downKbps)} color="var(--accent-cyan)" />
                  <Stat label={tr("ui.pages_usageMonitor.up")} value={formatRate(latest.net.upKbps)} />
                </>
              )}
            </div>
          )}
        </div>
        {chart === "cpu" && (
          <>
            <LiveChart ariaLabel={tr("ui.pages_usageMonitor.cpuUsageOverTime")} max={100} height={140} series={[{ values: last((m) => m.cpu), color: "30 242 160", fill: true }]} />
            {latest && (
              <div className="mt-4 grid gap-1.5" style={{ gridTemplateColumns: `repeat(${Math.min(32, latest.perCore.length)}, minmax(0,1fr))` }} aria-label={tr("ui.pages_usageMonitor.perCoreLoad")}>
                {latest.perCore.map((v, i) => (
                  <div key={i} className="flex flex-col items-center gap-1">
                    <div className="relative h-14 w-full overflow-hidden rounded-[6px] bg-white/[0.07]">
                      <div className="absolute inset-x-0 bottom-0 rounded-[6px]" style={{ height: `${v}%`, background: v > 90 ? "var(--accent-red)" : "linear-gradient(0deg,var(--accent-green),var(--accent-cyan))", transition: "height .4s" }} />
                    </div>
                    <span className="num text-[11px] text-t2">{i}</span>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
        {chart === "gpu" && (
          <LiveChart
            ariaLabel={tr("ui.pages_usageMonitor.gpuEngineUsageOverTime")}
            max={100}
            height={180}
            series={[
              { values: last((m) => m.gpu.d3), color: "139 108 255", fill: true },
              { values: last((m) => m.gpu.copy), color: "45 226 255" },
              { values: last((m) => m.gpu.videoDecode), color: "255 176 32" },
            ]}
          />
        )}
        {chart === "ram" && (
          <LiveChart
            ariaLabel={tr("ui.pages_usageMonitor.memoryOverTime")}
            height={180}
            series={[
              { values: last((m) => m.ram.usedMB), color: "30 242 160", fill: true },
              { values: last((m) => m.ram.standbyMB ?? 0), color: "45 226 255" },
            ]}
          />
        )}
        {chart === "disk" && (
          <LiveChart
            ariaLabel={tr("ui.pages_usageMonitor.diskThroughputOverTime")}
            height={180}
            series={[
              { values: last((m) => m.disk.readMBs ?? 0), color: "45 226 255", fill: true },
              { values: last((m) => m.disk.writeMBs ?? 0), color: "255 61 90" },
            ]}
          />
        )}
        {chart === "net" && (
          <LiveChart
            ariaLabel={tr("ui.pages_usageMonitor.networkThroughputOverTime")}
            height={180}
            series={[
              { values: last((m) => m.net.downKbps), color: "45 226 255", fill: true },
              { values: last((m) => m.net.upKbps), color: "139 108 255" },
            ]}
          />
        )}
        <div className="mt-3 space-y-1 text-[13px] text-t2">
          {latest?.notes.map((n) => (
            <p key={n}>{n}</p>
          ))}
          {!hwMon && <p>{tr("ui.pages_usageMonitor.temperaturesClocksAndFansAppear")}</p>}
          <p>{tr("ui.pages_usageMonitor.perAppNetworkTrafficIs")}</p>
        </div>
      </Glass>

      {hwMon && (
        <div className="mb-5">
          <SensorsPanel active={hwMon && !paused} />
        </div>
      )}

      <div className="grid grid-cols-1 gap-5 2xl:grid-cols-[1fr_400px]">
        <Glass className="overflow-hidden">
          <GlassTable
            label={tr("ui.pages_usageMonitor.appsGroupedByExecutable")}
            rows={procs}
            columns={columns}
            rowKey={(p) => p.id}
            height={480}
            selectedKey={sel}
            onSelect={(p) => setSel(p.id)}
            initialSort={{ key: "cpu", dir: "desc" }}
          />
        </Glass>

        <Panel title={tr("ui.pages_usageMonitor.whatIsThisProcess")}>
          {!selected ? (
            <p className="text-t2">{tr("ui.pages_usageMonitor.selectAnAppInThe")}</p>
          ) : (
            <div className="space-y-4">
              <div>
                <div className="font-head text-2xl font-bold">{selected.name}</div>
                <div className="num break-all text-[12px] text-t2">{selected.path ?? selected.exe}</div>
              </div>
              <div className="flex flex-wrap gap-1.5">
                <SignatureBadge details={details} />
                {details?.startup && <GlassBadge tone="info">{tr("ui.pages_usageMonitor.startsWithWindows")}</GlassBadge>}
                {selected.protected && (
                  <GlassBadge tone="neutral">
                    <Lock size={12} aria-hidden />{" "}{tr("ui.pages_usageMonitor.protected")}
                  </GlassBadge>
                )}
                <GlassBadge tone={selected.safeToClose === "yes" ? "ok" : selected.safeToClose === "no" ? "danger" : "warn"}>
                  {selected.safeToClose === "yes" ? tr("ui.pages_usageMonitor.safeToClose") : selected.safeToClose === "no" ? tr("ui.pages_usageMonitor.doNotClose") : tr("ui.pages_usageMonitor.closeWithCare")}
                </GlassBadge>
              </div>
              <p className="text-t1">{selected.description ?? tr("ui.pages_usageMonitor.notInOtxGngS")}</p>
              <div className="grid grid-cols-3 gap-3 text-sm">
                <Stat label={tr("ui.pages_usageMonitor.memory")} value={formatMB(selected.memoryMb)} sub={tr("ui.pages_usageMonitor.privateWorkingSet")} />
                <Stat label={tr("ui.pages_usageMonitor.workingSet")} value={formatMB(selected.workingSetMb)} />
                <Stat label={tr("ui.pages_usageMonitor.commit")} value={formatMB(selected.commitMb)} />
              </div>
              <div className="text-[13px] text-t2">
                {selected.processes.length} process{selected.processes.length > 1 ? "es" : ""}{" "}{tr("ui.pages_usageMonitor.priority")}{" "}<span className="text-t1">{selected.priority ? PRIORITY_LABEL[selected.priority] : "unknown"}</span>
                {selected.sessionId === 0 && tr("ui.pages_usageMonitor.windowsService")}
              </div>
              {selected.protected || selected.sessionId === 0 ? (
                <p className="text-[13px] text-t2">{selected.protected ? tr("ui.pages_usageMonitor.protectedProcessesCanBeViewed") : tr("ui.pages_usageMonitor.windowsServicesAreManagedFrom")}</p>
              ) : !coreReady ? (
                <p className="text-[13px] text-warn">{tr("ui.pages_usageMonitor.changingProcessesNeedsTheOtx")}</p>
              ) : (
                <>
                  <div className="flex flex-wrap gap-2">
                    <GlassButton size="sm" icon={<Feather size={14} />} loading={busy} disabled={selected.category === "game"} onClick={() => void act(() => backend.setPriority(selected, "belowNormal", dryRun))}>
                      {tr("ui.pages_usageMonitor.lowerPriority")}
                    </GlassButton>
                    <GlassButton size="sm" icon={<Leaf size={14} />} loading={busy} disabled={selected.category === "game"} onClick={() => void act(() => backend.setEfficiencyMode(selected, true, dryRun))}>
                      {tr("ui.pages_usageMonitor.efficiencyMode")}
                    </GlassButton>
                    <GlassButton size="sm" kind="destructive" icon={<Ban size={14} />} disabled={busy || selected.safeToClose === "no"} onClick={() => setConfirmEnd(selected)}>
                      {tr("ui.pages_usageMonitor.endTask")}
                    </GlassButton>
                  </div>
                  {dryRun && <p className="text-[13px] text-warn">{tr("ui.pages_usageMonitor.dryRunIsOnPc")}</p>}
                </>
              )}
              <a
                className="inline-block text-[13px] text-t2 underline underline-offset-2 hover:text-t1"
                href={`https://www.bing.com/search?q=${encodeURIComponent(selected.exe)}`}
                target="_blank"
                rel="noreferrer noopener"
              >
                {tr("ui.pages_usageMonitor.lookUp")}{selected.exe}{tr("ui.pages_usageMonitor.onlineOpensYourBrowserOnly")}
              </a>
            </div>
          )}
        </Panel>
      </div>

      <GlassModal
        open={confirmEnd !== null}
        onClose={() => setConfirmEnd(null)}
        title={tr("ui.pages_usageMonitor.end", { name: confirmEnd?.name ?? "" })}
        footer={
          <>
            <GlassButton onClick={() => setConfirmEnd(null)}>{tr("ui.pages_usageMonitor.cancel")}</GlassButton>
            <GlassButton
              kind="destructive"
              onClick={() => {
                const p = confirmEnd!;
                setConfirmEnd(null);
                setSel(null);
                void act(() => backend.endTask(p, dryRun));
              }}
            >
              {tr("ui.pages_usageMonitor.endTask")}
            </GlassButton>
          </>
        }
      >
        {tr("ui.pages_usageMonitor.unsavedWorkIn")}{" "}{confirmEnd?.name}{" "}{tr("ui.pages_usageMonitor.willBeLostThisCloses")}{" "}{confirmEnd?.processes.length} process{confirmEnd && confirmEnd.processes.length > 1 ? "es" : ""}{" "}{tr("ui.pages_usageMonitor.andCannotBeUndone")}
      </GlassModal>

      <GlassModal open={verdict !== null} onClose={() => setVerdict(null)} title={tr("ui.pages_usageMonitor.bottleneckAnalyzer")} width={640}>
        <p className="mb-4 text-[13px]">
          {tr("ui.pages_usageMonitor.basedOnTheLast")}{" "}{windowSeconds}{" "}{tr("ui.pages_usageMonitor.secondsOfMeasuredDataRules")}
        </p>
        {verdict && <VerdictCard verdict={verdict} />}
      </GlassModal>
    </div>
  );
}

function SignatureBadge({ details }: { details: ProcessDetails | null }) {
  if (!details) return <GlassBadge tone="neutral">{tr("ui.pages_usageMonitor.checkingSignature")}</GlassBadge>;
  switch (details.signature) {
    case "valid":
      return (
        <GlassBadge tone="ok">
          <ShieldCheck size={12} aria-hidden /> {details.signer ?? tr("ui.pages_usageMonitor.signed")}
        </GlassBadge>
      );
    case "invalid":
      return (
        <GlassBadge tone="danger">
          <ShieldAlert size={12} aria-hidden />{" "}{tr("ui.pages_usageMonitor.signatureNotTrusted")}
        </GlassBadge>
      );
    case "noEmbedded":
      return (
        <span title={tr("ui.pages_usageMonitor.windowsOwnFilesAreUsually")}>
          <GlassBadge tone="neutral">
            <ShieldQuestion size={12} aria-hidden />{" "}{tr("ui.pages_usageMonitor.noEmbeddedSignature")}
          </GlassBadge>
        </span>
      );
    default:
      return <GlassBadge tone="neutral">{tr("ui.pages_usageMonitor.signatureUnknown")}</GlassBadge>;
  }
}
