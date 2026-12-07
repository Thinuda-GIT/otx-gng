// Bufferbloat Wizard (Step 11.2): wired or Wi-Fi → test → grade on the spec scale → router guide
// when poor → re-test and compare. On the PC side, the apps that uploaded during the test.

import { Play, RotateCcw, Router } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../../backend";
import type { Adapter, QualityResult } from "../../backend/types";
import { Panel, Stat } from "../../components/ui";
import { GlassBadge, GlassButton } from "../../design-system";
import {
  analyse,
  compare,
  GRADE_SCALE,
  gradeTone,
  isPoor,
  routerGuide,
  topUploaders,
} from "../../lib/bufferbloat";
import { formatRate } from "../../lib/format";
import { useUi } from "../../store/ui";

const ms = (v: number) => (Number.isFinite(v) ? `${v.toFixed(0)} ms` : "-");
const plus = (v: number) => (Number.isFinite(v) ? `+${v.toFixed(0)} ms` : "-");

function linkOf(adapters: Adapter[]): string {
  const a =
    adapters.find((x) => x.preferred) ?? adapters.find((x) => x.connected);
  if (!a) return "Unknown connection";
  if (a.kind === "wifi") return "Wi-Fi";
  if (a.kind === "ethernet") return "Wired (Ethernet)";
  if (a.kind === "vpn") return "VPN";
  return a.name;
}

export function BufferbloatWizard() {
  const [target, setTarget] = useState("game server (auto-detected)");
  const [pct, setPct] = useState<number | null>(null);
  const [res, setRes] = useState<QualityResult | null>(null);
  const [before, setBefore] = useState<QualityResult | null>(null);
  const [link, setLink] = useState<string | null>(null);
  const go = useUi((s) => s.go);

  useEffect(() => {
    void backend
      .getAdapters()
      .then((a) => setLink(linkOf(a)))
      .catch(() => setLink(null));
  }, []);

  const run = async (retest: boolean) => {
    if (retest && res) setBefore(res);
    if (!retest) setBefore(null);
    setRes(null);
    setPct(0);
    try {
      setRes(await backend.runQualityTest(target, setPct));
    } finally {
      setPct(null);
    }
  };

  const b = res ? analyse(res) : null;
  const uploaders = res?.uploaders ? topUploaders(res.uploaders) : [];
  const cmp = before && res ? compare(before, res) : null;

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
      <Panel title="1. Test your connection">
        <p className="mb-3 text-[13px] text-t2">
          Connection: <span className="text-t1">{link ?? "checking…"}</span>
          {link === "Wi-Fi" &&
            " — Wi-Fi adds its own delay and drops; a cable gives the cleanest result."}
        </p>
        <label className="mb-1 block text-[13px] text-t2" htmlFor="qt-target">
          Target
        </label>
        <input
          id="qt-target"
          className="otx-input mb-4"
          value={target}
          onChange={(e) => setTarget(e.target.value)}
        />
        <p className="mb-4 text-[13px] text-t2">
          Measures ping while idle, then while downloading about 25 MB and
          uploading about 10 MB from Cloudflare's public speed-test servers (35
          MB in total). Ping uses ICMP, or TCP connects when the target ignores
          ICMP. "auto" uses the running game's server when one is detected.
        </p>
        <div className="flex flex-wrap gap-2">
          <GlassButton
            kind="primary"
            icon={<Play size={16} />}
            loading={pct !== null}
            onClick={() => void run(false)}
          >
            Start test
          </GlassButton>
          {res && (
            <GlassButton
              icon={<RotateCcw size={16} />}
              disabled={pct !== null}
              onClick={() => void run(true)}
            >
              Re-test and compare
            </GlassButton>
          )}
        </div>
        {pct !== null && (
          <div
            className="otx-progress mt-4"
            role="progressbar"
            aria-label="Test progress"
            aria-valuenow={pct}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <span style={{ width: `${pct}%` }} />
          </div>
        )}
        <div className="mt-5">
          <div className="mb-2 text-[13px] text-t2">
            Grade = latency added while the line is busy
          </div>
          <ul
            className="grid grid-cols-3 gap-2 text-[13px]"
            aria-label="Bufferbloat grade scale"
          >
            {GRADE_SCALE.map((g) => (
              <li
                key={g.grade}
                className={`flex items-center gap-2 rounded-[10px] px-2 py-1 ${b?.grade === g.grade ? "bg-white/10" : ""}`}
              >
                <GlassBadge tone={gradeTone(g.grade)}>{g.grade}</GlassBadge>
                <span className="text-t2">{g.label}</span>
              </li>
            ))}
          </ul>
        </div>
      </Panel>

      <Panel title="2. Results">
        {!res || !b ? (
          <p className="text-t2">No results yet.</p>
        ) : (
          <div className="space-y-5">
            <div className="grid grid-cols-3 gap-4">
              <Stat
                label="Ping"
                value={ms(res.pingMs)}
                sub={`${res.method} probe`}
                color="var(--accent-cyan)"
              />
              <Stat label="Jitter" value={`${res.jitterMs.toFixed(1)} ms`} />
              <Stat label="Loss" value={`${res.lossPct.toFixed(1)}%`} />
            </div>
            <div>
              <div className="mb-2 flex items-center gap-2">
                <span className="font-medium text-t1">Bufferbloat</span>
                {b.grade ? (
                  <GlassBadge tone={gradeTone(b.grade)}>
                    Grade {b.grade}
                  </GlassBadge>
                ) : (
                  <GlassBadge tone="neutral">Load test unavailable</GlassBadge>
                )}
              </div>
              <div className="grid grid-cols-3 gap-4">
                <Stat label="Idle" value={ms(res.idleMs)} />
                <Stat
                  label="While downloading"
                  value={ms(res.loadedDownMs)}
                  sub={plus(b.downMs)}
                />
                <Stat
                  label="While uploading"
                  value={ms(res.loadedUpMs)}
                  sub={plus(b.upMs)}
                  color="var(--accent-amber)"
                />
              </div>
              {(res.downMbps || res.upMbps) && (
                <p className="mt-2 text-[13px] text-t2">
                  Measured during the test: about{" "}
                  {res.downMbps?.toFixed(0) ?? "-"} Mbps down,{" "}
                  {res.upMbps?.toFixed(1) ?? "-"} Mbps up (a short test; a full
                  speed test is more accurate).
                </p>
              )}
            </div>
            {cmp && (
              <p
                className="rounded-[12px] bg-white/[0.04] p-3 text-[13px] text-t1"
                role="status"
              >
                {cmp.text}
              </p>
            )}
            {uploaders.length > 0 && (
              <div>
                <div className="mb-1 font-medium text-t1">
                  Other apps uploading during the test
                </div>
                <p className="mb-2 text-[13px] text-t2">
                  They fill the same queue as your game. Focus mode can block
                  them, or limit their upload (Experimental), while you play.
                </p>
                <ul className="space-y-1 text-[13px]">
                  {uploaders.map((u) => (
                    <li key={u.id} className="flex justify-between">
                      <span className="text-t1">{u.name}</span>
                      <span className="num text-t2">
                        ↑ {formatRate(u.upKbps)}
                      </span>
                    </li>
                  ))}
                </ul>
                <GlassButton
                  size="sm"
                  className="mt-2"
                  onClick={() => go("shaper")}
                >
                  Open Traffic Shaper
                </GlassButton>
              </div>
            )}
            <p className="text-[13px] text-t2">
              Data used: {res.dataUsedMB} MB.
            </p>
          </div>
        )}
      </Panel>

      {b?.grade && res && (
        <Panel
          title={isPoor(b.grade) ? "3. Fix it on your router" : "3. Looks good"}
          className="xl:col-span-2"
        >
          {isPoor(b.grade) ? (
            <div className="space-y-3">
              <p className="text-[13px] text-t2">
                <Router size={14} className="mr-1 inline" aria-hidden />
                Bufferbloat happens in your router or modem when the line is
                full: packets wait in a long queue. OTX.GNG can't change that
                queue from this PC. Your router can, with a feature usually
                called SQM:
              </p>
              <ol className="list-decimal space-y-2 pl-5 text-[13px] text-t1">
                {routerGuide(res).map((step) => (
                  <li key={step}>{step}</li>
                ))}
              </ol>
              <p className="text-[13px] text-t2">
                On this PC, Focus mode can stop other apps from filling the line
                while you play. Then press "Re-test and compare".
              </p>
            </div>
          ) : (
            <p className="text-[13px] text-t2">
              {b.grade === "B"
                ? `Your ping rises by about ${Math.round(b.worstMs)} ms when the line is busy (grade B). That's usually fine for games; SQM on the router could still bring it closer to zero.`
                : `Your ping barely rises when the line is busy (grade ${b.grade}). Nothing to fix on the router for this.`}
            </p>
          )}
        </Panel>
      )}
    </div>
  );
}
