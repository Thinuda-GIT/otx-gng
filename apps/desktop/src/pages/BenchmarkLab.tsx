/** Benchmark Lab 2.0 (Step 12): guided A/B tests with an honest verdict.
 *  Modes: Baseline vs Boosted, one Tweak Card (from "Test this on my PC"), and Sessions compared.
 *  Protocol: checklist, one warm-up run that doesn't count, 5 runs per side by default (at least 4
 *  for a verdict), interleaved order when the change applies live and blocked order when it needs a
 *  restart, a countdown and a global hotkey that starts and stops runs without switching windows.
 *  Statistics: lib/benchStats.ts (exact Mann–Whitney U, Appendix B). */
import { tr } from "../i18n";
import "../i18n/ui/pages_benchmarkLab";
import { Download, FlaskConical, Play, RotateCcw, Square, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { backend } from "../backend";
import { TWEAK_CARDS, type TweakCard } from "../backend/cards";
import { endSession, startSession } from "../backend/gameMode";
import type { AbReport } from "../backend/generated/AbReport";
import type { AbVerdict } from "../backend/generated/AbVerdict";
import type { BenchRun } from "../backend/generated/BenchRun";
import type { Metric } from "../backend/generated/Metric";
import type { Game, MatchSummary } from "../backend/types";
import { onDesktopEvent } from "../backend/tauri";
import { Panel, PageHeader, Row } from "../components/ui";
import { GlassBadge, GlassButton, GlassSegmented, GlassSelect, GlassSlider, type BadgeTone } from "../design-system";
import {
  CHECKLIST,
  COUNTDOWN_S,
  DEFAULT_RUNS,
  DEFAULT_SECONDS,
  SCENES,
  cardResult,
  counted,
  exportCsv,
  exportHtml,
  exportJson,
  interleavable,
  plan as makePlan,
  restartNote,
  sessionRuns,
  sideOf,
  systemFacts,
  testFor,
  whyNotTestable,
  type Mode,
  type Side,
  type Step,
  type TestRecord,
} from "../lib/benchProtocol";
import { ALL_METRICS, compareRuns, headline, METRIC_LABEL, MIN_RUNS, VERDICT_TEXT } from "../lib/benchStats";
import { downloadText } from "../lib/dom";
import { isTauri } from "../lib/tauri";
import { useBench, type Progress } from "../store/bench";
import { useLive } from "../store/live";
import { useProfiles } from "../store/profiles";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const VERDICT_TONE: Record<AbVerdict, BadgeTone> = { better: "ok", worse: "danger", noDifference: "neutral", notEnoughRuns: "warn" };
/** Main-metric choices. 0.1% low isn't offered: it needs 10,000 frames per run (over 160 FPS for a
 *  60 s run), so most tests would end without it. It is still shown in the results when measured. */
const FPS_METRICS: Metric[] = ["avgFps", "low1Fps", "p99Ms", "stutters", "frameSdMs"];
const NET_METRICS: Metric[] = ["pingMs", "jitterMs", "lossPct"];

/** The cards a per-tweak A/B can run on (switchable here, measurable in game runs). */
const TESTABLE = TWEAK_CARDS.filter((c) => !whyNotTestable(c));

function sideNames(mode: Mode, card: TweakCard | null): Record<Side, string> {
  if (mode === "tweak" && card) return { A: `${card.name} off`, B: `${card.name} on` };
  if (mode === "sessions") return { A: tr("ui.pages_benchmarkLab.sessionsA"), B: tr("ui.pages_benchmarkLab.sessionsB") };
  return { A: tr("ui.pages_benchmarkLab.baselineNoBoost"), B: tr("ui.pages_benchmarkLab.boostedGameModeOn") };
}

export function BenchmarkLab() {
  const tab = useUi((s) => s.subTab.benchmark) ?? "";
  const setSubTab = useUi((s) => s.setSubTab);
  const progress = useBench((s) => s.progress);
  const last = useBench((s) => s.last);
  // Opened from a Tweak Card or Sessions: go straight to that setup; otherwise show the last result.
  const [showLast, setShowLast] = useState(() => !tab.startsWith("ab:") && !tab.startsWith("sessions:"));
  const tabMode: Mode = tab.startsWith("ab:") ? "tweak" : tab.startsWith("sessions") ? "sessions" : "boost";
  const mode: Mode = progress?.mode ?? (showLast && last ? last.mode : tabMode);
  const setMode = (m: Mode) => {
    setShowLast(false);
    setSubTab("benchmark", m === "tweak" ? `ab:${TESTABLE[0]?.id ?? ""}` : m === "sessions" ? "sessions" : "");
  };

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_benchmarkLab.benchmarkLab")}
        subtitle={tr("ui.pages_benchmarkLab.honestABTestsSeveral")}
        tier={0}
      />
      <div className="mb-5">
        <GlassSegmented
          label={tr("ui.pages_benchmarkLab.testType")}
          role="tabs"
          value={mode}
          onChange={(m) => !progress && setMode(m)}
          options={[
            { value: "boost", label: tr("ui.pages_benchmarkLab.baselineVsBoosted"), disabled: !!progress },
            { value: "tweak", label: tr("ui.pages_benchmarkLab.oneTweak"), disabled: !!progress },
            { value: "sessions", label: tr("ui.pages_benchmarkLab.compareSessions"), disabled: !!progress },
          ]}
        />
      </div>
      {progress ? (
        <Runner progress={progress} />
      ) : last && showLast ? (
        <Results t={last} onNew={() => setShowLast(false)} />
      ) : mode === "sessions" ? (
        <SessionsCompare initialGame={tab.startsWith("sessions:") ? tab.slice(9) : null} onDone={() => setShowLast(true)} />
      ) : (
        <Setup mode={mode} cardId={tab.startsWith("ab:") ? tab.slice(3) : null} onStarted={() => setShowLast(true)} />
      )}
    </div>
  );
}

/* ---------------------------------------------------------------------------------------------- */

function Setup({ mode, cardId, onStarted }: { mode: Mode; cardId: string | null; onStarted: () => void }) {
  const card = mode === "tweak" ? (TWEAK_CARDS.find((c) => c.id === cardId) ?? null) : null;
  const setSubTab = useUi((s) => s.setSubTab);
  const runningGame = useLive((s) => s.runningGame);
  const real = isTauri();
  const [games, setGames] = useState<Game[]>([]);
  const [previewGame, setPreviewGame] = useState("cs2");
  const [runs, setRuns] = useState(DEFAULT_RUNS);
  const [seconds, setSeconds] = useState(DEFAULT_SECONDS);
  const [scene, setScene] = useState<string>(SCENES[0]);
  const [checked, setChecked] = useState<boolean[]>(CHECKLIST.map(() => false));
  const [busy, setBusy] = useState(false);
  const test = card ? testFor(card) : { kind: "fps" as const, primary: "low1Fps" as Metric };
  const [primary, setPrimary] = useState<Metric>(test?.primary ?? "low1Fps");
  useEffect(() => setPrimary(test?.primary ?? "low1Fps"), [test?.primary]);
  useEffect(() => void backend.getGames().then(setGames), []);

  const why = card ? whyNotTestable(card) : null;
  const interleaved = interleavable(card);
  const gameName = real ? (runningGame?.exe ?? null) : (games.find((g) => g.id === previewGame)?.name ?? previewGame);
  const ready = !why && test !== null && gameName !== null && checked.every(Boolean);
  const metricChoices = test?.kind === "network" ? NET_METRICS : FPS_METRICS;

  const start = async () => {
    if (!ready || !test || !gameName) return;
    setBusy(true);
    try {
      const tweakWasOn = card ? ((await backend.getTweaks()).find((t) => t.id === card.id)?.enabled ?? false) : null;
      const p: Progress = {
        mode,
        cardId: card?.id ?? null,
        game: gameName,
        kind: test.kind,
        primary,
        runsPerSide: runs,
        seconds,
        scene,
        interleaved,
        plan: makePlan(runs, interleaved),
        done: [],
        tweakWasOn,
        startedAt: Date.now(),
      };
      if (p.mode === "boost") {
        if (real) await endSession().catch(() => undefined); // none running is fine: the baseline has none
      } else {
        const changed = await applySide(p, "A");
        // Turning a restart-bound tweak off for the A runs needs the restart before the warm-up too.
        p.pendingRestart = changed && restartNote(card) !== null;
      }
      p.side = "A";
      useBench.getState().setProgress(p);
      onStarted();
    } catch (e) {
      useUi.getState().toast({ tone: "error", title: tr("ui.pages_benchmarkLab.couldNotStartTheTest"), body: String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.2fr_1fr]">
      <Panel title={tr("ui.pages_benchmarkLab.n1WhatToTest")}>
        {mode === "tweak" && (
          <Row label={tr("ui.pages_benchmarkLab.tweak")} hint={tr("ui.pages_benchmarkLab.startedFromATweakCard")}>
            <GlassSelect
              label={tr("ui.pages_benchmarkLab.tweak")}
              value={card?.id ?? ""}
              onChange={(v) => setSubTab("benchmark", `ab:${v}`)}
              options={[...(card && !TESTABLE.includes(card) ? [card] : []), ...TESTABLE].map((c) => ({ value: c.id, label: c.name }))}
            />
          </Row>
        )}
        {card && (
          <div className="my-3 rounded-xl bg-white/[0.03] p-3 text-[13px]">
            <p className="text-t1">{card.successMetric.testPlan}</p>
            {why && <p className="mt-2 text-warn">{why}</p>}
            {!why && !interleaved && (
              <p className="mt-2 text-t2">
                {tr("ui.pages_benchmarkLab.thisChangeNeeds")}{" "}{card.restart === "reboot" ? tr("ui.pages_benchmarkLab.aPcRestart") : card.restart === "app" ? tr("ui.pages_benchmarkLab.anOtxGngRestart") : tr("ui.pages_benchmarkLab.aGameRestart")}{tr("ui.pages_benchmarkLab.soTheRunsGoIn")}
              </p>
            )}
          </div>
        )}
        {mode === "boost" && (
          <p className="mb-3 text-[13px] text-t2">
            {tr("ui.pages_benchmarkLab.aTheGameWithoutBoost")}
          </p>
        )}
        <Row label={tr("ui.pages_benchmarkLab.game")} hint={real ? tr("ui.pages_benchmarkLab.theGameThatIsRunning") : tr("ui.pages_benchmarkLab.browserPreviewRunsUseGenerated")}>
          {real ? (
            <GlassBadge tone={runningGame ? "ok" : "neutral"}>{runningGame ? runningGame.exe : tr("ui.pages_benchmarkLab.startTheGameFirst")}</GlassBadge>
          ) : (
            <GlassSelect label={tr("ui.pages_benchmarkLab.game")} value={previewGame} onChange={setPreviewGame} options={games.map((g) => ({ value: g.id, label: g.name }))} />
          )}
        </Row>
        <Row label={tr("ui.pages_benchmarkLab.scene")} hint={tr("ui.pages_benchmarkLab.somethingYouCanRepeatExactly")}>
          <GlassSelect label={tr("ui.pages_benchmarkLab.scene")} value={scene} onChange={setScene} options={SCENES.map((s) => ({ value: s, label: s }))} />
        </Row>
        <Row label={tr("ui.pages_benchmarkLab.mainMetric")} hint={tr("ui.pages_benchmarkLab.guardsMustNotGetWorse", { v: test?.kind === "network" ? "jitter and packet loss" : "1% low and stutters" })}>
          <GlassSelect label={tr("ui.pages_benchmarkLab.mainMetric")} value={primary} onChange={setPrimary} options={metricChoices.map((m) => ({ value: m, label: METRIC_LABEL[m] }))} />
        </Row>
        <Row label={tr("ui.pages_benchmarkLab.runsPerSide")} hint={tr("ui.pages_benchmarkLab.atLeastWith3Runs", { MIN_RUNS: MIN_RUNS })}>
          <div className="w-56">
            <GlassSlider label={tr("ui.pages_benchmarkLab.runsPerSide")} min={MIN_RUNS} max={10} value={runs} onChange={setRuns} />
          </div>
        </Row>
        <Row label={tr("ui.pages_benchmarkLab.secondsPerRun")} hint={tr("ui.pages_benchmarkLab.theFirst2SOf")}>
          <div className="w-56">
            <GlassSlider label={tr("ui.pages_benchmarkLab.secondsPerRun")} min={30} max={180} step={10} value={seconds} onChange={setSeconds} format={(v) => `${v} s`} />
          </div>
        </Row>
      </Panel>

      <Panel title={tr("ui.pages_benchmarkLab.n2BeforeYouStart")}>
        <ul className="space-y-2" aria-label={tr("ui.pages_benchmarkLab.checklist")}>
          {CHECKLIST.map((item, i) => (
            <li key={item}>
              <label className="flex cursor-pointer items-start gap-2.5 text-[13px] text-t1">
                <input type="checkbox" className="mt-0.5 accent-[var(--accent)]" checked={checked[i]} onChange={(e) => setChecked((c) => c.map((x, j) => (j === i ? e.target.checked : x)))} />
                {item}
              </label>
            </li>
          ))}
        </ul>
        <p className="mt-3 text-[13px] text-t2">
          {1 + 2 * runs}{" "}{tr("ui.pages_benchmarkLab.runsOf")}{" "}{seconds}{" "}{tr("ui.pages_benchmarkLab.sOneWarmUpThat")}{" "}{runs}{" "}{tr("ui.pages_benchmarkLab.perSideAbout")}{" "}{Math.ceil(((1 + 2 * runs) * (seconds + 15)) / 60)}{" "}{tr("ui.pages_benchmarkLab.minutes")}{" "}{real ? tr("ui.pages_benchmarkLab.startAndStopRunsFrom", { benchShortcut: useSettings.getState().benchShortcut }) : ""}
        </p>
        <p className="mt-2 text-[12px] text-t2">
          {tr("ui.pages_benchmarkLab.frameTimesComeFromWindows")}
        </p>
        <div className="mt-4">
          <GlassButton kind="primary" icon={<FlaskConical size={16} />} loading={busy} disabled={!ready} onClick={() => void start()}>
            {tr("ui.pages_benchmarkLab.startTest")}
          </GlassButton>
        </div>
      </Panel>
    </div>
  );
}

/** Puts the PC into side `s` of the test: Game Mode on or off, or the tweak on or off. Returns
 *  whether anything changed. Errors are thrown: a run must never be measured on the wrong side. */
async function applySide(p: Progress, s: Side): Promise<boolean> {
  if (p.mode === "tweak" && p.cardId) {
    const on = s === "B";
    const now = (await backend.getTweaks()).find((t) => t.id === p.cardId)?.enabled;
    if (now === on) return false;
    await backend.setTweak(p.cardId, on, false);
    return true;
  }
  if (p.mode === "boost" && isTauri()) {
    if (p.side === s) return false;
    if (s === "A") {
      await endSession();
      return true;
    }
    const g = useLive.getState().runningGame;
    if (!g) throw new Error("The game isn't running, and the Boost session needs it.");
    await startSession(g.process, useProfiles.getState().get(g.gameId));
    return true;
  }
  return false;
}

/** Puts a tweak back after the test (or a cancel) and says when that needs a restart. */
async function restoreTweak(p: Progress, card: TweakCard | null, want: boolean): Promise<void> {
  if (!p.cardId) return;
  try {
    const now = (await backend.getTweaks()).find((t) => t.id === p.cardId)?.enabled;
    if (now === want) return;
    await backend.setTweak(p.cardId, want, false);
    if (card && card.restart !== "none")
      useUi.getState().toast({ tone: "info", title: tr("ui.pages_benchmarkLab.isAgain", { name: card.name, wantonoff: want ? "on" : "off" }), body: tr("ui.pages_benchmarkLab.itTakesEffectAfterYou", { GNGthegame: card.restart === "reboot" ? "the PC" : card.restart === "app" ? "OTX.GNG" : "the game" }) });
  } catch (e) {
    useUi.getState().toast({ tone: "warn", title: tr("ui.pages_benchmarkLab.couldNotPutTheSetting"), body: String(e) });
  }
}

/* ---------------------------------------------------------------------------------------------- */

type Phase = "ready" | "countdown" | "measuring" | "affected" | "restart" | "finishing";

function Runner({ progress }: { progress: Progress }) {
  const card = progress.cardId ? (TWEAK_CARDS.find((c) => c.id === progress.cardId) ?? null) : null;
  const names = sideNames(progress.mode, card);
  const runningGame = useLive((s) => s.runningGame);
  const hotkey = useSettings((s) => s.benchShortcut);
  const real = isTauri();
  const next = progress.done.length;
  const step: Step | undefined = progress.plan[next];
  const [phase, setPhase] = useState<Phase>(progress.pendingRestart ? "restart" : "ready");
  const [count, setCount] = useState(0);
  const [lastRun, setLastRun] = useState<BenchRun | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const timer = useRef<number | null>(null);
  const phaseRef = useRef(phase);
  phaseRef.current = phase;

  useEffect(() => {
    useBench.getState().setHotkeyActive(true);
    return () => useBench.getState().setHotkeyActive(false);
  }, []);
  // Leaving the page mid-run: stop measuring; the run doesn't count and starts again on return.
  useEffect(
    () => () => {
      if (timer.current) window.clearInterval(timer.current);
      if (phaseRef.current === "measuring") void backend.benchRunCancel().catch(() => undefined);
    },
    [],
  );

  const clear = () => {
    if (timer.current) window.clearInterval(timer.current);
    timer.current = null;
  };

  const finishTest = useCallback(async () => {
    setPhase("finishing");
    const p = useBench.getState().progress;
    if (!p) return;
    const { a, b } = counted(p.done);
    const report = compareRuns(a, b, p.kind, p.primary);
    const snap = await backend.getSystemInfo().catch(() => null);
    let reverted = false;
    if (p.mode === "tweak" && p.cardId) {
      // Better: keep it on. Worse: turn it off ("reverted"). Otherwise: as it was before the test.
      const want = report.verdict === "better" ? true : report.verdict === "worse" ? false : (p.tweakWasOn ?? false);
      reverted = report.verdict === "worse";
      await restoreTweak(p, card, want);
    } else if (p.mode === "boost" && real && p.side === "B") {
      await endSession()
        .then(() => useUi.getState().toast({ tone: "info", title: tr("ui.pages_benchmarkLab.boostSessionEnded"), body: tr("ui.pages_benchmarkLab.turnGameModeOnAgain") }))
        .catch((e) => useUi.getState().toast({ tone: "warn", title: tr("ui.pages_benchmarkLab.couldNotEndTheBoost"), body: String(e) }));
    }
    const t: TestRecord = {
      mode: p.mode,
      title: p.mode === "tweak" && card ? tr("ui.pages_benchmarkLab.benchmarkLab2", { name: card.name }) : tr("ui.pages_benchmarkLab.benchmarkLabBaselineVsBoosted"),
      game: p.game,
      scene: p.scene,
      secondsPerRun: p.seconds,
      runsPerSide: p.runsPerSide,
      interleaved: p.interleaved,
      sideA: names.A,
      sideB: names.B,
      done: p.done,
      report,
      system: snap ? systemFacts(snap.info) : null,
      previewData: !real,
      at: Date.now(),
    };
    useBench.getState().finish(t, p.mode === "tweak" && p.cardId ? cardResult(p.cardId, report, snap?.info ?? null, reverted, Date.now(), !real) : undefined);
  }, [card, names.A, names.B, real]);

  /** Switches the PC to side `s` (if it isn't already). A change that needs a restart pauses the
   *  test until the user has restarted; that is remembered across an app or PC restart. */
  const switchTo = useCallback(
    async (s: Side): Promise<"ok" | "restart"> => {
      const p = useBench.getState().progress;
      if (!p) return "ok";
      const changed = await applySide(p, s);
      const restart = changed && restartNote(card) !== null;
      useBench.getState().patch({ side: s, pendingRestart: restart });
      if (restart) setPhase("restart");
      return restart ? "restart" : "ok";
    },
    [card],
  );

  /** Runs the step's measurement for the configured seconds. */
  const measure = useCallback(async () => {
    const p = useBench.getState().progress;
    const s = p?.plan[p.done.length];
    if (!p || !s) return;
    const g = useLive.getState().runningGame;
    if (real && !g) {
      setMsg("The game isn't running. Start it, go back to the scene, then start the run again.");
      setPhase("ready");
      return;
    }
    if (real && g && g.exe.toLowerCase() !== p.game.toLowerCase()) {
      setMsg(`${g.exe} is running, but this test is for ${p.game}.`);
      setPhase("ready");
      return;
    }
    // Always check the side right before measuring: a switch can fail, or the app may have been
    // closed between a run and the switch after it.
    try {
      if ((await switchTo(sideOf(s))) === "restart") return;
    } catch (e) {
      setMsg(`Could not switch to "${sideNames(p.mode, card)[sideOf(s)]}": ${String(e)}. The run didn't start.`);
      setPhase("ready");
      return;
    }
    if (phaseRef.current !== "countdown") return; // stopped meanwhile
    try {
      const ip = await backend.benchRunStart(g?.process ?? { pid: 0, createTime: "0" }, p.kind === "network", sideOf(s), p.pingTarget ?? null, p.seconds);
      if (ip && !p.pingTarget) useBench.getState().patch({ pingTarget: ip });
    } catch (e) {
      setMsg(String(e));
      setPhase("ready");
      return;
    }
    if (phaseRef.current !== "countdown") {
      await backend.benchRunCancel().catch(() => undefined); // stopped while the run was starting
      return;
    }
    setPhase("measuring");
    setCount(p.seconds);
    // A deadline, not a count of timer ticks: timers in a hidden window can run late. The Core
    // only counts the run's own seconds anyway, however late the stop comes.
    const end = Date.now() + p.seconds * 1000;
    clear();
    timer.current = window.setInterval(() => {
      const left = Math.max(0, Math.ceil((end - Date.now()) / 1000));
      setCount(left);
      if (left <= 0) {
        clear();
        void complete();
      }
    }, 250);
  }, [real, card, switchTo]); // eslint-disable-line react-hooks/exhaustive-deps

  /** The run ran its full time: keep it (or offer a repeat when affected), then set up the next. */
  const complete = useCallback(async () => {
    let run: BenchRun;
    try {
      run = await backend.benchRunStop();
    } catch (e) {
      setMsg(`The run couldn't be measured: ${String(e)}`);
      setPhase("ready");
      return;
    }
    const p = useBench.getState().progress;
    const s = p?.plan[p.done.length];
    if (!p || !s) return;
    setLastRun(run);
    if (run.metrics.frames === 0) {
      setMsg("No frames were captured in this run. Is the game using DirectX 10–12 and in the foreground? Repeat it.");
      setPhase("ready");
      return;
    }
    useBench.getState().addRun({ step: s, run });
    if (run.flags.length > 0 && s !== "W") {
      setPhase("affected");
      return;
    }
    await advance();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  /** After a kept run: switch the PC to the next step's side, or finish. */
  const advance = useCallback(async () => {
    const p = useBench.getState().progress;
    if (!p) return;
    const nextStep = p.plan[p.done.length];
    if (!nextStep) return finishTest();
    const nextSide = sideOf(nextStep);
    setMsg(null);
    // Switch now, so a restart happens at a natural point; the run itself checks the side again.
    try {
      if ((await switchTo(nextSide)) === "restart") return;
    } catch (e) {
      setMsg(`Could not switch to "${sideNames(p.mode, card)[nextSide]}": ${String(e)}. Starting the next run tries again.`);
    }
    setPhase("ready");
  }, [card, finishTest, switchTo]);

  const startRun = useCallback(() => {
    if (phaseRef.current !== "ready" && phaseRef.current !== "affected") return;
    if (phaseRef.current === "affected") useBench.getState().dropLast(); // repeat it
    setMsg(null);
    setPhase("countdown");
    let c = COUNTDOWN_S;
    setCount(c);
    clear();
    timer.current = window.setInterval(() => {
      c -= 1;
      setCount(c);
      if (c <= 0) {
        clear();
        void measure();
      }
    }, 1000);
  }, [measure]);

  /** Stopped before the time was up: the run doesn't count (runs must be the same length). */
  const stopEarly = useCallback(async () => {
    clear();
    if (phaseRef.current === "measuring") await backend.benchRunCancel().catch(() => undefined);
    setMsg("Stopped early: this run doesn't count. Start it again when you're back in the scene.");
    setPhase("ready");
  }, []);

  // The global hotkey: start when ready (or repeat an affected run), stop when counting or measuring.
  useEffect(() => {
    if (!real) return;
    const off = onDesktopEvent("shortcut", (a) => {
      if (a !== "benchRun") return;
      if (phaseRef.current === "countdown" || phaseRef.current === "measuring") void stopEarly();
      else startRun();
    });
    return () => void off.then((f) => f());
  }, [real, startRun, stopEarly]);

  const cancel = async () => {
    clear();
    await backend.benchRunCancel().catch(() => undefined);
    const p = useBench.getState().progress;
    if (p?.mode === "tweak" && p.tweakWasOn !== null) await restoreTweak(p, card, p.tweakWasOn);
    if (p?.mode === "boost" && real && p.side === "B")
      await endSession().catch((e) => useUi.getState().toast({ tone: "warn", title: tr("ui.pages_benchmarkLab.couldNotEndTheBoost"), body: String(e) }));
    useBench.getState().setProgress(null);
  };

  const stepText = (s: Step, i: number) => (s === "W" ? "Warm-up (doesn't count)" : `Run ${i}: ${s} — ${names[s]}`);
  const label = step ? stepText(step, next) : "Done";
  const { a, b } = counted(progress.done);

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.3fr_1fr]">
      <Panel
        title={tr("ui.pages_benchmarkLab.testing", { nameBaselinevsBoosted: progress.mode === "tweak" && card ? card.name : "Baseline vs Boosted" })}
        right={
          <GlassButton size="sm" kind="ghost" icon={<X size={14} />} onClick={() => void cancel()}>
            {tr("ui.pages_benchmarkLab.cancelTest")}
          </GlassButton>
        }
      >
        <p className="text-[13px] text-t2">
          {progress.game} · {progress.scene} · {progress.seconds}{" "}{tr("ui.pages_benchmarkLab.sPerRun")}{" "}{progress.interleaved ? "interleaved" : "blocked"} order
        </p>
        <div className="mt-4 rounded-2xl bg-white/[0.04] p-4" aria-live="polite">
          <p className="text-[12px] uppercase tracking-wider text-t2">
            {tr("ui.pages_benchmarkLab.step")}{" "}{Math.min(next + 1, progress.plan.length)} of {progress.plan.length}
          </p>
          <p className="mt-1 text-[17px] text-t1">{label}</p>
          {phase === "ready" && (
            <p className="mt-2 text-[13px] text-t2">
              {tr("ui.pages_benchmarkLab.goToTheStartOf")}{" "}{real ? <b className="text-t1">{hotkey}</b> : tr("ui.pages_benchmarkLab.startRun")}. A {COUNTDOWN_S}{tr("ui.pages_benchmarkLab.secondCountdownRunsFirst")}
            </p>
          )}
          {phase === "countdown" && <p className="num mt-2 text-[28px] text-info">{tr("ui.pages_benchmarkLab.startingIn")}{" "}{count}…</p>}
          {phase === "measuring" && (
            <p className="num mt-2 text-[28px] text-ok">
              {tr("ui.pages_benchmarkLab.measuring")}{" "}{count}{" "}{tr("ui.pages_benchmarkLab.sLeft")}{" "}<span className="text-[13px] text-t2">({real ? tr("ui.pages_benchmarkLab.stops", { hotkey: hotkey }) : ""}{tr("ui.pages_benchmarkLab.aStoppedRunDoesnT")}</span>
            </p>
          )}
          {phase === "affected" && lastRun && (
            <div className="mt-2 text-[13px]">
              <p className="text-warn">{tr("ui.pages_benchmarkLab.thisRunMayNotBe")}{" "}{lastRun.flags.join("; ")}.</p>
              <p className="mt-1 text-t2">{tr("ui.pages_benchmarkLab.repeatIt")}{" "}{real ? `(${hotkey})` : ""}{tr("ui.pages_benchmarkLab.orKeepItIfYou")}</p>
            </div>
          )}
          {phase === "restart" && (
            <div className="mt-2 text-[13px]">
              <p className="text-t1">
                {card?.name ?? tr("ui.pages_benchmarkLab.theChange")}{" "}{tr("ui.pages_benchmarkLab.isNow")}{" "}{progress.side === "B" ? "on" : "off"}{tr("ui.pages_benchmarkLab.itTakesEffectAfterA")}
              </p>
              <p className="mt-1 text-t2">{restartNote(card)}</p>
            </div>
          )}
          {phase === "finishing" && <p className="mt-2 text-t2">{tr("ui.pages_benchmarkLab.workingOutTheResult")}</p>}
          {msg && <p className="mt-2 text-[13px] text-warn">{msg}</p>}
          <div className="mt-4 flex flex-wrap gap-2">
            {(phase === "ready" || phase === "affected") && (
              <GlassButton kind="primary" icon={phase === "affected" ? <RotateCcw size={16} /> : <Play size={16} />} onClick={startRun}>
                {phase === "affected" ? tr("ui.pages_benchmarkLab.repeatThisRun") : tr("ui.pages_benchmarkLab.startRun")}
              </GlassButton>
            )}
            {phase === "affected" && <GlassButton onClick={() => void advance()}>{tr("ui.pages_benchmarkLab.keepIt")}</GlassButton>}
            {(phase === "countdown" || phase === "measuring") && (
              <GlassButton icon={<Square size={14} />} onClick={() => void stopEarly()}>
                {tr("ui.pages_benchmarkLab.stop")}
              </GlassButton>
            )}
            {phase === "restart" && (
              <GlassButton
                kind="primary"
                onClick={() => {
                  useBench.getState().patch({ pendingRestart: false });
                  setPhase("ready");
                }}
              >
                {tr("ui.pages_benchmarkLab.iVeRestartedContinue")}
              </GlassButton>
            )}
          </div>
        </div>
        {real && !runningGame && phase !== "restart" && <p className="mt-3 text-[13px] text-warn">{tr("ui.pages_benchmarkLab.noGameIsRunningStart")}{" "}{progress.game}{" "}{tr("ui.pages_benchmarkLab.toContinue")}</p>}
      </Panel>

      <Panel title={tr("ui.pages_benchmarkLab.runs")}>
        <ol className="space-y-1 text-[13px]" aria-label={tr("ui.pages_benchmarkLab.runPlan")}>
          {progress.plan.map((s, i) => {
            const d = progress.done[i];
            const state = d ? "done" : i === next ? "now" : "todo";
            return (
              <li key={i} className={`flex items-center justify-between gap-3 ${state === "todo" ? "text-t2" : "text-t1"}`}>
                <span>
                  {state === "now" ? "▶ " : ""}
                  {stepText(s, i)}
                </span>
                {d && (
                  <span className="num text-t2">
                    {progress.kind === "network" ? tr("ui.pages_benchmarkLab.ms", { v: d.run.metrics.pingMs?.toFixed(1) ?? "—" }) : tr("ui.pages_benchmarkLab.fps", { v: d.run.metrics.avgFps?.toFixed(1) ?? "—" })}
                    {d.run.flags.length > 0 && <GlassBadge tone="warn">affected</GlassBadge>}
                  </span>
                )}
              </li>
            );
          })}
        </ol>
        <p className="mt-3 text-[12px] text-t2">
          {tr("ui.pages_benchmarkLab.countedSoFar")}{" "}{a.length} vs {b.length}{" "}{tr("ui.pages_benchmarkLab.runs2")}
        </p>
      </Panel>
    </div>
  );
}

/* ---------------------------------------------------------------------------------------------- */

function SessionsCompare({ initialGame, onDone }: { initialGame: string | null; onDone: () => void }) {
  const [sessions, setSessions] = useState<MatchSummary[]>([]);
  const [game, setGame] = useState<string>(initialGame ?? "");
  const [pick, setPick] = useState<Record<number, Side | undefined>>({});
  const [primary, setPrimary] = useState<Metric>("low1Fps");
  useEffect(() => void backend.listSessions().then(setSessions), []);
  const games = useMemo(() => [...new Map(sessions.map((s) => [s.gameId, s.name])).entries()], [sessions]);
  useEffect(() => {
    if (!game && games[0]) setGame(games[0][0]);
  }, [game, games]);
  const list = sessions.filter((s) => s.gameId === game);
  const side = (k: Side) => list.filter((s) => pick[s.id] === k);
  const [sa, sb] = [side("A"), side("B")];

  const compare = async () => {
    const report = compareRuns(sessionRuns(sa), sessionRuns(sb), "fps", primary);
    const snap = await backend.getSystemInfo().catch(() => null);
    const asRun = (s: MatchSummary, k: Side) => ({ step: k, run: { metrics: sessionRuns([s])[0]!, flags: s.frameNote ? [s.frameNote] : [], seconds: s.durationMs / 1000 } });
    useBench.getState().finish({
      mode: "sessions",
      title: tr("ui.pages_benchmarkLab.benchmarkLabCompared", { namesessions: list[0]?.name ?? "sessions" }),
      game: list[0]?.name ?? game,
      scene: tr("ui.pages_benchmarkLab.recordedSessions"),
      secondsPerRun: 0,
      runsPerSide: Math.max(sa.length, sb.length),
      interleaved: false,
      sideA: tr("ui.pages_benchmarkLab.sessionsA"),
      sideB: tr("ui.pages_benchmarkLab.sessionsB"),
      done: [...sa.map((s) => asRun(s, "A")), ...sb.map((s) => asRun(s, "B"))],
      report,
      system: snap ? systemFacts(snap.info) : null,
      previewData: !isTauri(),
      at: Date.now(),
    });
    onDone();
  };

  return (
    <Panel title={tr("ui.pages_benchmarkLab.compareRecordedSessions")} help={tr("ui.pages_benchmarkLab.eachRecordedSessionCountsAs")}>
      <p className="mb-3 text-[13px] text-warn">
        {tr("ui.pages_benchmarkLab.sessionsArenTControlledRuns")}
      </p>
      <div className="mb-3 flex flex-wrap gap-3">
        <GlassSelect label={tr("ui.pages_benchmarkLab.game")} value={game} onChange={(g) => (setGame(g), setPick({}))} options={games.map(([id, name]) => ({ value: id, label: name }))} />
        <GlassSelect label={tr("ui.pages_benchmarkLab.mainMetric")} value={primary} onChange={setPrimary} options={["avgFps", "low1Fps", "p99Ms", "stutters"].map((m) => ({ value: m as Metric, label: METRIC_LABEL[m as Metric] }))} />
      </div>
      {list.length === 0 ? (
        <p className="text-t2">{tr("ui.pages_benchmarkLab.noRecordedSessionsYetSessions")}</p>
      ) : (
        <table className="w-full text-sm" aria-label={tr("ui.pages_benchmarkLab.sessionsToCompare")}>
          <thead>
            <tr className="text-left text-[12px] uppercase tracking-wider text-t2">
              <th className="pb-2 font-semibold">{tr("ui.pages_benchmarkLab.session")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.avgFps")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.side")}</th>
            </tr>
          </thead>
          <tbody>
            {list.map((s) => (
              <tr key={s.id} className="border-t border-white/[0.06]">
                <td className="py-2 text-t1">{new Date(s.startedMs).toLocaleString()}</td>
                <td className="num py-2 text-right">{s.avgFps?.toFixed(1) ?? "—"}</td>
                <td className="py-2 text-right">
                  <GlassSegmented
                    size="sm"
                    label={tr("ui.pages_benchmarkLab.sideForSession", { id: s.id })}
                    value={pick[s.id] ?? "none"}
                    onChange={(v) => setPick((p) => ({ ...p, [s.id]: v === "none" ? undefined : (v as Side) }))}
                    options={[
                      { value: "none", label: "—" },
                      { value: "A", label: "A" },
                      { value: "B", label: "B" },
                    ]}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="mt-4 flex items-center gap-3">
        <GlassButton kind="primary" icon={<FlaskConical size={16} />} disabled={sa.length === 0 || sb.length === 0} onClick={() => void compare()}>
          {tr("ui.pages_benchmarkLab.compare")}{" "}{sa.length} vs {sb.length}
        </GlassButton>
        {(sa.length > 0 || sb.length > 0) && (sa.length < MIN_RUNS || sb.length < MIN_RUNS) && (
          <span className="text-[12px] text-t2">{tr("ui.pages_benchmarkLab.withFewerThan")}{" "}{MIN_RUNS}{" "}{tr("ui.pages_benchmarkLab.perSideTheAnswerIs")}</span>
        )}
      </div>
    </Panel>
  );
}

/* ---------------------------------------------------------------------------------------------- */

const fmt = (m: Metric, v: number) => (m === "stutters" || m === "lossPct" ? v.toFixed(1) : m.endsWith("Ms") ? v.toFixed(2) : v.toFixed(1));

function Results({ t, onNew }: { t: TestRecord; onNew: () => void }) {
  const r: AbReport = t.report;
  const base = t.title.replace(/[^a-z0-9]+/gi, "-").toLowerCase();
  const order = (x: Metric) => ALL_METRICS.indexOf(x);
  const metrics = [...r.metrics].sort((x, y) => (x.metric === r.primary ? -1 : y.metric === r.primary ? 1 : order(x.metric) - order(y.metric)));
  return (
    <div className="grid grid-cols-1 gap-5">
      <Panel
        title={t.title}
        right={
          <div className="flex gap-2">
            <GlassButton size="sm" icon={<Download size={14} />} onClick={() => downloadText(`${base}.html`, exportHtml(t), "text/html")}>
              HTML
            </GlassButton>
            <GlassButton size="sm" icon={<Download size={14} />} onClick={() => downloadText(`${base}.json`, exportJson(t))}>
              JSON
            </GlassButton>
            <GlassButton size="sm" icon={<Download size={14} />} onClick={() => downloadText(`${base}.csv`, exportCsv(t), "text/csv")}>
              CSV
            </GlassButton>
            <GlassButton size="sm" kind="primary" onClick={onNew}>
              {tr("ui.pages_benchmarkLab.newTest")}
            </GlassButton>
          </div>
        }
      >
        <div className="flex flex-wrap items-center gap-3">
          <GlassBadge tone={VERDICT_TONE[r.verdict]}>{VERDICT_TEXT[r.verdict]}</GlassBadge>
          <span className="text-t1">{headline(r)}</span>
          {t.previewData && <GlassBadge tone="beta">{tr("ui.pages_benchmarkLab.previewData")}</GlassBadge>}
        </div>
        <p className="mt-2 text-[13px] text-t2">
          A = {t.sideA}, B = {t.sideB}. {t.game}
          {t.secondsPerRun ? tr("ui.pages_benchmarkLab.sPerRunOrder", { secondsPerRun: t.secondsPerRun, v: t.interleaved ? "interleaved" : "blocked" }) : ""}{tr("ui.pages_benchmarkLab.aChangeCountsOnlyWhen")}
          {r.verdict === "noDifference" && tr("ui.pages_benchmarkLab.noMeasurableDifferenceMeansOn")}
        </p>
        <table className="mt-4 w-full text-sm" aria-label={tr("ui.pages_benchmarkLab.benchmarkResults")}>
          <thead>
            <tr className="text-left text-[12px] uppercase tracking-wider text-t2">
              <th className="pb-2 font-semibold">{tr("ui.pages_benchmarkLab.metric")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.aMeanSd")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.bMeanSd")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.change")}</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.noiseBand")}</th>
              <th className="pb-2 text-right font-semibold">p</th>
              <th className="pb-2 text-right font-semibold">{tr("ui.pages_benchmarkLab.verdict")}</th>
            </tr>
          </thead>
          <tbody>
            {metrics.map((m) => (
              <tr key={m.metric} className="border-t border-white/[0.06]">
                <td className="py-2.5 text-t1">
                  {METRIC_LABEL[m.metric]}
                  {t.mode === "sessions" && m.metric === "stutters" ? tr("ui.pages_benchmarkLab.perMinute") : ""}
                  {m.metric === r.primary && <span className="ml-2 text-[11px] text-t2">main</span>}
                </td>
                <td className="num py-2.5 text-right">
                  {fmt(m.metric, m.a.mean)} ± {fmt(m.metric, m.a.sd)}
                </td>
                <td className="num py-2.5 text-right">
                  {fmt(m.metric, m.b.mean)} ± {fmt(m.metric, m.b.sd)}
                </td>
                <td className="num py-2.5 text-right">{m.deltaPct === null ? fmt(m.metric, m.delta) : `${m.deltaPct >= 0 ? "+" : ""}${m.deltaPct.toFixed(1)}%`}</td>
                <td className="num py-2.5 text-right text-t2">±{fmt(m.metric, m.noiseBand)}</td>
                <td className="num py-2.5 text-right text-t2">{m.p === null ? "—" : m.p < 0.001 ? "< 0.001" : m.p.toFixed(3)}</td>
                <td className="py-2.5 text-right">
                  <GlassBadge tone={VERDICT_TONE[m.verdict]}>{VERDICT_TEXT[m.verdict]}</GlassBadge>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {t.done.some((d) => d.run.flags.length > 0 && d.step !== "W") && (
          <p className="mt-3 text-[13px] text-warn">
            {t.done.filter((d) => d.run.flags.length > 0 && d.step !== "W").length}{" "}{tr("ui.pages_benchmarkLab.keptRunSWereMarked")}
          </p>
        )}
      </Panel>
    </div>
  );
}
