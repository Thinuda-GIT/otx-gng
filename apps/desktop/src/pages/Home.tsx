import { tr } from "../i18n";
import "../i18n/ui/pages_home";
import { AnimatePresence, animate, motion, useMotionValue, useTransform } from "motion/react";
import { RotateCcw, Square, Timer, Zap } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../backend";
import { isTauri } from "../lib/tauri";
import type { BoostStep, ChangeRecord, Game } from "../backend/types";
import { Divider, GameTile, PageHeader, Panel, Stat, ToggleRow } from "../components/ui";
import { ConfirmDialog, Glass, GlassBadge, GlassButton, GlassGauge, GlassSelect, GlassTooltip, Sparkline, spring, StatTile, StatusBadge, Stepper } from "../design-system";
import { nextPhase, stepState, topFindings, type BoostEvent, type BoostPhase } from "../lib/boostFlow";
import { elapsed } from "../shell/TopBar";
import { revertEverything, setFocus } from "../lib/actions";
import { setGameTint } from "../lib/dom";
import { formatGB, formatMs, timeAgo } from "../lib/format";
import { healthFromSample } from "../lib/healthScore";
import { sessionLabel } from "../lib/sessions";
import { summarize } from "../lib/checkup";
import { useCheckup } from "../store/checkup";
import { analyzeBottleneck, liveWindow } from "../lib/bottleneck";
import { VerdictCard } from "../components/VerdictCard";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";
import { DEFAULT_PROFILE } from "../store/profiles";

const FALLBACK_GAME: Game = { id: "", name: "", launcher: "manual", canPlay: false, launchNote: null, hasArt: false, exe: "", installPath: "", sizeGB: 0, lastPlayed: null, tint: "30 242 160", antiCheat: null, engine: "other", profile: DEFAULT_PROFILE };

/** The hero's look: the Boost phase, plus "game" for Ready while a game runs. */
type OrbState = BoostPhase | "game";

export function Home() {
  const go = useUi((s) => s.go);
  const toast = useUi((s) => s.toast);
  const logActivity = useUi((s) => s.logActivity);
  const activity = useUi((s) => s.activity);
  const latest = useLive((s) => s.latest);
  const history = useLive((s) => s.history);
  const system = useLive((s) => s.system);
  const simulateGameId = useSettings((s) => (isTauri() ? null : s.simulateGameId));
  const ramAutoClean = useSettings((s) => s.ramAutoClean);
  const dryRun = useSettings((s) => s.dryRun);
  const setSetting = useSettings((s) => s.set);

  const [games, setGames] = useState<Game[]>([]);
  const [target, setTarget] = useState<string>("none");
  const [steps, setSteps] = useState<BoostStep[]>([]);
  const [phase, setPhase] = useState<BoostPhase>("ready");
  const fire = (ev: BoostEvent) => setPhase((p) => nextPhase(p, ev));
  const boostSince = useLive((s) => s.boostSince);
  const setBoostSince = useLive((s) => s.setBoostSince);
  const [freed, setFreed] = useState(0);
  const [changes, setChanges] = useState<ChangeRecord[]>([]);
  const [confirmRevert, setConfirmRevert] = useState(false);
  const [now, setNow] = useState(() => Date.now());
  const paused = useLive((s) => s.paused);
  const [focusOn, setFocusOn] = useState(false);

  const realGame = useLive((s) => s.runningGame);
  // Memoised: a new object on every render would re-run the tint effect below on every render.
  const running = useMemo(
    () =>
      games.find((g) => g.id === simulateGameId) ??
      (realGame ? games.find((g) => g.id === realGame.gameId) ?? { ...(games[0] ?? FALLBACK_GAME), id: realGame.gameId, name: realGame.exe.replace(/\.exe$/i, ""), exe: realGame.exe, antiCheat: null } : null),
    [games, simulateGameId, realGame],
  );

  const refreshChanges = () => void backend.getChanges().then(setChanges);
  useEffect(() => {
    void backend.getGames().then(setGames);
    refreshChanges();
  }, []);

  useEffect(() => {
    setGameTint(running?.tint ?? null);
    if (running) setTarget(running.id);
    return () => setGameTint(null);
  }, [running]);

  // The Core's watchdog reverts when the game closes; mirror that here.
  useEffect(() => {
    if (!realGame && !simulateGameId) fire("gameClosed");
  }, [realGame, simulateGameId]);
  // Boost timer: once a second while Active and visible.
  useEffect(() => {
    if (phase !== "active" || paused) return;
    const h = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(h);
  }, [phase, paused]);

  const state: OrbState = phase === "ready" && running ? "game" : phase;
  const sessionChanges = changes.filter((c) => c.temporary);

  const runBoost = async () => {
    if (phase !== "ready" && phase !== "dry") return;
    fire("start");
    setFreed(0);
    const gameId = target === "none" ? null : target;
    const g = games.find((x) => x.id === gameId);
    try {
      const res = await backend.boost(gameId, setSteps);
      setFreed(res.freedMB);
      refreshChanges();
      if (res.dryRun) {
        fire("appliedDry");
        toast({ tone: "warn", title: tr("ui.pages_home.dryRunNothingChanged"), body: tr("ui.pages_home.turnOffDryRunIn") });
        return;
      }
      fire("applied");
      setBoostSince(Date.now());
      setNow(Date.now());
      toast({ tone: "ok", title: g ? tr("ui.pages_home.boostActiveFor", { name: g.name }) : tr("ui.pages_home.tuneUpActive"), body: tr("ui.pages_home.everythingRevertsWhenTheSession") });
      logActivity(g ? tr("ui.pages_home.boostAppliedFor", { name: g.name }) : tr("ui.pages_home.quickTuneUp"));
    } catch (e) {
      fire("failed");
      toast({ tone: "error", title: tr("ui.pages_home.boostCouldNotStart"), body: String(e) });
    }
  };

  const endBoost = async () => {
    fire("end");
    try {
      await backend.endBoost();
      logActivity(tr("ui.pages_home.boostEndedSessionChangesReverted"));
    } finally {
      setBoostSince(null);
      fire("reverted");
      setSteps([]);
      refreshChanges();
    }
  };

  const checkupLast = useCheckup((s) => s.last);
  const checkupCounts = useMemo(() => (checkupLast ? summarize(checkupLast.findings, true) : null), [checkupLast]);
  const health = useMemo(() => {
    if (!latest || !system) return null;
    return healthFromSample(latest, system, !!running, checkupCounts);
    // Recompute every 5 samples so the ring is calm, not jittery
    // eslint-disable-next-line react-hooks/exhaustive-deps -- deliberately keyed on every 5th sample, not on `latest`
  }, [Math.floor(history.length / 5), system, running, checkupCounts]);

  const findings = useMemo(() => topFindings(health), [health]);
  // Live verdict for the active game card, recomputed every 5 samples like the Health Score.
  const liveVerdict = useMemo(
    () => (running ? analyzeBottleneck(liveWindow(useLive.getState().history, 30)) : null),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed on every 5th sample on purpose
    [Math.floor(history.length / 5), running],
  );

  const scoreColor = !health ? "var(--rgb-green)" : health.score >= 75 ? "var(--rgb-green)" : health.score >= 50 ? "var(--rgb-amber)" : "var(--rgb-red)";

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_home.home")}
        subtitle={tr("ui.pages_home.oneClickPreparesYourPc")}
        tier={0}
        actions={
          <GlassButton icon={<Timer size={16} />} onClick={() => go("benchmark")}>
            {tr("ui.pages_home.benchmarkLab")}
          </GlassButton>
        }
      />

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.25fr_1fr]">
        {/* Boost orb */}
        <Glass className="relative flex flex-col items-center overflow-hidden p-7" variant="clear">
          <div className="mb-2 flex w-full items-center justify-between">
            <h2 className="otx-section-title">{tr("ui.pages_home.boost")}</h2>
            <GlassSelect
              label={tr("ui.pages_home.gameToBoost")}
              value={target}
              onChange={setTarget}
              options={[{ value: "none", label: tr("ui.pages_home.noGameGeneralTuneUp") }, ...games.map((g) => ({ value: g.id, label: g.name }))]}
            />
          </div>
          {dryRun && (
            <div className="mb-1">
              <StatusBadge status="warn" title={tr("ui.pages_home.dryRunIsOnBoost")}>
                {tr("ui.pages_home.dryRun")}
              </StatusBadge>
            </div>
          )}
          <BoostOrb state={state} freed={freed} onClick={() => void (phase === "active" ? endBoost() : runBoost())} />
          {phase === "active" && (
            <div className="mb-2 flex w-full max-w-md flex-col items-center gap-3">
              <div className="flex flex-wrap items-center justify-center gap-2 text-sm text-t2">
                <span className="num text-t1" aria-label={tr("ui.pages_home.boostActiveFor2")}>
                  {elapsed(now - (boostSince ?? now))}
                </span>
                <span aria-hidden>·</span>
                <span>
                  {sessionChanges.length} {sessionChanges.length === 1 ? "change" : "changes"}
                </span>
                {latest && (
                  <>
                    <span aria-hidden>·</span>
                    <span className="num">CPU {latest.cpu.toFixed(0)}%</span>
                    <span className="num">GPU {latest.gpu.d3.toFixed(0)}%</span>
                    <span className="num">RAM {formatGB(latest.ram.usedMB)}</span>
                  </>
                )}
              </div>
              <GlassButton kind="secondary" size="sm" icon={<Square size={13} aria-hidden />} onClick={() => void endBoost()}>
                {tr("ui.pages_home.endBoostAndRevert")}
              </GlassButton>
            </div>
          )}
          <div className="mt-4 w-full max-w-md">
            {steps.length === 0 ? (
              <p className="text-center text-t2">
                {tr("ui.pages_home.givesTheGamePriorityCalms")}
              </p>
            ) : (
              <div aria-live="polite">
                <Stepper label={tr("ui.pages_home.boostSteps")} steps={steps.map((x) => ({ label: x.label, state: stepState(x.status), detail: x.detail }))} />
              </div>
            )}
          </div>
        </Glass>

        {/* Health score */}
        <Panel title={tr("ui.pages_home.pcHealthScore")} help={tr("ui.pages_home.builtOnlyFromMeasuredValues")}>
          {health ? (
            <div className="flex flex-col items-center gap-5 sm:flex-row sm:items-start">
              <GlassGauge value={health.score} color={scoreColor} label={tr("ui.pages_home.outOf100")} />
              <ul className="w-full flex-1 space-y-2.5">
                {health.factors.map((f) => (
                  <li key={f.id}>
                    <div className="flex items-center justify-between gap-2 text-sm">
                      <span className="flex items-center gap-1.5 text-t1">
                        {f.label}
                        <GlassTooltip text={tr("ui.pages_home.measuredWeight", { explain: f.explain, value: f.value, weight: f.weight })} />
                      </span>
                      <span className="num text-t2">{f.score}</span>
                    </div>
                    <div className="otx-progress mt-1">
                      <span style={{ width: `${f.score}%`, background: f.score >= 75 ? undefined : f.score >= 50 ? "var(--accent-amber)" : "var(--accent-red)" }} />
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            <div className="flex h-48 items-center justify-center text-t2">{tr("ui.pages_home.measuring")}</div>
          )}
          {findings.length > 0 && (
            <div className="mt-5">
              <h3 className="mb-2 text-[13px] font-semibold uppercase tracking-wider text-t2">{tr("ui.pages_home.topFindings")}</h3>
              <ul className="space-y-2">
                {findings.map((f) => (
                  <li key={f.id} className="flex items-center gap-3 text-sm">
                    <StatusBadge status={f.score < 50 ? "error" : "warn"}>{f.score}</StatusBadge>
                    <span className="min-w-0 flex-1 truncate text-t1">
                      {f.label}: <span className="text-t2">{f.value}</span>
                    </span>
                    <button type="button" className="shrink-0 text-[13px] font-medium text-[var(--accent)] hover:underline" onClick={() => go(f.go.page, f.go.tab)}>
                      {f.go.text}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </Panel>
      </div>

      {/* Telemetry rail */}
      <div className="mt-5 grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5" aria-label={tr("ui.pages_home.liveTelemetry")} role="group">
        <StatTile label="CPU" value={latest ? latest.cpu.toFixed(0) : null} unit="%" spark={history.map((m) => m.cpu)} />
        <StatTile label="GPU" value={latest ? latest.gpu.d3.toFixed(0) : null} unit="%" color="var(--accent-violet)" spark={history.map((m) => m.gpu.d3)} />
        <StatTile label={tr("ui.pages_home.ramInUse")} value={latest ? (latest.ram.usedMB / 1024).toFixed(1) : null} unit="GB" color="var(--accent-cyan)" spark={history.map((m) => m.ram.usedMB)} />
        <StatTile label={tr("ui.pages_home.diskActive")} value={latest?.disk.activePct != null ? latest.disk.activePct.toFixed(0) : null} unit="%" color="var(--accent-amber)" spark={history.map((m) => m.disk.activePct ?? 0)} />
        <StatTile label={tr("ui.pages_home.ping")} value={latest?.ping ? latest.ping.ms.toFixed(0) : null} unit="ms" color="var(--info)" hint={latest?.ping ? undefined : tr("ui.pages_home.noGameServerYet")} spark={history.map((m) => m.ping?.ms ?? 0)} />
      </div>

      {/* Active game HUD */}
      <div className="mt-5 grid grid-cols-1 gap-5 xl:grid-cols-[1.25fr_1fr]">
        <Glass
          className={`p-6 ${running ? "edge-pulse" : ""}`}
          style={{ ["--hud" as string]: state === "boosting" ? "var(--rgb-red)" : running ? "var(--rgb-green)" : "var(--rgb-amber)" }}
          tint={running?.tint}
        >
          <span className="hud-corners" aria-hidden />
          <div className="mb-4 flex items-center justify-between">
            <h2 className="otx-section-title">{tr("ui.pages_home.activeGame")}</h2>
            {running ? <GlassBadge tone="ok">{tr("ui.pages_home.running")}</GlassBadge> : <GlassBadge tone="neutral">{tr("ui.pages_home.waitingForAGame")}</GlassBadge>}
          </div>
          {running && latest ? (
            <div className="flex flex-col gap-5">
              <div className="flex items-center gap-4">
                <GameTile name={running.name} tint={running.tint} size={52} />
                <div>
                  <div className="font-head text-2xl font-bold">{running.name}</div>
                  <div className="text-[13px] text-t2">
                    {realGame?.reason ? tr("ui.pages_home.detected", { reason: realGame.reason }) : ""}{tr("ui.pages_home.antiCheat")}{" "}{running.antiCheat ?? "none"}
                  </div>
                  {realGame && (
                    <button
                      type="button"
                      className="mt-1 text-[13px] font-medium text-[var(--accent)] hover:underline"
                      onClick={() => {
                        const marks = { ...useSettings.getState().userMarks, [realGame.exe.toLowerCase()]: false };
                        setSetting("userMarks", marks);
                      }}
                    >
                      {tr("ui.pages_home.notAGameStopTreating")}{" "}{realGame.exe}{" "}{tr("ui.pages_home.asOne")}
                    </button>
                  )}
                </div>
              </div>
              <div className="grid grid-cols-3 gap-4 md:grid-cols-6">
                <Stat label={tr("ui.pages_home.ping")} value={latest.ping ? formatMs(latest.ping.ms) : "-"} color="var(--accent-cyan)" />
                <Stat label={tr("ui.pages_home.jitter")} value={latest.ping ? formatMs(latest.ping.jitter, 1) : "-"} />
                <Stat label={tr("ui.pages_home.loss")} value={latest.ping ? `${latest.ping.loss.toFixed(1)}%` : "-"} />
                <Stat label="CPU" value={`${latest.cpu.toFixed(0)}%`} />
                <Stat label="GPU" value={`${latest.gpu.d3.toFixed(0)}%`} color="var(--accent-violet)" />
                <Stat label="RAM" value={formatGB(latest.ram.usedMB)} />
              </div>
              {liveVerdict && (
                <div className="glass glass--clear p-3" style={{ ["--radius" as string]: "16px" }}>
                  <div className="mb-1 text-[12px] uppercase tracking-wide text-t2">{tr("ui.pages_home.liveBottleneckLast30S")}</div>
                  <VerdictCard verdict={liveVerdict} compact />
                </div>
              )}
              <div className="grid grid-cols-2 gap-4">
                <div className="glass glass--clear p-3" style={{ ["--radius" as string]: "16px" }}>
                  <Stat label={tr("ui.pages_home.fpsAvg")} value={latest.fps ? latest.fps.avg.toFixed(0) : tr("ui.pages_home.captureOff")} sub={tr("ui.pages_home.benchmarkCapture")} />
                  <Sparkline values={history.map((m) => m.fps?.avg ?? 0)} color="var(--rgb-green)" />
                </div>
                <div className="glass glass--clear p-3" style={{ ["--radius" as string]: "16px" }}>
                  <Stat label={tr("ui.pages_home.n1Low")} value={latest.fps ? latest.fps.low1.toFixed(0) : "-"} sub={tr("ui.pages_home.slowest1OfFrames")} />
                  <Sparkline values={history.map((m) => m.fps?.low1 ?? 0)} color="var(--rgb-cyan)" />
                </div>
              </div>
            </div>
          ) : (
            <div className="text-t2">
              {tr("ui.pages_home.startAGameFromThe")}
              <div className="mt-4 flex gap-2">
                <GlassButton onClick={() => go("library")}>{tr("ui.pages_home.openLibrary")}</GlassButton>
                <GlassButton kind="ghost" onClick={() => go("settings", "dev")}>
                  {tr("ui.pages_home.simulateAGamePreview")}
                </GlassButton>
              </div>
            </div>
          )}
        </Glass>

        <Panel title={tr("ui.pages_home.quickToggles")}>
          <ToggleRow
            label={tr("ui.pages_home.focusMode")}
            hint={tr("ui.pages_home.pausesOrLimitsNonGame")}
            checked={focusOn}
            onChange={(v) => {
              setFocusOn(v);
              void setFocus(v).then(refreshChanges);
            }}
          />
          <Divider />
          <ToggleRow label={tr("ui.pages_home.automaticRamCleanups")} hint={tr("ui.pages_home.runsWhenAGameStarts")} checked={ramAutoClean} onChange={(v) => setSetting("ramAutoClean", v)} />
          {!isTauri() && <Divider />}
          {!isTauri() && <ToggleRow
            label={tr("ui.pages_home.simulateARunningGame")}
            hint={tr("ui.pages_home.previewOnlyTestsTheHud")}
            checked={simulateGameId !== null}
            onChange={(v) => setSetting("simulateGameId", v ? (target !== "none" ? target : "valorant") : null)}
          />}
        </Panel>
      </div>

      <CheckupCard />
      <LastSession />

      {/* Changes + activity */}
      <div className="mt-5 grid grid-cols-1 gap-5 xl:grid-cols-[1.25fr_1fr]">
        <Panel
          title={tr("ui.pages_home.whatOtxGngChanged")}
          help={tr("ui.pages_home.everyChangeIsLoggedWith")}
          right={
            <GlassButton kind="destructive" size="sm" icon={<RotateCcw size={14} />} onClick={() => setConfirmRevert(true)} disabled={changes.length === 0}>
              {tr("ui.pages_home.revertEverything")}
            </GlassButton>
          }
        >
          {changes.length === 0 ? (
            <p className="text-t2">{tr("ui.pages_home.nothingChangedYourPcIs")}</p>
          ) : (
            <div className="space-y-4">
              {(
                [
                  [tr("ui.pages_home.thisSessionRevertsAutomatically"), changes.filter((c) => c.temporary)],
                  [tr("ui.pages_home.keptUntilYouUndoThem"), changes.filter((c) => !c.temporary)],
                ] as const
              )
                .filter(([, list]) => list.length > 0)
                .map(([heading, list]) => (
                  <section key={heading}>
                    <h3 className="mb-1 text-[12px] font-semibold uppercase tracking-wider text-t2">{heading}</h3>
                    <ul className="divide-y divide-white/[0.06]">
                      {list.map((c) => (
                        <li key={c.id} className="flex items-center gap-3 py-2.5">
                          <div className="min-w-0 flex-1">
                            <div className="text-t1">{c.title}</div>
                            <div className="truncate text-[13px] text-t2">
                              {c.detail} · {timeAgo(c.at)}
                            </div>
                          </div>
                          <GlassButton
                            size="sm"
                            kind="ghost"
                            aria-label={tr("ui.pages_home.undo", { title: c.title })}
                            onClick={() =>
                              void backend.revertChange(c.id).then(() => {
                                refreshChanges();
                                logActivity(tr("ui.pages_home.reverted", { title: c.title }));
                              })
                            }
                          >
                            {tr("ui.pages_home.undo2")}
                          </GlassButton>
                        </li>
                      ))}
                    </ul>
                  </section>
                ))}
            </div>
          )}
        </Panel>

        <Panel title={tr("ui.pages_home.recentActivity")}>
          {activity.length === 0 ? (
            <p className="text-t2">{tr("ui.pages_home.noActivityInThisSession")}</p>
          ) : (
            <ul className="space-y-2">
              {activity.slice(0, 8).map((a) => (
                <li key={a.id} className="flex justify-between gap-3 text-sm">
                  <span className="text-t1">{a.text}</span>
                  <span className="shrink-0 text-t2">{timeAgo(a.at)}</span>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      </div>

      <ConfirmDialog
        open={confirmRevert}
        title={tr("ui.pages_home.revertEverything2")}
        intro="OTX.GNG puts back the saved previous state of each item. Settings that need a reboot are restored on the next restart."
        changes={changes.map((c) => `${c.title} — ${c.detail}`)}
        changesTitle="These changes will be undone:"
        confirmLabel={tr("ui.pages_home.revertEverything")}
        destructive
        onCancel={() => setConfirmRevert(false)}
        onConfirm={() => {
          setConfirmRevert(false);
          void revertEverything().then(refreshChanges);
          setBoostSince(null);
          fire("revertedAll");
          setSteps([]);
        }}
      />
    </div>
  );
}

const ORB_LABEL: Record<OrbState, { title: string; sub: string; rgb: string }> = {
  ready: { title: "BOOST", sub: tr("ui.pages_home.ready"), rgb: "var(--rgb-green)" },
  game: { title: "BOOST", sub: tr("ui.pages_home.gameRunning"), rgb: "var(--rgb-cyan)" },
  boosting: { title: "BOOSTING", sub: tr("ui.pages_home.applyingSteps"), rgb: "var(--rgb-red)" },
  active: { title: "ACTIVE", sub: tr("ui.pages_home.clickToEnd"), rgb: "var(--rgb-green)" },
  reverting: { title: "REVERTING", sub: tr("ui.pages_home.undoingChanges"), rgb: "var(--rgb-amber)" },
  dry: { title: tr("ui.pages_home.dryRun"), sub: tr("ui.pages_home.nothingChanged"), rgb: "var(--rgb-amber)" },
};

function BoostOrb({ state, freed, onClick }: { state: OrbState; freed: number; onClick: () => void }) {
  const l = ORB_LABEL[state];
  const mv = useMotionValue(0);
  const freedText = useTransform(mv, (v) => `${Math.round(v)} MB`);
  useEffect(() => {
    if (state !== "active") return;
    mv.set(0);
    const c = animate(mv, freed, { duration: 1.2, ease: [0.2, 0.8, 0.2, 1] });
    return () => c.stop();
  }, [state, freed, mv]);

  return (
    <div className="relative my-4 flex h-[260px] w-[260px] items-center justify-center">
      {/* HUD rings */}
      <div className="orb-ring orb-ring--dash" style={{ ["--orb" as string]: l.rgb }} aria-hidden />
      <div className="orb-ring orb-ring--ticks" style={{ ["--orb" as string]: l.rgb }} aria-hidden />
      <div className="orb-ring orb-ring--arc" style={{ ["--orb" as string]: l.rgb }} aria-hidden />
      {/* outer glow */}
      <div className="absolute inset-0 rounded-full" style={{ background: `radial-gradient(circle, rgb(${l.rgb} / .28), transparent 66%)` }} aria-hidden />
      {/* ring sweep while boosting */}
      <AnimatePresence>
        {(state === "boosting" || state === "reverting") && (
          <motion.div
            key="sweep"
            className="absolute inset-3 rounded-full"
            style={{ background: `conic-gradient(from 0deg, transparent 0 70%, rgb(${l.rgb}) 100%)`, WebkitMask: "radial-gradient(circle, transparent 62%, #000 63%)", mask: "radial-gradient(circle, transparent 62%, #000 63%)" }}
            initial={{ opacity: 0, rotate: 0 }}
            animate={{ opacity: 1, rotate: 360 }}
            exit={{ opacity: 0 }}
            transition={{ rotate: { repeat: Infinity, duration: 1.1, ease: "linear" }, opacity: { duration: 0.2 } }}
            aria-hidden
          />
        )}
      </AnimatePresence>
      {/* particle burst when done */}
      <AnimatePresence>
        {state === "active" &&
          Array.from({ length: 14 }, (_, i) => {
            const a = (i / 14) * Math.PI * 2;
            return (
              <motion.span
                key={`p${i}`}
                className="absolute h-2 w-2 rounded-full"
                style={{ background: "var(--accent-green)", boxShadow: "0 0 10px var(--accent-green)" }}
                initial={{ x: 0, y: 0, opacity: 1, scale: 1 }}
                animate={{ x: Math.cos(a) * 150, y: Math.sin(a) * 150, opacity: 0, scale: 0.3 }}
                transition={{ duration: 0.9, ease: "easeOut" }}
                aria-hidden
              />
            );
          })}
      </AnimatePresence>
      <motion.button
        type="button"
        onClick={onClick}
        disabled={state === "boosting" || state === "reverting"}
        aria-busy={state === "boosting" || state === "reverting"}
        className="glass glass--tinted glass--lens relative flex h-[200px] w-[200px] cursor-pointer flex-col items-center justify-center disabled:cursor-wait"
        style={{ ["--tint" as string]: l.rgb, ["--radius" as string]: "999px", boxShadow: `0 0 60px -10px rgb(${l.rgb} / .7), inset 0 1px 0 rgb(255 255 255 / .4), inset 0 -10px 30px rgb(0 0 0 / .25)` }}
        whileHover={{ scale: 1.03 }}
        whileTap={{ scale: 0.95 }}
        transition={spring}
      >
        <Zap size={34} className="mb-1" aria-hidden />
        <span className="font-display text-[24px] tracking-[0.12em]">{l.title}</span>
        {state === "active" && freed > 0 ? <span className="text-sm text-t1"><motion.span className="num">{freedText}</motion.span> freed</span> : <span className="text-sm text-t2">{l.sub}</span>}
      </motion.button>
    </div>
  );
}

/** Last session card (Step 5): the newest saved report, with a link to Sessions. */
/** PC Checkup on Home (Step 7): what the last scan found, or an invitation to run one. */
function CheckupCard() {
  const last = useCheckup((s) => s.last);
  const go = useUi((s) => s.go);
  const counts = last ? summarize(last.findings) : null;
  const toFix = counts ? counts.problems + counts.canImprove : 0;
  return (
    <Panel
      title={tr("ui.pages_home.pcCheckup")}
      className="mt-5"
      right={
        <GlassButton size="sm" onClick={() => go("checkup")}>
          {last ? tr("ui.pages_home.openPcCheckup") : tr("ui.pages_home.runACheckup")}
        </GlassButton>
      }
    >
      {!last || !counts ? (
        <p className="text-t2">{tr("ui.pages_home.aReadOnlyScanOf")}</p>
      ) : (
        <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
          <div>
            <div className="font-medium text-t1">{toFix === 0 ? tr("ui.pages_home.nothingToFix") : tr("ui.pages_home.itemToLookAt", { count: toFix })}</div>
            <div className="text-[13px] text-t2">{tr("ui.pages_home.scanned")}{" "}{timeAgo(last.finishedUnix * 1000)}</div>
          </div>
          <Stat label={tr("ui.pages_home.problems")} value={String(counts.problems)} />
          <Stat label={tr("ui.pages_home.canImprove")} value={String(counts.canImprove)} />
          <Stat label="OK" value={String(counts.ok)} />
          <Stat label={tr("ui.pages_home.unknown")} value={String(counts.unknown)} />
        </div>
      )}
    </Panel>
  );
}

function LastSession() {
  const version = useLive((s) => s.sessionsVersion);
  const go = useUi((s) => s.go);
  const [last, setLast] = useState<MatchSummary | null | undefined>(undefined);
  useEffect(() => {
    void backend.listSessions().then((l) => setLast(l[0] ?? null)).catch(() => setLast(null));
  }, [version]);
  if (!last) return null;
  return (
    <Panel
      title={tr("ui.pages_home.lastSession")}
      className="mt-5"
      right={
        <GlassButton size="sm" onClick={() => go("sessions")}>
          {tr("ui.pages_home.openReport")}
        </GlassButton>
      }
    >
      <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
        <div>
          <div className="font-medium text-t1">{last.name}</div>
          <div className="text-[13px] text-t2">{sessionLabel(last)}</div>
        </div>
        <Stat label={tr("ui.pages_home.averageFps")} value={last.avgFps === null ? "-" : last.avgFps.toFixed(0)} />
        <Stat label={tr("ui.pages_home.n1Low")} value={last.low1Fps === null ? tr("ui.pages_home.notEnoughFrames") : last.low1Fps.toFixed(0)} />
        <Stat label={tr("ui.pages_home.stutters")} value={String(last.stutters)} />
        <Stat label={tr("ui.pages_home.ping")} value={last.pingMedianMs === null ? "-" : formatMs(last.pingMedianMs)} />
      </div>
    </Panel>
  );
}
