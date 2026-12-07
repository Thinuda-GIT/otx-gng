// Background downloads and uploads (Step 11.5): who uses the connection, Delivery Optimization
// settings, and the "pause during play" list.

import { tr } from "../../i18n";
import "../../i18n/ui/pages_network_backgroundNet";
import { Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../../backend";
import type { ShapeCheck, TrafficApp, Tweak } from "../../backend/types";
import { Panel } from "../../components/ui";
import { GlassBadge, GlassButton, GlassToggle } from "../../design-system";
import { formatRate } from "../../lib/format";
import { useLive } from "../../store/live";
import { useSettings } from "../../store/settings";

const DO_CARDS = ["do-no-peer-upload", "do-bandwidth-limit"];
const BACKGROUND: TrafficApp["purpose"][] = [
  "update",
  "cloud-sync",
  "launcher",
  "telemetry",
  "unknown",
  "browser",
  "streaming",
];

export function BackgroundNet() {
  const [apps, setApps] = useState<TrafficApp[]>([]);
  const [tweaks, setTweaks] = useState<Tweak[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [add, setAdd] = useState("");
  const [checks, setChecks] = useState<ShapeCheck[]>([]);
  const [addCheck, setAddCheck] = useState<ShapeCheck | null>(null);
  const list = useSettings((s) => s.pauseNetwork);
  const set = useSettings((s) => s.set);
  const dryRun = useSettings((s) => s.dryRun);
  const paused = useLive((s) => s.paused);

  useEffect(() => {
    if (paused) return;
    const load = () =>
      void backend
        .getTraffic()
        .then(setApps)
        .catch(() => undefined);
    load();
    const h = setInterval(load, 2000);
    return () => clearInterval(h);
  }, [paused]);
  const loadTweaks = () =>
    void backend
      .getTweaks()
      .then((t) => setTweaks(t.filter((x) => DO_CARDS.includes(x.id))));
  useEffect(loadTweaks, []);
  useEffect(() => {
    void backend
      .shapeVet(list, null)
      .then(setChecks)
      .catch(() => setChecks([]));
  }, [list]);
  useEffect(() => {
    const exe = add.trim();
    if (!exe) {
      setAddCheck(null);
      return;
    }
    const h = setTimeout(
      () =>
        void backend
          .shapeVet([exe], null)
          .then((c) => setAddCheck(c[0] ?? null)),
      200,
    );
    return () => clearTimeout(h);
  }, [add]);

  const users = apps
    .filter(
      (a) => BACKGROUND.includes(a.purpose) && a.downKbps + a.upKbps >= 20,
    )
    .sort((a, b) => b.downKbps + b.upKbps - (a.downKbps + a.upKbps));
  const toggle = async (t: Tweak, on: boolean) => {
    setBusy(t.id);
    try {
      await backend.setTweak(t.id, on, dryRun);
    } finally {
      setBusy(null);
      loadTweaks();
    }
  };
  const exe = add.trim();
  const canAdd =
    /^[\w .()-]+\.exe$/i.test(exe) &&
    addCheck?.kind !== "never" &&
    !list.some((x) => x.toLowerCase() === exe.toLowerCase());

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
      <Panel
        title={tr("ui.pages_network_backgroundNet.usingYourConnectionInThe")}
        help={tr("ui.pages_network_backgroundNet.measuredPerAppFromWindows")}
      >
        {users.length === 0 ? (
          <p className="text-t2">
            {tr("ui.pages_network_backgroundNet.noBackgroundAppIsUsing")}
          </p>
        ) : (
          <ul className="space-y-2 text-[13px]">
            {users.slice(0, 10).map((a) => (
              <li
                key={a.id}
                className="flex items-center justify-between gap-3"
              >
                <span className="truncate text-t1">{a.name}</span>
                <span className="num text-t2">
                  ↓ {formatRate(a.downKbps)} · ↑ {formatRate(a.upKbps)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </Panel>

      <Panel
        title={tr("ui.pages_network_backgroundNet.windowsUpdateDownloads")}
        help={tr("ui.pages_network_backgroundNet.deliveryOptimizationIsHowWindows")}
      >
        <ul className="space-y-4">
          {tweaks.map((t) => (
            <li key={t.id} className="flex items-start justify-between gap-4">
              <div>
                <div className="text-t1">{t.title}</div>
                <div className="text-[13px] text-t2">{t.description}</div>
                {!t.supported && t.unsupportedReason && (
                  <div className="text-[13px] text-warn">
                    {t.unsupportedReason}
                  </div>
                )}
              </div>
              <GlassToggle
                label={t.title}
                checked={t.enabled}
                loading={busy === t.id}
                disabled={!t.supported}
                onChange={(v) => void toggle(t, v)}
              />
            </li>
          ))}
        </ul>
        <p className="mt-4 text-[13px] text-t2">
          {tr("ui.pages_network_backgroundNet.theseUseWindowsDocumentedDelivery")}
        </p>
      </Panel>

      <Panel
        title={tr("ui.pages_network_backgroundNet.pauseDuringPlay")}
        className="xl:col-span-2"
        help={tr("ui.pages_network_backgroundNet.temporaryFirewallRulesThatBlock")}
      >
        <p className="mb-3 text-[13px] text-t2">
          {tr("ui.pages_network_backgroundNet.appliesToGamesWhoseProfile")}
        </p>
        <div className="mb-3 flex flex-wrap items-center gap-2">
          <input
            className="otx-input num w-64"
            placeholder="example.exe"
            value={add}
            onChange={(e) => setAdd(e.target.value)}
            aria-label={tr("ui.pages_network_backgroundNet.appToPauseDuringPlay")}
          />
          <GlassButton
            size="sm"
            icon={<Plus size={14} />}
            disabled={!canAdd}
            onClick={() => {
              set("pauseNetwork", [...list, exe]);
              setAdd("");
            }}
          >
            {tr("ui.pages_network_backgroundNet.add")}
          </GlassButton>
          {addCheck?.kind === "never" && (
            <span className="text-[13px] text-warn">
              {tr("ui.pages_network_backgroundNet.neverPaused")}{" "}{addCheck.why}.
            </span>
          )}
          {addCheck?.kind === "suspended" && (
            <span className="text-[13px] text-t2">{addCheck.why}.</span>
          )}
        </div>
        {list.length === 0 ? (
          <p className="text-t2">{tr("ui.pages_network_backgroundNet.noAppsYet")}</p>
        ) : (
          <ul className="divide-y divide-white/[0.06]">
            {list.map((x, i) => (
              <li key={x} className="flex items-center gap-3 py-2">
                <span className="num flex-1 text-t1">{x}</span>
                {checks[i]?.kind === "never" && (
                  <GlassBadge tone="danger">{tr("ui.pages_network_backgroundNet.neverPaused2", { why: checks[i].why ?? "" })}</GlassBadge>
                )}
                <button
                  type="button"
                  aria-label={tr("ui.pages_network_backgroundNet.remove", { x: x })}
                  className="inline-flex h-8 w-8 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1"
                  onClick={() =>
                    set(
                      "pauseNetwork",
                      list.filter((y) => y !== x),
                    )
                  }
                >
                  <Trash2 size={15} aria-hidden />
                </button>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </div>
  );
}
