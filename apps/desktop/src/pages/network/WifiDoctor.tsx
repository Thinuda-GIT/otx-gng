// Wi-Fi Doctor (Step 11.3): read-only WLAN API facts and plain advice.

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
  if (dbm === null) return { text: "Unknown", tone: "neutral" };
  if (dbm > -60) return { text: "Good", tone: "ok" };
  if (dbm > -70) return { text: "Fair", tone: "warn" };
  return { text: "Weak", tone: "danger" };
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
        title="Your Wi-Fi"
        help="Read from Windows' Native Wifi API. Nothing is changed and no scan is started; the list of networks is the one Windows already has."
        right={
          <GlassButton
            size="sm"
            icon={<RefreshCw size={14} />}
            loading={busy}
            onClick={load}
          >
            Refresh
          </GlassButton>
        }
      >
        {error && <p className="text-warn">{error}</p>}
        {!r ? (
          <p className="text-t2">Reading…</p>
        ) : !r.adapter ? (
          <p className="text-t2">
            This PC has no Wi-Fi adapter, or Windows' WLAN service isn't
            running.
          </p>
        ) : !r.connected ? (
          <p className="text-t2">
            Wi-Fi isn't connected. You're probably on a cable, which is the best
            case for games.
          </p>
        ) : (
          <div className="space-y-5">
            <div className="flex items-center gap-2 text-t1">
              <Wifi size={16} aria-hidden /> {r.ssid ?? "Connected network"}
            </div>
            <div className="grid grid-cols-2 gap-4 md:grid-cols-3">
              <Stat label="Band" value={r.band ? `${r.band} GHz` : "-"} />
              <Stat label="Channel" value={r.channel ?? "-"} />
              <Stat
                label="Signal"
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
                label="Link speed"
                value={r.rxMbps !== null ? `${r.rxMbps.toFixed(0)} Mbps` : "-"}
                sub={
                  r.txMbps !== null
                    ? `send ${r.txMbps.toFixed(0)} Mbps`
                    : undefined
                }
              />
              <Stat
                label="Wi-Fi type"
                value={<span className="text-base">{r.phy ?? "-"}</span>}
              />
              <Stat label="Networks nearby" value={r.nearby} />
            </div>
            <p className="text-[13px] text-t2">
              Link speed is the radio rate, not your internet speed.
            </p>
          </div>
        )}
        {r?.note && <p className="mt-3 text-[13px] text-t2">{r.note}</p>}
      </Panel>

      <Panel title="Advice">
        {r?.connected && r.advice.length > 0 ? (
          <ul className="list-disc space-y-2 pl-5 text-[13px] text-t1">
            {r.advice.map((a) => (
              <li key={a}>{a}</li>
            ))}
          </ul>
        ) : (
          <p className="text-t2">Nothing to suggest.</p>
        )}
        {r?.connected && (
          <div className="mt-5">
            <div className="mb-2 font-medium text-t1">
              Other networks on your channel
            </div>
            {r.sameChannel.length === 0 ? (
              <p className="text-[13px] text-t2">None seen.</p>
            ) : (
              <ul className="space-y-1 text-[13px]">
                {r.sameChannel.map((n, i) => (
                  <li key={`${n.ssid}-${i}`} className="flex justify-between">
                    <span className="text-t1">
                      {n.ssid || "(hidden network)"}
                    </span>
                    <span className="num text-t2">{n.rssiDbm} dBm</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
        <p className="mt-5 text-[13px] text-t2">
          Wi-Fi game mode (Experimental, in each game's profile) asks Windows to
          pause background Wi-Fi scans and to use media streaming mode while you
          play, and puts both back when the game closes. Microsoft doesn't
          document how much it helps, so it's marked Experimental.
        </p>
      </Panel>
    </div>
  );
}
