import { tr } from "../i18n";
import "../i18n/ui/pages_connections";
import { Route, Waypoints } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { CommunityEntry, Game, Hop } from "../backend/types";
import { RELAY_CAVEATS, relayEstimate } from "../lib/relayEstimate";
import { DbIpCredit } from "./settings/NetworkNames";
import { PageHeader, Panel, Stat } from "../components/ui";
import { Glass, GlassBadge, GlassButton, GlassSelect, LiveChart, TierBadge } from "../design-system";
import { useLive } from "../store/live";
import { useUi } from "../store/ui";

const REGIONS = [tr("ui.pages_connections.euWestFrankfurt"), tr("ui.pages_connections.euNorthStockholm"), tr("ui.pages_connections.usEastVirginia"), tr("ui.pages_connections.usWestOregon"), tr("ui.pages_connections.asiaSingapore"), tr("ui.pages_connections.middleEastBahrain")];

const SEGMENT: Record<Hop["segment"], { label: string; rgb: string }> = {
  local: { label: tr("ui.pages_connections.yourNetwork"), rgb: "30 242 160" },
  isp: { label: tr("ui.pages_connections.yourIsp"), rgb: "45 226 255" },
  transit: { label: tr("ui.pages_connections.transit"), rgb: "139 108 255" },
  destination: { label: tr("ui.pages_connections.gameNetwork"), rgb: "255 176 32" },
};

/** Plain-language diagnosis from hop data. Loss on a middle hop that does not continue to the
 *  destination is ICMP de-prioritisation by that router, not real loss. */
function diagnose(hops: Hop[]): string {
  const dest = hops[hops.length - 1];
  if (!dest) return "";
  const first = hops[0]!;
  if (first.avgMs > 10)
    return "Most of the delay starts inside your home network. Wi-Fi quality or a busy router is the likely cause: try Ethernet or the Tune-up tab.";
  const ispJump = hops.find(
    (h) => h.segment === "isp" && h.avgMs - first.avgMs > 25,
  );
  if (ispJump)
    return 'Delay jumps at your ISP\'s first hops. That is outside this PC; contacting your ISP is the honest option (see also "Would a relay help?" below).';
  if (dest.lossPct > 1)
    return "Packets are lost all the way to the game server. The problem is outside this PC.";
  const fakeLoss = hops.find((h) => h.lossPct > 0 && h !== dest);
  return `Your path looks healthy: ${dest.avgMs.toFixed(0)} ms to the server.${fakeLoss ? ` Hop ${fakeLoss.n} shows ${fakeLoss.lossPct}% loss, but later hops do not, so that router is only deprioritising test replies. It is not real loss.` : ""}`;
}

/** What the relay's probe means for the estimate. */
export function probeText(status: string, targetMs: number | null): string | null {
  if (status === "ok" && targetMs === null) return tr("ui.pages_connections.probeNoEcho");
  if (status === "refused") return tr("ui.pages_connections.probeRefused");
  if (status === "rateLimited") return tr("ui.pages_connections.probeRateLimited");
  if (status === "noReply") return tr("ui.pages_connections.probeNoReply");
  if (status === "badRequest") return tr("ui.pages_connections.probeBadRequest");
  if (status === "unavailable") return tr("ui.pages_connections.probeUnavailable");
  return null;
}

export function Connections() {
  const [games, setGames] = useState<Game[]>([]);
  const [game, setGame] = useState("valorant");
  const [region, setRegion] = useState(REGIONS[0]!);
  const [target, setTarget] = useState("auto");
  const [hops, setHops] = useState<Hop[] | null>(null);
  const [tracing, setTracing] = useState(false);
  const history = useLive((s) => s.history);
  const latest = useLive((s) => s.latest);
  const go = useUi((s) => s.go);

  useEffect(() => void backend.getGames().then(setGames), []);

  const [traced, setTraced] = useState<string | null>(null);
  const trace = async () => {
    setTracing(true);
    try {
      setHops(await backend.traceroute(target));
      setTraced(target);
    } catch (e) {
      useUi.getState().toast({ tone: "error", title: tr("ui.pages_connections.routeAnalysisFailed"), body: String(e) });
    }
    setTracing(false);
  };

  const maxMs = Math.max(1, ...(hops ?? []).map((h) => h.avgMs));

  const [relays, setRelays] = useState<CommunityEntry[]>([]);
  const [relayId, setRelayId] = useState<string | null>(null);
  const [relayMs, setRelayMs] = useState<number | null>(null);
  const [pinging, setPinging] = useState(false);
  const [relayToTarget, setRelayToTarget] = useState<number | null>(null);
  const [probeNote, setProbeNote] = useState<string | null>(null);
  useEffect(
    () =>
      void backend
        .getCommunity()
        .then((c) => setRelays(c.filter((x) => x.kind === "relay")))
        .catch(() => setRelays([])),
    [],
  );
  const directMs = hops?.length
    ? hops[hops.length - 1]!.avgMs
    : (latest?.ping?.ms ?? null);
  const pingRelay = async () => {
    const id = relayId ?? relays[0]?.id;
    if (!id) return;
    setPinging(true);
    setRelayToTarget(null);
    setProbeNote(null);
    try {
      const ms = await backend.pingCommunity(id);
      setRelayMs(ms);
      // The relay pings the server the route was traced to (ICMP echo only), not the last hop
      // that answered: a trace that stopped short would make the relay probe a router instead.
      if (ms !== null && traced) {
        const p = await backend.probeRelay(id, traced);
        setRelayToTarget(p.targetMs);
        setProbeNote(probeText(p.status, p.targetMs));
      }
    } catch (e) {
      setProbeNote(tr("ui.pages_connections.probeFailed", { error: String(e) }));
    } finally {
      setPinging(false);
    }
  };
  const est = relayEstimate(directMs, relayMs, relayToTarget);

  return (
    <div>
      <PageHeader title={tr("ui.pages_connections.connections")} subtitle={tr("ui.pages_connections.routeLabMeasureYourPath")} tier={0} />
      <Glass className="mb-5 flex flex-wrap items-end gap-4 p-5" variant="clear">
        <div>
          <div className="mb-1 text-[13px] text-t2">{tr("ui.pages_connections.game")}</div>
          <GlassSelect label={tr("ui.pages_connections.game")} value={game} onChange={setGame} options={games.map((g) => ({ value: g.id, label: g.name }))} />
        </div>
        <div>
          <div className="mb-1 text-[13px] text-t2">{tr("ui.pages_connections.serverAutoTheRunningGame")}</div>
          <input className="otx-input mb-3 w-72" value={target} onChange={(e) => setTarget(e.target.value)} aria-label={tr("ui.pages_connections.serverToAnalyze")} />
          <div className="mb-1 text-[13px] text-t2">{tr("ui.pages_connections.regionForCommunityRelays")}</div>
          <GlassSelect label={tr("ui.pages_connections.region")} value={region} onChange={setRegion} options={REGIONS.map((r) => ({ value: r, label: r }))} />
        </div>
        <GlassButton kind="primary" icon={<Route size={16} />} loading={tracing} onClick={() => void trace()}>
          {tr("ui.pages_connections.analyzeRoute")}
        </GlassButton>
      </Glass>

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1fr_1.3fr]">
        <Panel title={tr("ui.pages_connections.liveQuality")} help={tr("ui.pages_connections.pingJitterAndLossTo")}>
          <div className="mb-4 grid grid-cols-3 gap-4">
            <Stat label={tr("ui.pages_connections.ping")} value={latest?.ping ? `${latest.ping.ms.toFixed(0)} ms` : "-"} color="var(--accent-cyan)" />
            <Stat label={tr("ui.pages_connections.jitter")} value={latest?.ping ? `${latest.ping.jitter.toFixed(1)} ms` : "-"} />
            <Stat label={tr("ui.pages_connections.loss")} value={latest?.ping ? `${latest.ping.loss.toFixed(1)}%` : "-"} />
          </div>
          <LiveChart ariaLabel={tr("ui.pages_connections.pingOverTime")} height={150} series={[{ values: history.map((m) => m.ping?.ms ?? 0), color: "45 226 255", fill: true }]} />
        </Panel>

        <Panel
          title={tr("ui.pages_connections.routeAnalysis")}
          help={tr("ui.pages_connections.tracerouteNetworkNamesComeFrom")}
        >
          {!hops ? (
            <p className="text-t2">{tr("ui.pages_connections.chooseAGameAndRegion")}</p>
          ) : (
            <>
              <ol className="space-y-2">
                {hops.map((h, i) => {
                  const prev = i ? hops[i - 1]!.avgMs : 0;
                  const delta = h.avgMs - prev;
                  const worst = delta === Math.max(...hops.map((x, j) => x.avgMs - (j ? hops[j - 1]!.avgMs : 0)));
                  const seg = SEGMENT[h.segment];
                  return (
                    <li key={h.n} className={`grid grid-cols-[28px_minmax(140px,1fr)_minmax(120px,1fr)_70px] items-center gap-3 rounded-[12px] px-2 py-1.5 ${worst ? "bg-[rgb(255_176_32/0.1)] shadow-[inset_0_0_0_1px_rgb(255_176_32/0.35)]" : ""}`}>
                      <span className="num text-t2">{h.n}</span>
                      <div className="min-w-0">
                        <div className="num truncate text-[13px] text-t1">{h.host !== "-" ? h.host : h.ip}</div>
                        <div className="truncate text-[12px] text-t2">
                          {h.asn} · <span style={{ color: `rgb(${seg.rgb})` }}>{seg.label}</span>
                        </div>
                      </div>
                      <div className="otx-progress">
                        <span style={{ width: `${(h.avgMs / maxMs) * 100}%`, background: `rgb(${seg.rgb})` }} />
                      </div>
                      <span className="num text-right text-[13px]">
                        {h.avgMs.toFixed(0)} ms{h.lossPct > 0 && <span className="block text-warn">{h.lossPct}{tr("ui.pages_connections.loss2")}</span>}
                      </span>
                    </li>
                  );
                })}
              </ol>
              <p className="mt-4 rounded-[14px] bg-white/[0.04] p-4 text-t1">
                {diagnose(hops)}
              </p>
              <p className="mt-2 text-[12px] text-t2">
                {tr("ui.pages_connections.networkNames")}{" "}<DbIpCredit />{" "}{tr("ui.pages_connections.downloadThemInSettingsNetwork")}
              </p>
            </>
          )}
        </Panel>
      </div>

      <Glass className="mt-5 p-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <Waypoints size={22} className="text-gpu" aria-hidden />
            <h2 className="otx-section-title">{tr("ui.pages_connections.relayRoutes")}</h2>
            <TierBadge tier={2} />
          </div>
          <GlassButton onClick={() => go("community")}>{tr("ui.pages_connections.addARelay")}</GlassButton>
        </div>
        <p className="mt-3 max-w-3xl text-t2">
          {tr("ui.pages_connections.wouldARelayHelpWhen")}
        </p>
        {relays.length === 0 ? (
          <p className="mt-3 text-[13px] text-t2">
            {tr("ui.pages_connections.noRelayIsAddedYet")}
          </p>
        ) : (
          <div className="mt-3 flex flex-wrap items-end gap-3">
            <div>
              <div className="mb-1 text-[13px] text-t2">{tr("ui.pages_connections.relay")}</div>
              <GlassSelect
                label={tr("ui.pages_connections.relay")}
                value={relayId ?? relays[0]!.id}
                onChange={(v) => {
                  setRelayId(v);
                  setRelayMs(null);
                }}
                options={relays.map((r) => ({ value: r.id, label: r.name }))}
              />
            </div>
            <GlassButton loading={pinging} onClick={() => void pingRelay()}>
              {tr("ui.pages_connections.pingRelay")}
            </GlassButton>
            <span className="num text-[13px] text-t2">
              {tr("ui.pages_connections.direct")}{" "}{directMs !== null ? tr("ui.pages_connections.ms", { v: directMs.toFixed(0) }) : "-"}{" "}{tr("ui.pages_connections.toRelay")}{" "}{relayMs !== null ? tr("ui.pages_connections.ms", { v: relayMs.toFixed(0) }) : "-"}{" "}{tr("ui.pages_connections.relayToGameServerNot")}
            </span>
          </div>
        )}
        {relays.length > 0 && (
          <p
            className="mt-3 rounded-[14px] bg-white/[0.04] p-4 text-t1"
            role="status"
          >
            {est.text}
            {probeNote && <span className="mt-1 block text-[13px] text-t2">{probeNote}</span>}
          </p>
        )}
        <p className="mt-3 max-w-3xl text-[13px] text-t2">{RELAY_CAVEATS}</p>
        <div className="mt-3 flex gap-2">
          <GlassBadge tone="neutral">
            {tr("ui.pages_connections.routingThroughARelayNot")}
          </GlassBadge>
        </div>
      </Glass>
    </div>
  );
}
