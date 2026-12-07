/** Benchmark Lab 2.0 (Step 12): guided A/B tests with an honest verdict.
 *  Modes: Baseline vs Boosted, one Tweak Card (from "Test this on my PC"), and Sessions compared.
 *  Protocol: checklist, one warm-up run that doesn't count, 5 runs per side by default (at least 4
 *  for a verdict), interleaved order when the change applies live and blocked order when it needs a
 *  restart, a countdown and a global hotkey that starts and stops runs without switching windows.
 *  Statistics: lib/benchStats.ts (exact Mann–Whitney U, Appendix B). */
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
const FPS_METRICS: Metric[] = ["avgFps", "low1Fps", "low01Fps", "p99Ms", "stutters", "frameSdMs"];
const NET_METRICS: Metric[] = ["pingMs", "jitterMs", "lossPct"];

/** The cards a per-tweak A/B can run on (switchable here, measurable in game runs). */
const TESTABLE = TWEAK_CARDS.filter((c) => !whyNotTestable(c));

function sideNames(mode: Mode, card: TweakCard | null): Record<Side, string> {
  if (mode === "tweak" && card) return { A: `${card.name} off`, B: `${card.name} on` };
  if (mode === "sessions") return { A: "Sessions A", B: "Sessions B" };
  return { A: "Baseline (no Boost)", B: "Boosted (Game Mode on)" };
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
        title="Benchmark Lab"
        subtitle="Honest A/B tests: several runs per side, an exact statistical test, and 'No measurable difference' is a valid answer."
        tier={0}
      />
      <div className="mb-5">
        <GlassSegmented
          label="Test type"
          role="tabs"
          value={mode}
          onChange={(m) => !progress && setMode(m)}
          options={[
            { value: "boost", label: "Baseline vs Boosted", disabled: !!progress },
            { value: "tweak", label: "One tweak", disabled: !!progress },
            { value: "sessions", label: "Compare sessions", disabled: !!progress },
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
      await applySide(p, "A");
      useBench.getState().setProgress(p);
      onStarted();
    } catch (e) {
      useUi.getState().toast({ tone: "error", title: "Could not start the test", body: String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.2fr_1fr]">
      <Panel title="1. What to test">
        {mode === "tweak" && (
          <Row label="Tweak" hint="Started from a Tweak Card's 'Test this on my PC', or pick one here.">
            <GlassSelect
              label="Tweak"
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
                This change needs {card.restart === "reboot" ? "a PC restart" : card.restart === "app" ? "an OTX.GNG restart" : "a game restart"}, so the runs go in blocked order: all with it off, then all with it on. Benchmark Lab tells you when to restart and continues afterwards.
              </p>
            )}
          </div>
        )}
        {mode === "boost" && (
          <p className="mb-3 text-[13px] text-t2">
            A = the game without Boost, B = with Game Mode on (this game's profile). Benchmark Lab switches Game Mode between runs, so runs go in interleaved order (A B B A A B …), which spreads slow drift like heat evenly over both sides.
          </p>
        )}
        <Row label="Game" hint={real ? "The game that is running now is measured." : "Browser preview: runs use generated data."}>
          {real ? (
            <GlassBadge tone={runningGame ? "ok" : "neutral"}>{runningGame ? runningGame.exe : "Start the game first"}</GlassBadge>
          ) : (
            <GlassSelect label="Game" value={previewGame} onChange={setPreviewGame} options={games.map((g) => ({ value: g.id, label: g.name }))} />
          )}
        </Row>
        <Row label="Scene" hint="Something you can repeat exactly each run.">
          <GlassSelect label="Scene" value={scene} onChange={setScene} options={SCENES.map((s) => ({ value: s, label: s }))} />
        </Row>
        <Row label="Main metric" hint={`Guards: ${test?.kind === "network" ? "jitter and packet loss" : "1% low and stutters"} must not get worse.`}>
          <GlassSelect label="Main metric" value={primary} onChange={setPrimary} options={metricChoices.map((m) => ({ value: m, label: METRIC_LABEL[m] }))} />
        </Row>
        <Row label="Runs per side" hint={`At least ${MIN_RUNS}: with 3 runs per side the smallest possible p-value is 0.100, so no result could ever count.`}>
          <div className="w-56">
            <GlassSlider label="Runs per side" min={MIN_RUNS} max={10} value={runs} onChange={setRuns} />
          </div>
        </Row>
        <Row label="Seconds per run" hint="The first 2 s of each run are not counted (loading).">
          <div className="w-56">
            <GlassSlider label="Seconds per run" min={30} max={180} step={10} value={seconds} onChange={setSeconds} format={(v) => `${v} s`} />
          </div>
        </Row>
      </Panel>

      <Panel title="2. Before you start">
        <ul className="space-y-2" aria-label="Checklist">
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
          {1 + 2 * runs} runs of {seconds} s: one warm-up that doesn't count, then {runs} per side. About {Math.ceil(((1 + 2 * runs) * (seconds + 15)) / 60)} minutes. {real ? `Start and stop runs from the game with ${useSettings.getState().benchShortcut}.` : ""}
        </p>
        <p className="mt-2 text-[12px] text-t2">
          Frame times come from Windows' own DXGI Present events (the approach PresentMon uses): no injection, nothing touches the game. Games that don't use DXGI (DirectX 9, OpenGL, Vulkan) give no frame data.
        </p>
        <div className="mt-4">
          <GlassButton kind="primary" icon={<FlaskConical size={16} />} loading={busy} disabled={!ready} onClick={() => void start()}>
            Start test
          </GlassButton>
        </div>
      </Panel>
    </div>
  );
}

/** Puts the PC into side `s` of the test: Game Mode on or off, or the tweak on or off. */
async function applySide(p: Progress, s: Side): Promise<void> {
  if (p.mode === "tweak" && p.cardId) {
    const on = s === "B";
    const now = (await backend.getTweaks()).find((t) => t.id === p.cardId)?.enabled;
    if (now !== on) await backend.setTweak(p.cardId, on, false);
  } else if (p.mode === "boost" && isTauri()) {
    const g = useLive.getState().runningGame;
    if (s === "A") await endSession().catch(() => undefined);
    else if (g) await startSession(g.process, useProfiles.getState().get(g.gameId));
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
  const needsRestart = !progress.interleaved && step === "B" && progress.plan[next - 1] === "A";
  const [phase, setPhase] = useState<Phase>(needsRestart ? "restart" : "ready");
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
  useEffect(() => {
    if (needsRestart && phaseRef.current === "ready") setPhase("restart");
  }, [needsRestart]);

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
    try {
      if (p.mode === "tweak" && p.cardId) {
        // Better: keep it on. Worse: turn it off ("reverted"). Otherwise: as it was before the test.
        const want = report.verdict === "better" ? true : report.verdict === "worse" ? false : (p.tweakWasOn ?? false);
        reverted = report.verdict === "worse";
        const now = (await backend.getTweaks()).find((t) => t.id === p.cardId)?.enabled;
        if (now !== want) await backend.setTweak(p.cardId, want, false);
      } else if (p.mode === "boost" && real) {
        await endSession().catch(() => undefined);
      }
    } catch (e) {
      useUi.getState().toast({ tone: "warn", title: "Could not put the setting back", body: String(e) });
    }
    const t: TestRecord = {
      mode: p.mode,
      title: p.mode === "tweak" && card ? `Benchmark Lab: ${card.name}` : "Benchmark Lab: Baseline vs Boosted",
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
    useBench.getState().finish(t, p.mode === "tweak" && p.cardId ? cardResult(p.cardId, report, snap?.info ?? null, reverted) : undefined);
  }, [card, names.A, names.B, real]);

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
    try {
      await backend.benchRunStart(g?.process ?? { pid: 0, createTime: "0" }, p.kind === "network", sideOf(s));
    } catch (e) {
      setMsg(String(e));
      setPhase("ready");
      return;
    }
    setPhase("measuring");
    setCount(p.seconds);
    let left = p.seconds;
    clear();
    timer.current = window.setInterval(() => {
      left -= 1;
      setCount(left);
      if (left <= 0) {
        clear();
        void complete();
      }
    }, 1000);
  }, [real]); // eslint-disable-line react-hooks/exhaustive-deps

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
    const prevSide = sideOf(p.plan[p.done.length - 1] ?? "W");
    const nextSide = sideOf(nextStep);
    setMsg(null);
    if (nextSide !== prevSide) {
      try {
        await applySide(p, nextSide);
      } catch (e) {
        setMsg(`Could not switch to "${sideNames(p.mode, card)[nextSide]}": ${String(e)}`);
      }
    }
    setPhase(!p.interleaved && nextSide === "B" && prevSide === "A" ? "restart" : "ready");
  }, [card, finishTest]);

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
    if (p?.mode === "tweak" && p.cardId && p.tweakWasOn !== null) await backend.setTweak(p.cardId, p.tweakWasOn, false).catch(() => undefined);
    if (p?.mode === "boost" && real) await endSession().catch(() => undefined);
    useBench.getState().setProgress(null);
  };

  const stepText = (s: Step, i: number) => (s === "W" ? "Warm-up (doesn't count)" : `Run ${i}: ${s} — ${names[s]}`);
  const label = step ? stepText(step, next) : "Done";
  const { a, b } = counted(progress.done);

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.3fr_1fr]">
      <Panel
        title={`Testing: ${progress.mode === "tweak" && card ? card.name : "Baseline vs Boosted"}`}
        right={
          <GlassButton size="sm" kind="ghost" icon={<X size={14} />} onClick={() => void cancel()}>
            Cancel test
          </GlassButton>
        }
      >
        <p className="text-[13px] text-t2">
          {progress.game} · {progress.scene} · {progress.seconds} s per run · {progress.interleaved ? "interleaved" : "blocked"} order
        </p>
        <div className="mt-4 rounded-2xl bg-white/[0.04] p-4" aria-live="polite">
          <p className="text-[12px] uppercase tracking-wider text-t2">
            Step {Math.min(next + 1, progress.plan.length)} of {progress.plan.length}
          </p>
          <p className="mt-1 text-[17px] text-t1">{label}</p>
          {phase === "ready" && (
            <p className="mt-2 text-[13px] text-t2">
              Go to the start of the scene in the game, then press {real ? <b className="text-t1">{hotkey}</b> : "Start run"}. A {COUNTDOWN_S}-second countdown runs first.
            </p>
          )}
          {phase === "countdown" && <p className="num mt-2 text-[28px] text-info">Starting in {count}…</p>}
          {phase === "measuring" && (
            <p className="num mt-2 text-[28px] text-ok">
              Measuring: {count} s left <span className="text-[13px] text-t2">({real ? `${hotkey} stops; ` : ""}a stopped run doesn't count)</span>
            </p>
          )}
          {phase === "affected" && lastRun && (
            <div className="mt-2 text-[13px]">
              <p className="text-warn">This run may not be fair: {lastRun.flags.join("; ")}.</p>
              <p className="mt-1 text-t2">Repeat it {real ? `(${hotkey})` : ""}, or keep it if you think it's fine.</p>
            </div>
          )}
          {phase === "restart" && (
            <div className="mt-2 text-[13px]">
              <p className="text-t1">All "{names.A}" runs are done, and {card?.name ?? "the change"} is now on.</p>
              <p className="mt-1 text-t2">{restartNote(card)}</p>
            </div>
          )}
          {phase === "finishing" && <p className="mt-2 text-t2">Working out the result…</p>}
          {msg && <p className="mt-2 text-[13px] text-warn">{msg}</p>}
          <div className="mt-4 flex flex-wrap gap-2">
            {(phase === "ready" || phase === "affected") && (
              <GlassButton kind="primary" icon={phase === "affected" ? <RotateCcw size={16} /> : <Play size={16} />} onClick={startRun}>
                {phase === "affected" ? "Repeat this run" : "Start run"}
              </GlassButton>
            )}
            {phase === "affected" && <GlassButton onClick={() => void advance()}>Keep it</GlassButton>}
            {(phase === "countdown" || phase === "measuring") && (
              <GlassButton icon={<Square size={14} />} onClick={() => void stopEarly()}>
                Stop
              </GlassButton>
            )}
            {phase === "restart" && (
              <GlassButton kind="primary" onClick={() => setPhase("ready")}>
                I've restarted: continue
              </GlassButton>
            )}
          </div>
        </div>
        {real && !runningGame && phase !== "restart" && <p className="mt-3 text-[13px] text-warn">No game is running. Start {progress.game} to continue.</p>}
      </Panel>

      <Panel title="Runs">
        <ol className="space-y-1 text-[13px]" aria-label="Run plan">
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
                    {progress.kind === "network" ? `${d.run.metrics.pingMs?.toFixed(1) ?? "—"} ms` : `${d.run.metrics.avgFps?.toFixed(1) ?? "—"} FPS`}
                    {d.run.flags.length > 0 && <GlassBadge tone="warn">affected</GlassBadge>}
                  </span>
                )}
              </li>
            );
          })}
        </ol>
        <p className="mt-3 text-[12px] text-t2">
          Counted so far: {a.length} vs {b.length} runs.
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
      title: `Benchmark Lab: ${list[0]?.name ?? "sessions"} compared`,
      game: list[0]?.name ?? game,
      scene: "Recorded sessions",
      secondsPerRun: 0,
      runsPerSide: Math.max(sa.length, sb.length),
      interleaved: false,
      sideA: "Sessions A",
      sideB: "Sessions B",
      done: [...sa.map((s) => asRun(s, "A")), ...sb.map((s) => asRun(s, "B"))],
      report,
      system: snap ? systemFacts(snap.info) : null,
      previewData: !isTauri(),
      at: Date.now(),
    });
    onDone();
  };

  return (
    <Panel title="Compare recorded sessions" help="Each recorded session counts as one run. Pick at least 4 for each side.">
      <p className="mb-3 text-[13px] text-warn">
        Sessions aren't controlled runs: scenes, lengths and what happened in the match differ. Treat the result as a hint; for proof, use a guided test. Stutters are compared per minute.
      </p>
      <div className="mb-3 flex flex-wrap gap-3">
        <GlassSelect label="Game" value={game} onChange={(g) => (setGame(g), setPick({}))} options={games.map(([id, name]) => ({ value: id, label: name }))} />
        <GlassSelect label="Main metric" value={primary} onChange={setPrimary} options={["avgFps", "low1Fps", "p99Ms", "stutters"].map((m) => ({ value: m as Metric, label: METRIC_LABEL[m as Metric] }))} />
      </div>
      {list.length === 0 ? (
        <p className="text-t2">No recorded sessions yet. Sessions are recorded while a detected game runs.</p>
      ) : (
        <table className="w-full text-sm" aria-label="Sessions to compare">
          <thead>
            <tr className="text-left text-[12px] uppercase tracking-wider text-t2">
              <th className="pb-2 font-semibold">Session</th>
              <th className="pb-2 text-right font-semibold">Avg FPS</th>
              <th className="pb-2 text-right font-semibold">Side</th>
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
                    label={`Side for session ${s.id}`}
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
          Compare {sa.length} vs {sb.length}
        </GlassButton>
        {(sa.length > 0 || sb.length > 0) && (sa.length < MIN_RUNS || sb.length < MIN_RUNS) && (
          <span className="text-[12px] text-t2">With fewer than {MIN_RUNS} per side the answer is always "Not enough runs".</span>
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
              New test
            </GlassButton>
          </div>
        }
      >
        <div className="flex flex-wrap items-center gap-3">
          <GlassBadge tone={VERDICT_TONE[r.verdict]}>{VERDICT_TEXT[r.verdict]}</GlassBadge>
          <span className="text-t1">{headline(r)}</span>
          {t.previewData && <GlassBadge tone="beta">Preview data</GlassBadge>}
        </div>
        <p className="mt-2 text-[13px] text-t2">
          A = {t.sideA}, B = {t.sideB}. {t.game}
          {t.secondsPerRun ? ` · ${t.secondsPerRun} s per run · ${t.interleaved ? "interleaved" : "blocked"} order` : ""}. A change counts only when the exact Mann–Whitney test gives p ≤ 0.05 and it is bigger than the noise band (twice the run-to-run spread, or the practical threshold if that is larger), and the guard metrics didn't get worse.
          {r.verdict === "noDifference" && " No measurable difference means: on this PC, in this scene, the change didn't do anything that could be told apart from normal run-to-run variation."}
        </p>
        <table className="mt-4 w-full text-sm" aria-label="Benchmark results">
          <thead>
            <tr className="text-left text-[12px] uppercase tracking-wider text-t2">
              <th className="pb-2 font-semibold">Metric</th>
              <th className="pb-2 text-right font-semibold">A mean ± SD</th>
              <th className="pb-2 text-right font-semibold">B mean ± SD</th>
              <th className="pb-2 text-right font-semibold">Change</th>
              <th className="pb-2 text-right font-semibold">Noise band</th>
              <th className="pb-2 text-right font-semibold">p</th>
              <th className="pb-2 text-right font-semibold">Verdict</th>
            </tr>
          </thead>
          <tbody>
            {metrics.map((m) => (
              <tr key={m.metric} className="border-t border-white/[0.06]">
                <td className="py-2.5 text-t1">
                  {METRIC_LABEL[m.metric]}
                  {t.mode === "sessions" && m.metric === "stutters" ? " per minute" : ""}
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
            {t.done.filter((d) => d.run.flags.length > 0 && d.step !== "W").length} kept run(s) were marked affected; see the export for what happened in each.
          </p>
        )}
      </Panel>
    </div>
  );
}
