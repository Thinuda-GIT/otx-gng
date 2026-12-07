// Bufferbloat Wizard (Step 11.2): wired or Wi-Fi → test → grade on the spec scale → router guide
// when poor → re-test and compare. On the PC side, the apps that uploaded during the test.

import { tr } from "../../i18n";
import "../../i18n/ui/pages_network_bufferbloatWizard";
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
      <Panel title={tr("ui.pages_network_bufferbloatWizard.n1TestYourConnection")}>
        <p className="mb-3 text-[13px] text-t2">
          {tr("ui.pages_network_bufferbloatWizard.connection")}{" "}<span className="text-t1">{link ?? tr("ui.pages_network_bufferbloatWizard.checking")}</span>
          {link === "Wi-Fi" &&
            tr("ui.pages_network_bufferbloatWizard.wiFiAddsItsOwn")}
        </p>
        <label className="mb-1 block text-[13px] text-t2" htmlFor="qt-target">
          {tr("ui.pages_network_bufferbloatWizard.target")}
        </label>
        <input
          id="qt-target"
          className="otx-input mb-4"
          value={target}
          onChange={(e) => setTarget(e.target.value)}
        />
        <p className="mb-4 text-[13px] text-t2">
          {tr("ui.pages_network_bufferbloatWizard.measuresPingWhileIdleThen")}
        </p>
        <div className="flex flex-wrap gap-2">
          <GlassButton
            kind="primary"
            icon={<Play size={16} />}
            loading={pct !== null}
            onClick={() => void run(false)}
          >
            {tr("ui.pages_network_bufferbloatWizard.startTest")}
          </GlassButton>
          {res && (
            <GlassButton
              icon={<RotateCcw size={16} />}
              disabled={pct !== null}
              onClick={() => void run(true)}
            >
              {tr("ui.pages_network_bufferbloatWizard.reTestAndCompare")}
            </GlassButton>
          )}
        </div>
        {pct !== null && (
          <div
            className="otx-progress mt-4"
            role="progressbar"
            aria-label={tr("ui.pages_network_bufferbloatWizard.testProgress")}
            aria-valuenow={pct}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <span style={{ width: `${pct}%` }} />
          </div>
        )}
        <div className="mt-5">
          <div className="mb-2 text-[13px] text-t2">
            {tr("ui.pages_network_bufferbloatWizard.gradeLatencyAddedWhileThe")}
          </div>
          <ul
            className="grid grid-cols-3 gap-2 text-[13px]"
            aria-label={tr("ui.pages_network_bufferbloatWizard.bufferbloatGradeScale")}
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

      <Panel title={tr("ui.pages_network_bufferbloatWizard.n2Results")}>
        {!res || !b ? (
          <p className="text-t2">{tr("ui.pages_network_bufferbloatWizard.noResultsYet")}</p>
        ) : (
          <div className="space-y-5">
            <div className="grid grid-cols-3 gap-4">
              <Stat
                label={tr("ui.pages_network_bufferbloatWizard.ping")}
                value={ms(res.pingMs)}
                sub={tr("ui.pages_network_bufferbloatWizard.probe", { method: res.method })}
                color="var(--accent-cyan)"
              />
              <Stat label={tr("ui.pages_network_bufferbloatWizard.jitter")} value={`${res.jitterMs.toFixed(1)} ms`} />
              <Stat label={tr("ui.pages_network_bufferbloatWizard.loss")} value={`${res.lossPct.toFixed(1)}%`} />
            </div>
            <div>
              <div className="mb-2 flex items-center gap-2">
                <span className="font-medium text-t1">{tr("ui.pages_network_bufferbloatWizard.bufferbloat")}</span>
                {b.grade ? (
                  <GlassBadge tone={gradeTone(b.grade)}>
                    {tr("ui.pages_network_bufferbloatWizard.grade")}{" "}{b.grade}
                  </GlassBadge>
                ) : (
                  <GlassBadge tone="neutral">{tr("ui.pages_network_bufferbloatWizard.loadTestUnavailable")}</GlassBadge>
                )}
              </div>
              <div className="grid grid-cols-3 gap-4">
                <Stat label={tr("ui.pages_network_bufferbloatWizard.idle")} value={ms(res.idleMs)} />
                <Stat
                  label={tr("ui.pages_network_bufferbloatWizard.whileDownloading")}
                  value={ms(res.loadedDownMs)}
                  sub={plus(b.downMs)}
                />
                <Stat
                  label={tr("ui.pages_network_bufferbloatWizard.whileUploading")}
                  value={ms(res.loadedUpMs)}
                  sub={plus(b.upMs)}
                  color="var(--accent-amber)"
                />
              </div>
              {(res.downMbps || res.upMbps) && (
                <p className="mt-2 text-[13px] text-t2">
                  {tr("ui.pages_network_bufferbloatWizard.measuredDuringTheTestAbout")}{" "}
                  {res.downMbps?.toFixed(0) ?? "-"}{" "}{tr("ui.pages_network_bufferbloatWizard.mbpsDown")}{" "}
                  {res.upMbps?.toFixed(1) ?? "-"}{" "}{tr("ui.pages_network_bufferbloatWizard.mbpsUpAShortTest")}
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
                  {tr("ui.pages_network_bufferbloatWizard.otherAppsUploadingDuringThe")}
                </div>
                <p className="mb-2 text-[13px] text-t2">
                  {tr("ui.pages_network_bufferbloatWizard.theyFillTheSameQueue")}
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
                  {tr("ui.pages_network_bufferbloatWizard.openTrafficShaper")}
                </GlassButton>
              </div>
            )}
            <p className="text-[13px] text-t2">
              {tr("ui.pages_network_bufferbloatWizard.dataUsed")}{" "}{res.dataUsedMB}{" "}{tr("ui.pages_network_bufferbloatWizard.mb")}
            </p>
          </div>
        )}
      </Panel>

      {b?.grade && res && (
        <Panel
          title={isPoor(b.grade) ? tr("ui.pages_network_bufferbloatWizard.n3FixItOnYour") : tr("ui.pages_network_bufferbloatWizard.n3LooksGood")}
          className="xl:col-span-2"
        >
          {isPoor(b.grade) ? (
            <div className="space-y-3">
              <p className="text-[13px] text-t2">
                <Router size={14} className="mr-1 inline" aria-hidden />
                {tr("ui.pages_network_bufferbloatWizard.bufferbloatHappensInYourRouter")}
              </p>
              <ol className="list-decimal space-y-2 pl-5 text-[13px] text-t1">
                {routerGuide(res).map((step) => (
                  <li key={step}>{step}</li>
                ))}
              </ol>
              <p className="text-[13px] text-t2">
                {tr("ui.pages_network_bufferbloatWizard.onThisPcFocusMode")}
              </p>
            </div>
          ) : (
            <p className="text-[13px] text-t2">
              {b.grade === "B"
                ? tr("ui.pages_network_bufferbloatWizard.yourPingRisesByAbout", { worstMs: Math.round(b.worstMs) })
                : tr("ui.pages_network_bufferbloatWizard.yourPingBarelyRisesWhen", { grade: b.grade })}
            </p>
          )}
        </Panel>
      )}
    </div>
  );
}
