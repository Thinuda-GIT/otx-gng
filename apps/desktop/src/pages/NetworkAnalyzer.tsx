import { Activity, CheckCircle2, Info, Wrench } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../backend";
import type { Connection, TrafficApp, TuneFinding } from "../backend/types";
import { PageHeader, Panel, Stat } from "../components/ui";
import { Glass, GlassBadge, GlassButton, GlassSegmented, GlassTable, Sparkline, type Column } from "../design-system";
import { formatRate } from "../lib/format";
import { useLive } from "../store/live";
import { useUi } from "../store/ui";
import { BackgroundNet } from "./network/BackgroundNet";
import { DbIpCredit } from "./settings/NetworkNames";
import { BufferbloatWizard } from "./network/BufferbloatWizard";
import { WifiDoctor } from "./network/WifiDoctor";

type Tab =
  "live" | "connections" | "quality" | "wifi" | "background" | "tuneup";

const PURPOSE: Record<TrafficApp["purpose"], { label: string; tone: "ok" | "info" | "warn" | "violet" | "neutral" | "danger" }> = {
  game: { label: "Game traffic", tone: "ok" },
  launcher: { label: "Launcher", tone: "info" },
  update: { label: "Update / download", tone: "warn" },
  "cloud-sync": { label: "Cloud sync", tone: "warn" },
  streaming: { label: "Streaming", tone: "violet" },
  browser: { label: "Browser", tone: "violet" },
  telemetry: { label: "Telemetry", tone: "neutral" },
  voice: { label: "Voice chat", tone: "info" },
  system: { label: "System", tone: "neutral" },
  unknown: { label: "Unknown", tone: "danger" },
};

export function NetworkAnalyzer() {
  const tab = (useUi((s) => s.subTab.network) as Tab | undefined) ?? "live";
  const setSubTab = useUi((s) => s.setSubTab);
  return (
    <div>
      <PageHeader title="Network Analyzer" subtitle="See which app uses your connection and for what, test its quality, and fix what can be fixed on this PC." tier={0} />
      <div className="mb-6">
        <GlassSegmented<Tab>
          role="tabs"
          label="Network Analyzer sections"
          value={tab}
          onChange={(v) => setSubTab("network", v)}
          options={[
            { value: "live", label: "Live Traffic" },
            { value: "connections", label: "Connections" },
            { value: "quality", label: "Bufferbloat" },
            { value: "wifi", label: "Wi-Fi Doctor" },
            { value: "background", label: "Background" },
            { value: "tuneup", label: "Tune-up" },
          ]}
        />
      </div>
      {tab === "live" && <LiveTraffic />}
      {tab === "connections" && <Connections />}
      {tab === "quality" && <BufferbloatWizard />}
      {tab === "wifi" && <WifiDoctor />}
      {tab === "background" && <BackgroundNet />}
      {tab === "tuneup" && <TuneUp />}
    </div>
  );
}

function LiveTraffic() {
  const [apps, setApps] = useState<TrafficApp[]>([]);
  const [error, setError] = useState<string | null>(null);
  const paused = useLive((s) => s.paused);
  const latest = useLive((s) => s.latest);
  useEffect(() => {
    if (paused) return;
    const load = () =>
      void backend
        .getTraffic()
        .then((a) => {
          setApps(a);
          setError(null);
        })
        .catch((e: unknown) => setError(String(e)));
    load();
    const h = setInterval(load, 1000);
    return () => clearInterval(h);
  }, [paused]);
  const [link, setLink] = useState<{ value: string; sub?: string } | null>(
    null,
  );
  useEffect(() => {
    void backend
      .getWifi()
      .then((w) =>
        setLink(
          w.connected
            ? {
                value: "Wi-Fi",
                sub: [
                  w.rxMbps !== null ? `${w.rxMbps.toFixed(0)} Mbps link` : null,
                  w.band ? `${w.band} GHz` : null,
                ]
                  .filter(Boolean)
                  .join(", "),
              }
            : { value: "Not on Wi-Fi", sub: "Ethernet or another adapter" },
        ),
      )
      .catch(() => setLink(null));
  }, []);
  const sorted = [...apps].sort(
    (a, b) => b.downKbps + b.upKbps - (a.downKbps + a.upKbps),
  );
  const max = Math.max(1, ...sorted.map((a) => a.downKbps + a.upKbps));
  return (
    <div className="space-y-5">
      <Glass className="grid grid-cols-2 gap-5 p-5 md:grid-cols-4">
        <Stat
          label="Download (all apps)"
          value={latest ? formatRate(latest.net.downKbps) : "-"}
          color="var(--accent-cyan)"
        />
        <Stat
          label="Upload (all apps)"
          value={latest ? formatRate(latest.net.upKbps) : "-"}
          color="var(--accent-violet)"
        />
        <Stat label="Connection" value={link?.value ?? "-"} sub={link?.sub} />
        <Stat label="Apps using the network" value={apps.length} />
      </Glass>
      {error && <p className="text-warn">{error}</p>}
      <Panel title="Top talkers" help="Measured per process from Windows network events (ETW). The 'what is it for' label is a heuristic from the process, its publisher and where it connects.">
        <ul className="space-y-3">
          {sorted.map((a) => {
            const total = a.downKbps + a.upKbps;
            const p = PURPOSE[a.purpose];
            return (
              <li key={a.id} className="grid grid-cols-[minmax(160px,1.2fr)_140px_1fr_150px] items-center gap-4">
                <div className="min-w-0">
                  <div className="truncate text-t1">{a.name}</div>
                  <GlassBadge tone={p.tone}>{p.label}</GlassBadge>
                </div>
                <div className="h-9">
                  <Sparkline values={a.history} color={a.purpose === "game" ? "30 242 160" : "45 226 255"} height={36} />
                </div>
                <div className="otx-progress">
                  <span style={{ width: `${(total / max) * 100}%`, background: a.purpose === "game" ? undefined : a.purpose === "update" || a.purpose === "cloud-sync" ? "linear-gradient(90deg,var(--accent-amber),var(--accent-red))" : undefined }} />
                </div>
                <div className="num text-right text-[13px]">
                  <div className="text-t1">↓ {formatRate(a.downKbps)}</div>
                  <div className="text-t2">↑ {formatRate(a.upKbps)}</div>
                </div>
              </li>
            );
          })}
        </ul>
      </Panel>
    </div>
  );
}

function Connections() {
  const [rows, setRows] = useState<Connection[]>([]);
  const [q, setQ] = useState("");
  useEffect(() => void backend.getConnections().then(setRows), []);
  const filtered = rows.filter((r) => (r.app + r.remote + r.rdns + r.asn).toLowerCase().includes(q.toLowerCase()));
  const columns = useMemo<Column<Connection>[]>(
    () => [
      { key: "app", header: "App", width: "minmax(150px,1.2fr)", sortValue: (r) => r.app, render: (r) => <span className="text-t1">{r.app}</span> },
      { key: "proto", header: "Proto", width: "60px", sortValue: (r) => r.protocol, render: (r) => r.protocol },
      { key: "remote", header: "Remote", width: "minmax(160px,1fr)", sortValue: (r) => r.remote, render: (r) => <span className="num">{r.remote}</span> },
      { key: "rdns", header: "Reverse DNS", width: "minmax(180px,1.4fr)", sortValue: (r) => r.rdns, render: (r) => <span className="text-t2">{r.rdns}</span> },
      { key: "asn", header: "Network", width: "minmax(140px,1fr)", sortValue: (r) => r.asn, render: (r) => r.asn },
      { key: "cc", header: "Country", width: "70px", sortValue: (r) => r.country, render: (r) => r.country },
      { key: "state", header: "State", width: "110px", sortValue: (r) => r.state, render: (r) => <span className="text-t2">{r.state}</span> },
    ],
    [],
  );
  return (
    <Glass className="overflow-hidden">
      <div className="flex items-center justify-between gap-3 p-4">
        <input
          className="otx-input max-w-sm"
          type="search"
          placeholder="Filter by app, address or network"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          aria-label="Filter connections"
        />
        <span className="text-[13px] text-t2">
          Country and network names come from the DB-IP Lite files you download
          in Settings → Network names (shown as "-" until then); nothing is
          looked up online. <DbIpCredit />.
        </span>
      </div>
      <GlassTable label="Connections" rows={filtered} columns={columns} rowKey={(r) => r.id} height={480} initialSort={{ key: "app", dir: "asc" }} />
    </Glass>
  );
}

function TuneUp() {
  const [items, setItems] = useState<TuneFinding[]>([]);
  const toast = useUi((s) => s.toast);
  useEffect(() => void backend.getTuneFindings().then(setItems), []);
  const icon = (s: TuneFinding["severity"]) =>
    s === "ok" ? <CheckCircle2 size={18} className="text-ok" aria-hidden /> : s === "warn" ? <Activity size={18} className="text-warn" aria-hidden /> : <Info size={18} className="text-net" aria-hidden />;
  return (
    <div className="space-y-5">
      <Panel
        title="Diagnosis"
        help="Diagnose first, then fix. Each fix is reversible and labelled with how well the evidence supports it."
        right={
          <GlassButton size="sm" kind="ghost" onClick={() => toast({ tone: "ok", title: "Network settings reset to defaults", body: "Preview only: nothing was changed." })}>
            Reset all to default
          </GlassButton>
        }
      >
        <ul className="divide-y divide-white/[0.06]">
          {items.map((f) => (
            <li key={f.id} className="flex items-start gap-3 py-3.5">
              <span className="mt-0.5">{icon(f.severity)}</span>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2 text-t1">
                  {f.title}
                  <GlassBadge tone={f.evidence === "documented" ? "info" : f.evidence === "community" ? "neutral" : "violet"}>
                    {f.evidence === "documented" ? "Documented" : f.evidence === "community" ? "Community-reported" : "Experimental"}
                  </GlassBadge>
                </div>
                <p className="mt-0.5 text-[13px] text-t2">{f.detail}</p>
              </div>
              {f.fixLabel && (
                <GlassButton
                  size="sm"
                  icon={<Wrench size={14} />}
                  onClick={() => {
                    if (!f.fixTweak) return;
                    void backend.setTweak(f.fixTweak, true, false).then((r) =>
                      toast(r.ok ? { tone: "ok", title: f.fixLabel!, body: r.changes.join("; ") } : { tone: "error", title: "Not changed", body: r.error }),
                    );
                  }}
                >
                  {f.fixLabel}
                </GlassButton>
              )}
            </li>
          ))}
        </ul>
      </Panel>
    </div>
  );
}
