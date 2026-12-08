/** Sessions (Step 5): every detected game run is recorded while OTX.GNG runs (window or tray).
 *  Match report, "What happened" (Appendix B correlation rule), compare, export, and the game
 *  detection marks. */
import { tr } from "../i18n";
import "../i18n/ui/pages_sessions";
import { Download, History, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../backend";
import type { MatchRecord } from "../backend/generated/MatchRecord";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import { PageHeader, Panel } from "../components/ui";
import { ConfirmDialog, EmptyState, GlassBadge, GlassButton, GlassToggle, LiveChart, StatTile, StatusBadge } from "../design-system";
import { compareSessions, sessionLabel } from "../lib/sessions";
import { VerdictCard } from "../components/VerdictCard";
import { timeAgo } from "../lib/format";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const fmt = (v: number | null | undefined, d = 0) => (v === null || v === undefined ? null : v.toFixed(d));

export function Sessions() {
  const [list, setList] = useState<MatchSummary[] | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [rec, setRec] = useState<MatchRecord | null>(null);
  const [other, setOther] = useState<number | null>(null);
  const [otherRec, setOtherRec] = useState<MatchRecord | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const version = useLive((s) => s.sessionsVersion);
  const running = useLive((s) => s.runningGame);
  const recording = useSettings((s) => s.recordSessions);
  const toast = useUi((s) => s.toast);

  useEffect(() => {
    void backend.listSessions().then((l) => {
      setList(l);
      setSel((cur) => (cur !== null && l.some((x) => x.id === cur) ? cur : (l[0]?.id ?? null)));
    });
  }, [version]);

  useEffect(() => {
    setRec(null);
    setOther(null);
    if (sel !== null) void backend.getSession(sel).then(setRec);
  }, [sel]);

  useEffect(() => {
    setOtherRec(null);
    if (other !== null) void backend.getSession(other).then(setOtherRec);
  }, [other]);

  const sameGame = useMemo(() => (rec && list ? list.filter((x) => x.gameId === rec.summary.gameId && x.id !== rec.summary.id) : []), [rec, list]);

  const exportAs = async (format: "json" | "csv" | "html") => {
    if (sel === null) return;
    try {
      const where = await backend.exportSession(sel, format);
      toast({ tone: "ok", title: tr("ui.pages_sessions.exportedAs", { v: format.toUpperCase() }), body: where });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_sessions.exportFailed"), body: String(e) });
    }
  };

  const remove = async () => {
    setConfirmDelete(false);
    if (sel === null) return;
    await backend.deleteSession(sel);
    useLive.getState().bumpSessions();
  };

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_sessions.sessions")}
        subtitle={tr("ui.pages_sessions.everyGameRunIsRecorded")}
        actions={
          running && recording ? (
            <StatusBadge status="busy">{tr("ui.pages_sessions.recording")}{" "}{running.exe}</StatusBadge>
          ) : !recording ? (
            <StatusBadge status="off">{tr("ui.pages_sessions.recordingIsOff")}</StatusBadge>
          ) : undefined
        }
      />

      {list === null ? (
        <p className="text-t2">{tr("ui.pages_sessions.loadingSessions")}</p>
      ) : list.length === 0 ? (
        <EmptyState icon={<History size={22} aria-hidden />} title={tr("ui.pages_sessions.noSessionsYet")}>
          {tr("ui.pages_sessions.playAGameWithOtx")}
        </EmptyState>
      ) : (
        <div className="grid gap-5 xl:grid-cols-[300px_minmax(0,1fr)]">
          <Panel title={tr("ui.pages_sessions.recent")} pad={false} className="self-start">
            <ul className="max-h-[70vh] overflow-y-auto p-2" aria-label={tr("ui.pages_sessions.recordedSessions")}>
              {list.map((s) => (
                <li key={s.id}>
                  <button
                    type="button"
                    onClick={() => setSel(s.id)}
                    aria-current={s.id === sel ? "true" : undefined}
                    className={`w-full rounded-[12px] px-3 py-2 text-left transition-colors hover:bg-white/[0.06] ${s.id === sel ? "bg-white/[0.08]" : ""}`}
                  >
                    <span className="block truncate font-medium text-t1">{s.name}</span>
                    <span className="block text-[12px] text-t2">{sessionLabel(s)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </Panel>

          {rec ? (
            <Report
              rec={rec}
              sameGame={sameGame}
              other={other}
              setOther={setOther}
              otherRec={otherRec}
              onExport={(f) => void exportAs(f)}
              onDelete={() => setConfirmDelete(true)}
            />
          ) : (
            <p className="text-t2">{tr("ui.pages_sessions.loadingReport")}</p>
          )}
        </div>
      )}

      <Detection />

      <ConfirmDialog
        open={confirmDelete}
        title={tr("ui.pages_sessions.deleteThisSession")}
        changes={rec ? [`${rec.summary.name}, ${timeAgo(rec.summary.startedMs)}`] : []}
        changesTitle="This report will be deleted for good:"
        confirmLabel={tr("ui.pages_sessions.delete")}
        destructive
        onConfirm={() => void remove()}
        onCancel={() => setConfirmDelete(false)}
      />
    </div>
  );
}

function Report({
  rec,
  sameGame,
  other,
  setOther,
  otherRec,
  onExport,
  onDelete,
}: {
  rec: MatchRecord;
  sameGame: MatchSummary[];
  other: number | null;
  setOther: (id: number | null) => void;
  otherRec: MatchRecord | null;
  onExport: (f: "json" | "csv" | "html") => void;
  onDelete: () => void;
}) {
  const s = rec.summary;
  const cpu = rec.samples.map((x) => x.cpu);
  const gpu = rec.samples.map((x) => x.gpu ?? 0);
  // A lost reply keeps the previous value on the chart instead of a fake drop to 0 ms.
  let lastPing = 0;
  const ping = rec.samples.map((x) => (lastPing = x.pingMs ?? lastPing));
  const hasGpu = rec.samples.some((x) => x.gpu !== null);
  const hasPing = rec.samples.some((x) => x.pingMs !== null);
  const notEnough = tr("ui.pages_sessions.notEnoughFrames");

  return (
    <div className="min-w-0 space-y-5">
      <Panel
        title={s.name}
        right={
          <div className="flex flex-wrap gap-2">
            {(["html", "csv", "json"] as const).map((f) => (
              <GlassButton key={f} size="sm" icon={<Download size={14} aria-hidden />} onClick={() => onExport(f)}>
                {f.toUpperCase()}
              </GlassButton>
            ))}
            <GlassButton size="sm" kind="ghost" icon={<Trash2 size={14} aria-hidden />} onClick={onDelete}>
              {tr("ui.pages_sessions.delete")}
            </GlassButton>
          </div>
        }
      >
        <p className="mb-4 text-[13px] text-t2">
          {s.exe} · {sessionLabel(s)} · {s.frames.toLocaleString()}{" "}{tr("ui.pages_sessions.framesAfterA2S")}
        </p>
        {s.frameNote && <p className="mb-4 text-[13px] text-warn">{s.frameNote}</p>}
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 2xl:grid-cols-6">
          <StatTile label={tr("ui.pages_sessions.averageFps")} value={fmt(s.avgFps)} />
          <StatTile label={tr("ui.pages_sessions.n1Low")} value={s.low1Fps === null ? null : fmt(s.low1Fps)} hint={s.low1Fps === null ? tr("ui.pages_sessions.needs1000", { notEnough: notEnough }) : undefined} />
          <StatTile label={tr("ui.pages_sessions.n01Low")} value={s.low01Fps === null ? null : fmt(s.low01Fps)} hint={s.low01Fps === null ? tr("ui.pages_sessions.needs10000", { notEnough: notEnough }) : undefined} />
          <StatTile label={tr("ui.pages_sessions.p99FrameTime")} value={fmt(s.p99Ms, 1)} unit="ms" />
          <StatTile label={tr("ui.pages_sessions.stutters")} value={s.stutters} color="var(--danger)" />
          <StatTile
            label={s.pingTargetKind === "ispHop" ? tr("ui.pages_sessions.pingIspHop") : tr("ui.pages_sessions.ping")}
            value={fmt(s.pingMedianMs)}
            unit="ms"
            color="var(--info)"
            hint={s.pingTargetKind === "ispHop" ? tr("ui.pages_sessions.theGameServerDidNot") : s.pingTarget ? tr("ui.pages_sessions.gameServerIcmp", { pingTarget: s.pingTarget }) : tr("ui.pages_sessions.noServerAddressWasSeen")}
          />
        </div>
      </Panel>

      {rec.verdict && (
        <Panel title={tr("ui.pages_sessions.bottleneck")} help={tr("ui.pages_sessions.rulesOverTheWholeSession")}>
          <VerdictCard verdict={rec.verdict} />
        </Panel>
      )}

      <Panel title={tr("ui.pages_sessions.frameTimes")} help={tr("ui.pages_sessions.timeBetweenTheGameS")}>
        <FrameChart points={rec.frameChart} stutters={rec.stutterMs} durationMs={s.durationMs} />
      </Panel>

      <div className="grid gap-5 lg:grid-cols-2">
        <Panel title={tr("ui.pages_sessions.cpuAndGpu")}>
          <LiveChart
            ariaLabel={tr("ui.pages_sessions.cpuAndGpuUseOver")}
            max={100}
            series={[{ values: cpu, color: "var(--rgb-green)", fill: true, label: tr("ui.pages_sessions.cpu") }, ...(hasGpu ? [{ values: gpu, color: "var(--rgb-cyan)", label: tr("ui.pages_sessions.gpu") }] : [])]}
          />
        </Panel>
        <Panel title={tr("ui.pages_sessions.ping")}>
          {hasPing ? <LiveChart ariaLabel={tr("ui.pages_sessions.pingOverTheSession")} series={[{ values: ping, color: "var(--rgb-amber)", label: "ms" }]} /> : <p className="text-t2">{tr("ui.pages_sessions.noPingRepliesWereRecorded")}</p>}
        </Panel>
      </div>

      <Panel title={tr("ui.pages_sessions.whatHappened")} help={tr("ui.pages_sessions.reportedAsLikelyRelatedOnly")}>
        {rec.whatHappened.length === 0 ? (
          <p className="text-t2">{s.stutters === 0 ? tr("ui.pages_sessions.noStuttersInThisSession") : tr("ui.pages_sessions.nothingInTheBackgroundLined")}</p>
        ) : (
          <ul className="space-y-2">
            {rec.whatHappened.map((w) => (
              <li key={`${w.kind}:${w.process}`} className="flex items-start gap-3">
                <GlassBadge tone={w.likely ? "warn" : "neutral"}>{w.likely ? tr("ui.pages_sessions.likelyRelated") : tr("ui.pages_sessions.coincidence")}</GlassBadge>
                <span className="text-t1">{w.text}</span>
              </li>
            ))}
          </ul>
        )}
      </Panel>

      <div className="grid gap-5 lg:grid-cols-2">
        <Panel title={tr("ui.pages_sessions.whatOtxGngChanged")}>
          {rec.changes.length === 0 ? (
            <p className="text-t2">{tr("ui.pages_sessions.nothingGameModeWasNot")}</p>
          ) : (
            <ul className="space-y-1 text-[13px] text-t1">
              {rec.changes.map((c) => (
                <li key={c}>• {c}</li>
              ))}
            </ul>
          )}
        </Panel>
        <Panel title={tr("ui.pages_sessions.backgroundTimeline")}>
          {rec.events.length === 0 ? (
            <p className="text-t2">{tr("ui.pages_sessions.nothingBusyInTheBackground")}</p>
          ) : (
            <ul className="max-h-56 space-y-1 overflow-y-auto text-[13px]" aria-label={tr("ui.pages_sessions.backgroundEvents")} tabIndex={0}>
              {rec.events.slice(0, 300).map((e, i) => (
                <li key={i} className="flex gap-3">
                  <span className="num w-14 shrink-0 text-right text-t2">{Math.round(e.tMs / 1000)} s</span>
                  <span className="text-t1">{e.process}</span>
                  <span className="truncate text-t2">{e.detail}</span>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      </div>

      <Panel
        title={tr("ui.pages_sessions.compare")}
        right={
          <GlassButton size="sm" kind="ghost" onClick={() => useUi.getState().go("benchmark", `sessions:${s.gameId}`)}>
            {tr("ui.pages_sessions.compareSeveralInBenchmarkLab")}
          </GlassButton>
        }
      >
        {sameGame.length === 0 ? (
          <p className="text-t2">{tr("ui.pages_sessions.play")}{" "}{s.name}{" "}{tr("ui.pages_sessions.againToCompareTwoSessions")}</p>
        ) : (
          <>
            <label className="mb-3 flex items-center gap-3 text-sm text-t2">
              {tr("ui.pages_sessions.compareWith")}
              <select className="otx-input max-w-xs" value={other ?? ""} onChange={(e) => setOther(e.target.value ? Number(e.target.value) : null)}>
                <option value="">{tr("ui.pages_sessions.chooseASession")}</option>
                {sameGame.map((x) => (
                  <option key={x.id} value={x.id}>
                    {sessionLabel(x)}
                  </option>
                ))}
              </select>
            </label>
            {otherRec && (
              <>
                <p className="mb-3 text-[13px] text-warn">{tr("ui.pages_sessions.oneSessionEachNotA")}</p>
                <table className="w-full text-sm" aria-label={tr("ui.pages_sessions.sessionComparison")}>
                  <thead>
                    <tr className="text-left text-t2">
                      <th className="py-1 font-medium">{tr("ui.pages_sessions.metric")}</th>
                      <th className="py-1 text-right font-medium">{tr("ui.pages_sessions.thisSession")}</th>
                      <th className="py-1 text-right font-medium">{tr("ui.pages_sessions.other")}</th>
                      <th className="py-1 text-right font-medium">{tr("ui.pages_sessions.difference")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {compareSessions(s, otherRec.summary).map((r) => (
                      <tr key={r.label} className="border-t border-white/[0.06]">
                        <td className="py-1.5 text-t1">{r.label}</td>
                        <td className="num py-1.5 text-right">{r.a}</td>
                        <td className="num py-1.5 text-right">{r.b}</td>
                        <td className={`num py-1.5 text-right ${r.tone === "good" ? "text-ok" : r.tone === "bad" ? "text-live" : "text-t2"}`}>{r.diff}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </>
            )}
          </>
        )}
      </Panel>
    </div>
  );
}

/** Frame times with stutter markers (SVG; the canvas chart has no markers). */
function FrameChart({ points, stutters, durationMs }: { points: [number, number][]; stutters: number[]; durationMs: number }) {
  if (points.length === 0) return <p className="text-t2">{tr("ui.pages_sessions.noFrameData")}</p>;
  const w = 1000;
  const h = 180;
  const top = Math.min(200, Math.max(...points.map((p) => p[1]))) * 1.1;
  const x = (t: number) => (t / Math.max(1, durationMs)) * w;
  const y = (v: number) => h - (Math.min(v, top) / top) * h;
  const d = points.map((p, i) => `${i ? "L" : "M"}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join(" ");
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="h-[180px] w-full" preserveAspectRatio="none" role="img" aria-label={tr("ui.pages_sessions.frameTimesStuttersMarked", { length: stutters.length })}>
      {stutters.map((t) => (
        <line key={t} x1={x(t)} x2={x(t)} y1={0} y2={h} stroke="rgb(var(--rgb-red))" strokeOpacity={0.45} vectorEffect="non-scaling-stroke" />
      ))}
      <path d={d} fill="none" stroke="rgb(var(--rgb-green))" strokeWidth={1.4} vectorEffect="non-scaling-stroke" />
      <text x={6} y={14} fill="var(--text-2)" fontSize={12}>
        {top.toFixed(0)} ms
      </text>
    </svg>
  );
}

/** "This is a game" / "Not a game" marks, and recording settings. */
function Detection() {
  const s = useSettings();
  const [exe, setExe] = useState("");
  const marks = Object.entries(s.userMarks).sort(([a], [b]) => a.localeCompare(b));
  const valid = /^[\w .()-]+\.exe$/i.test(exe.trim());
  const mark = (name: string, game: boolean | null) => {
    const next = { ...s.userMarks };
    if (game === null) delete next[name];
    else next[name] = game;
    s.set("userMarks", next);
  };
  return (
    <div className="mt-5 grid gap-5 lg:grid-cols-2">
      <Panel title={tr("ui.pages_sessions.gameDetection")} help={tr("ui.pages_sessions.otxGngDetectsGamesFrom")}>
        <form
          className="mb-3 flex flex-wrap gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (valid) {
              mark(exe.trim().toLowerCase(), true);
              setExe("");
            }
          }}
        >
          <input className="otx-input max-w-xs flex-1" aria-label={tr("ui.pages_sessions.programFileName")} placeholder="game.exe" value={exe} onChange={(e) => setExe(e.target.value)} />
          <GlassButton size="sm" type="submit" disabled={!valid}>
            {tr("ui.pages_sessions.thisIsAGame")}
          </GlassButton>
          <GlassButton
            size="sm"
            kind="ghost"
            disabled={!valid}
            onClick={() => {
              mark(exe.trim().toLowerCase(), false);
              setExe("");
            }}
          >
            {tr("ui.pages_sessions.notAGame")}
          </GlassButton>
        </form>
        {marks.length === 0 ? (
          <p className="text-[13px] text-t2">{tr("ui.pages_sessions.noMarksYetYouCan")}</p>
        ) : (
          <ul className="space-y-1" aria-label={tr("ui.pages_sessions.yourMarks")}>
            {marks.map(([name, game]) => (
              <li key={name} className="flex items-center justify-between gap-3 text-sm">
                <span className="text-t1">{name}</span>
                <span className="flex items-center gap-2">
                  <GlassBadge tone={game ? "ok" : "neutral"}>{game ? tr("ui.pages_sessions.game") : tr("ui.pages_sessions.notAGame")}</GlassBadge>
                  <GlassButton size="sm" kind="ghost" onClick={() => mark(name, null)}>
                    {tr("ui.pages_sessions.remove")}
                  </GlassButton>
                </span>
              </li>
            ))}
          </ul>
        )}
      </Panel>
      <Panel title={tr("ui.pages_sessions.recording")}>
        <div className="space-y-4">
          <div className="flex items-start justify-between gap-6">
            <div>
              <div className="font-medium text-t1">{tr("ui.pages_sessions.recordGameSessions")}</div>
              <div className="text-[13px] text-t2">{tr("ui.pages_sessions.frameTimesCpuGpuMemory")}</div>
            </div>
            <GlassToggle label={tr("ui.pages_sessions.recordGameSessions")} checked={s.recordSessions} onChange={(v) => s.set("recordSessions", v)} />
          </div>
          <div className="flex flex-wrap gap-4 text-sm text-t2">
            <label className="flex items-center gap-2">
              {tr("ui.pages_sessions.keepTheNewest")}
              <input type="number" min={5} max={1000} className="otx-input w-20" value={s.sessionsMax} onChange={(e) => s.set("sessionsMax", Math.max(5, Math.min(1000, Number(e.target.value) || 100)))} />
              sessions
            </label>
            <label className="flex items-center gap-2">
              {tr("ui.pages_sessions.andAtMost")}
              <input type="number" min={20} max={5000} className="otx-input w-24" value={s.sessionsMaxMb} onChange={(e) => s.set("sessionsMaxMb", Math.max(20, Math.min(5000, Number(e.target.value) || 200)))} />
              MB
            </label>
          </div>
        </div>
      </Panel>
    </div>
  );
}
