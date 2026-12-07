import { tr } from "../i18n";
import "../i18n/ui/pages_multiInternet";
import { Cable, Globe, Shield, Smartphone, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { Adapter } from "../backend/types";
import { PageHeader, Panel, Stat, ToggleRow } from "../components/ui";
import { Glass, GlassBadge, GlassButton, TierBadge } from "../design-system";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const ICON: Record<Adapter["kind"], typeof Cable> = { ethernet: Cable, wifi: Wifi, tether: Smartphone, ppp: Smartphone, vpn: Shield, other: Globe };
const KIND_LABEL: Record<Adapter["kind"], string> = { ethernet: tr("ui.pages_multiInternet.ethernet"), wifi: tr("ui.pages_multiInternet.wiFi"), tether: tr("ui.pages_multiInternet.mobile"), ppp: tr("ui.pages_multiInternet.pppDialUp"), vpn: "VPN", other: tr("ui.pages_multiInternet.other") };

export function MultiInternet() {
  const [adapters, setAdapters] = useState<Adapter[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const failover = useSettings((s) => s.multiFailover);
  const setSetting = useSettings((s) => s.set);
  const toast = useUi((s) => s.toast);
  const logActivity = useUi((s) => s.logActivity);

  const load = () => void backend.getAdapters().then(setAdapters).catch(() => undefined);
  useEffect(() => {
    load();
    const h = setInterval(load, 10_000);
    return () => clearInterval(h);
  }, []);

  const prefer = async (id: string | null) => {
    setBusy(id ?? "auto");
    try {
      const r = await backend.preferAdapter(id);
      toast({ tone: "ok", title: r.dryRun ? tr("ui.pages_multiInternet.dryRunNothingChanged") : id ? tr("ui.pages_multiInternet.connectionPreferenceSet") : tr("ui.pages_multiInternet.backToAutomatic"), body: r.changes.join("; ") });
      if (!r.dryRun) logActivity(r.changes[0] ?? tr("ui.pages_multiInternet.connectionPreferenceChanged"));
      load();
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_multiInternet.notChanged"), body: String(e) });
    } finally {
      setBusy(null);
    }
  };

  const live = adapters.filter((a) => a.connected);

  return (
    <div>
      <PageHeader title={tr("ui.pages_multiInternet.multiInternet")} subtitle={tr("ui.pages_multiInternet.everyConnectionMeasuredSeparatelyEach")} tier={0} />
      <div className="mb-5 grid grid-cols-1 gap-4 lg:grid-cols-3">
        {adapters.map((a) => {
          const Icon = ICON[a.kind];
          return (
            <Glass key={a.id} className={`p-5 ${a.connected ? "" : "opacity-70"}`} tint={a.connected ? "30 242 160" : undefined}>
              <div className="flex items-center gap-3">
                <div className="glass glass--clear flex h-11 w-11 shrink-0 items-center justify-center" style={{ ["--radius" as string]: "14px" }}>
                  <Icon size={20} aria-hidden />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-t1" title={a.name}>
                    {a.name}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <GlassBadge tone="neutral">{KIND_LABEL[a.kind]}</GlassBadge>
                    <GlassBadge tone={a.connected ? "ok" : "neutral"}>{a.connected ? tr("ui.pages_multiInternet.internet") : tr("ui.pages_multiInternet.noInternet")}</GlassBadge>
                    {a.preferred && <GlassBadge tone="info">{tr("ui.pages_multiInternet.inUse")}</GlassBadge>}
                  </div>
                </div>
              </div>
              <div className="mt-4 grid grid-cols-3 gap-3">
                <Stat label={tr("ui.pages_multiInternet.ping")} value={a.pingMs !== null ? `${a.pingMs.toFixed(0)} ms` : "-"} />
                <Stat label={tr("ui.pages_multiInternet.loss")} value={a.lossPct !== null ? `${a.lossPct.toFixed(0)}%` : "-"} />
                <Stat label={tr("ui.pages_multiInternet.metric")} value={a.metric} sub={tr("ui.pages_multiInternet.lowerWins")} />
              </div>
              {a.connected && !a.preferred && a.kind !== "vpn" && (
                <GlassButton className="mt-4" size="sm" loading={busy === a.id} onClick={() => void prefer(a.id)}>
                  {tr("ui.pages_multiInternet.preferThisConnection")}
                </GlassButton>
              )}
            </Glass>
          );
        })}
      </div>

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
        <Panel title={tr("ui.pages_multiInternet.failover")}>
          <ToggleRow
            label={tr("ui.pages_multiInternet.automaticFailover")}
            hint={tr("ui.pages_multiInternet.whenTheConnectionInUse")}
            checked={failover}
            onChange={(v) => setSetting("multiFailover", v)}
          />
          <p className="mt-2 text-[13px] text-t2">
            {live.length < 2 ? tr("ui.pages_multiInternet.onlyOneConnectionReachesThe") : tr("ui.pages_multiInternet.connectionsReachTheInternet", { length: live.length })}
          </p>
          <GlassButton className="mt-3" size="sm" kind="ghost" loading={busy === "auto"} onClick={() => void prefer(null)}>
            {tr("ui.pages_multiInternet.backToAutomaticWindowsDecides")}
          </GlassButton>
        </Panel>
        <Panel title={<span className="flex items-center gap-2">{tr("ui.pages_multiInternet.dualPathStability")}{" "}<TierBadge tier={2} /></span>}>
          <p className="text-t2">
            {tr("ui.pages_multiInternet.windowsCannotMergeTwoInternet")}
          </p>
          <p className="mt-3 text-[13px] text-t2">{tr("ui.pages_multiInternet.needsARelayFromCommunity")}</p>
        </Panel>
      </div>
    </div>
  );
}
