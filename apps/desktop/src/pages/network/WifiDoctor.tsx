// Wi-Fi Doctor (Step 11.3): read-only WLAN API facts and plain advice.

import { tr } from "../../i18n";
import "../../i18n/ui/pages_network_wifiDoctor";
import { RefreshCw, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../../backend";
import type { WifiReport } from "../../backend/types";
import { Panel, Stat } from "../../components/ui";
import { GlassBadge, GlassButton } from "../../design-system";

export function signalLabel(dbm: number | null): {
  text: string;
  tone: "ok" | "warn" | "danger" | "neutral";
} {
  if (dbm === null) return { text: tr("ui.pages_network_wifiDoctor.unknown"), tone: "neutral" };
  if (dbm > -60) return { text: tr("ui.pages_network_wifiDoctor.good"), tone: "ok" };
  if (dbm > -70) return { text: tr("ui.pages_network_wifiDoctor.fair"), tone: "warn" };
  return { text: tr("ui.pages_network_wifiDoctor.weak"), tone: "danger" };
}

export function WifiDoctor() {
  const [r, setR] = useState<WifiReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const load = () => {
    setBusy(true);
    void backend
      .getWifi()
      .then((x) => {
        setR(x);
        setError(null);
      })
      .catch((e: unknown) => setError(String(e)))
      .finally(() => setBusy(false));
  };
  useEffect(load, []);

  const sig = signalLabel(r?.rssiDbm ?? null);
  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
      <Panel
        title={tr("ui.pages_network_wifiDoctor.yourWiFi")}
        help={tr("ui.pages_network_wifiDoctor.readFromWindowsNativeWifi")}
        right={
          <GlassButton
            size="sm"
            icon={<RefreshCw size={14} />}
            loading={busy}
            onClick={load}
          >
            {tr("ui.pages_network_wifiDoctor.refresh")}
          </GlassButton>
        }
      >
        {error && <p className="text-warn">{error}</p>}
        {!r ? (
          <p className="text-t2">{tr("ui.pages_network_wifiDoctor.reading")}</p>
        ) : !r.adapter ? (
          <p className="text-t2">
            {tr("ui.pages_network_wifiDoctor.thisPcHasNoWi")}
          </p>
        ) : !r.connected ? (
          <p className="text-t2">
            {tr("ui.pages_network_wifiDoctor.wiFiIsnTConnected")}
          </p>
        ) : (
          <div className="space-y-5">
            <div className="flex items-center gap-2 text-t1">
              <Wifi size={16} aria-hidden /> {r.ssid ?? tr("ui.pages_network_wifiDoctor.connectedNetwork")}
            </div>
            <div className="grid grid-cols-2 gap-4 md:grid-cols-3">
              <Stat label={tr("ui.pages_network_wifiDoctor.band")} value={r.band ? tr("ui.pages_network_wifiDoctor.ghz", { band: r.band }) : "-"} />
              <Stat label={tr("ui.pages_network_wifiDoctor.channel")} value={r.channel ?? "-"} />
              <Stat
                label={tr("ui.pages_network_wifiDoctor.signal")}
                value={
                  r.rssiDbm !== null
                    ? `${r.rssiDbm} dBm`
                    : r.qualityPct !== null
                      ? `${r.qualityPct}%`
                      : "-"
                }
                sub={<GlassBadge tone={sig.tone}>{sig.text}</GlassBadge>}
              />
              <Stat
                label={tr("ui.pages_network_wifiDoctor.linkSpeed")}
                value={r.rxMbps !== null ? `${r.rxMbps.toFixed(0)} Mbps` : "-"}
                sub={
                  r.txMbps !== null
                    ? tr("ui.pages_network_wifiDoctor.sendMbps", { v: r.txMbps.toFixed(0) })
                    : undefined
                }
              />
              <Stat
                label={tr("ui.pages_network_wifiDoctor.wiFiType")}
                value={<span className="text-base">{r.phy ?? "-"}</span>}
              />
              <Stat label={tr("ui.pages_network_wifiDoctor.networksNearby")} value={r.nearby} />
            </div>
            <p className="text-[13px] text-t2">
              {tr("ui.pages_network_wifiDoctor.linkSpeedIsTheRadio")}
            </p>
          </div>
        )}
        {r?.note && <p className="mt-3 text-[13px] text-t2">{r.note}</p>}
      </Panel>

      <Panel title={tr("ui.pages_network_wifiDoctor.advice")}>
        {r?.connected && r.advice.length > 0 ? (
          <ul className="list-disc space-y-2 pl-5 text-[13px] text-t1">
            {r.advice.map((a) => (
              <li key={a}>{a}</li>
            ))}
          </ul>
        ) : (
          <p className="text-t2">{tr("ui.pages_network_wifiDoctor.nothingToSuggest")}</p>
        )}
        {r?.connected && (
          <div className="mt-5">
            <div className="mb-2 font-medium text-t1">
              {tr("ui.pages_network_wifiDoctor.otherNetworksOnYourChannel")}
            </div>
            {r.sameChannel.length === 0 ? (
              <p className="text-[13px] text-t2">{tr("ui.pages_network_wifiDoctor.noneSeen")}</p>
            ) : (
              <ul className="space-y-1 text-[13px]">
                {r.sameChannel.map((n, i) => (
                  <li key={`${n.ssid}-${i}`} className="flex justify-between">
                    <span className="text-t1">
                      {n.ssid || tr("ui.pages_network_wifiDoctor.hiddenNetwork")}
                    </span>
                    <span className="num text-t2">{n.rssiDbm} dBm</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
        <p className="mt-5 text-[13px] text-t2">
          {tr("ui.pages_network_wifiDoctor.wiFiGameModeExperimental")}
        </p>
      </Panel>
    </div>
  );
}
