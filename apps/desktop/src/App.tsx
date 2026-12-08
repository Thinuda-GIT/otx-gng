import { tr } from "./i18n";
import "./i18n/ui/shell_sidebar";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { lazy, Suspense, useEffect, useState } from "react";
import { backend, mockBackend } from "./backend";
import { LensFilterDefs, pageTransition, Toasts } from "./design-system";
import { applyWindowSize, isTauri } from "./lib/tauri";
import { detectGpuTier, effectiveGlass, supportsLens } from "./lib/glassQuality";
import { mediaMatches, setRootAttr, setRootVar } from "./lib/dom";
import { useSpecular } from "./lib/useSpecular";
import { useLive } from "./store/live";
import { useSettings } from "./store/settings";
import { useUi, type PageId } from "./store/ui";
import { Backdrop } from "./shell/Backdrop";
import { CommandPalette } from "./shell/CommandPalette";
import { Sidebar, SIDEBAR_W } from "./shell/Sidebar";
import { hideBootSplash } from "./lib/bootSplash";
import { installTruncationTitles } from "./lib/truncationTitles";
import { DragStrip } from "./shell/TitleBar";
import { TopBar } from "./shell/TopBar";
import { Home } from "./pages/Home";
import { useDesktopIntegration } from "./lib/useDesktopIntegration";
import { tierFromGpus } from "./lib/glassQuality";

/** Shown once: kept out of the entry bundle. */
const FirstRun = lazy(() => import("./shell/FirstRun").then((m) => ({ default: m.FirstRun })));

// Pages other than Home are split into their own chunks to keep startup light.
const pages: Record<PageId, React.LazyExoticComponent<() => React.JSX.Element> | (() => React.JSX.Element)> = {
  home: Home,
  connections: lazy(() => import("./pages/Connections").then((m) => ({ default: m.Connections }))),
  library: lazy(() => import("./pages/Library").then((m) => ({ default: m.Library }))),
  community: lazy(() => import("./pages/CommunityServers").then((m) => ({ default: m.CommunityServers }))),
  network: lazy(() => import("./pages/NetworkAnalyzer").then((m) => ({ default: m.NetworkAnalyzer }))),
  usage: lazy(() => import("./pages/UsageMonitor").then((m) => ({ default: m.UsageMonitor }))),
  boost: lazy(() => import("./pages/PcBoost").then((m) => ({ default: m.PcBoost }))),
  multi: lazy(() => import("./pages/MultiInternet").then((m) => ({ default: m.MultiInternet }))),
  shaper: lazy(() => import("./pages/TrafficShaper").then((m) => ({ default: m.TrafficShaper }))),
  settings: lazy(() => import("./pages/Settings").then((m) => ({ default: m.Settings }))),
  benchmark: lazy(() => import("./pages/BenchmarkLab").then((m) => ({ default: m.BenchmarkLab }))),
  checkup: lazy(() => import("./pages/PcCheckup").then((m) => ({ default: m.PcCheckup }))),
  sessions: lazy(() => import("./pages/Sessions").then((m) => ({ default: m.Sessions }))),
};

/** Development-only component gallery (`?gallery`); the DEV guard removes it from release builds. */
const Gallery =
  import.meta.env.DEV && new URLSearchParams(location.search).has("gallery")
    ? lazy(() => import("./shell/Gallery").then((m) => ({ default: m.Gallery })))
    : null;

/** Ambient animations pause after this long without input (Part 8: UI CPU visible and idle ≤ 2%). */
export const IDLE_MS = 15_000;

export default function App() {
  const s = useSettings();
  const page = useUi((x) => x.page);
  const collapsed = useUi((x) => x.sidebarCollapsed);
  const webglTier = useLive((x) => x.gpuTier);
  const system = useLive((x) => x.system);
  // Real adapters (Core or local detection) beat the WebGL renderer guess.
  const gpuTier = system && system.source !== "mock" && system.info.gpus.length > 0 ? tierFromGpus(system.info.gpus) : webglTier;
  // In 10% steps: every change repaints the full-window orbs and re-blurs every glass panel, so a
  // per-percent value kept the GPU busy all the time while idle (Step 2 measurement).
  const load = useLive((x) => (x.latest ? Math.round(Math.max(x.latest.cpu, x.latest.gpu.d3) / 10) / 10 : 0));
  const live = useLive.getState();
  const [splash, setSplash] = useState(true);
  const [focused, setFocused] = useState(() => document.hasFocus());
  const [hidden, setHidden] = useState(() => document.hidden);

  const sysReduceMotion = mediaMatches("(prefers-reduced-motion: reduce)");
  const sysReduceTransparency = mediaMatches("(prefers-reduced-transparency: reduce)");
  const reduceMotion = s.reduceMotion === "on" || (s.reduceMotion === "system" && sysReduceMotion);
  const reduceTransparency = s.reduceTransparency === "on" || (s.reduceTransparency === "system" && sysReduceTransparency);
  const realGame = useLive((x) => x.runningGame !== null);
  // The simulated game is a browser-preview tool only; the desktop app ignores it.
  const simulatedGame = isTauri() ? null : s.simulateGameId;
  const gameRunning = simulatedGame !== null || realGame;

  const glass = effectiveGlass({
    setting: s.glassQuality,
    gameRunning,
    gpuTier,
    batterySaver: system?.source !== "mock" && (system?.info.power.batterySaver ?? false),
    reduceTransparency,
  });
  // "While a game is in the foreground": a game runs and our window is not focused, or the window is hidden.
  const paused = hidden || (gameRunning && !focused);

  // One-time detection and data subscriptions
  useEffect(() => {
    live.setGpuTier(detectGpuTier());
    setRootAttr("data-lens", supportsLens() ? "on" : null);
    if (isTauri()) setRootAttr("data-tauri", "");
    // The splash stays only until the first system snapshot arrives (or 1.5 s at most if it is slow).
    const ready = () => {
      hideBootSplash();
      setSplash(false);
    };
    const splashCap = setTimeout(ready, 1500);
    void backend
      .getSystemInfo()
      .then(live.setSystem)
      .finally(() => {
        clearTimeout(splashCap);
        ready();
      });
    // Core link: checked now and every 15 s (one tiny pipe round trip).
    const checkCore = () => void backend.getCoreConnection().then(live.setCore).catch(() => undefined);
    checkCore();
    const coreTimer = setInterval(checkCore, 15_000);
    const onFocus = () => setFocused(true);
    const onBlur = () => setFocused(false);
    const onVis = () => {
      setHidden(document.hidden);
      // Slows the app's sampling and asks WebView2 to keep its memory low while hidden.
      void backend.setUiVisible(!document.hidden).catch(() => undefined);
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      clearTimeout(splashCap);
      clearInterval(coreTimer);
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVis);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `live` holds stable store actions; run once
  }, []);

  // Metrics: 1 Hz normally; stopped entirely while paused (the Core keeps sampling at 1 Hz itself).
  useEffect(() => {
    if (paused) return;
    return backend.onMetrics(live.push, 1);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `live.push` is a stable store action
  }, [paused]);

  // Mock-only: simulated foreground game
  useEffect(() => mockBackend.simulateGame(simulatedGame), [simulatedGame]);

  // Root attributes that drive the CSS design system
  useEffect(() => {
    setRootAttr("data-glass", glass);
    live.setGlass(glass);
  }, [glass, live]);
  useEffect(() => installTruncationTitles(), []);
  // The crash-report switch also lives in Rust (a marker file); send it at start so both agree.
  useEffect(() => void backend.setCrashReports(s.crashReports).catch(() => undefined), [s.crashReports]);
  // Idle: no pointer or keyboard input for IDLE_MS → ambient animations pause until the next input.
  useEffect(() => {
    let timer = 0;
    const wake = () => {
      setRootAttr("data-idle", null);
      clearTimeout(timer);
      timer = window.setTimeout(() => setRootAttr("data-idle", ""), IDLE_MS);
    };
    wake();
    const events = ["pointermove", "pointerdown", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, wake, { passive: true }));
    return () => {
      clearTimeout(timer);
      events.forEach((e) => window.removeEventListener(e, wake));
    };
  }, []);

  useEffect(() => {
    setRootAttr("data-paused", paused ? "" : null);
    live.setPaused(paused);
  }, [paused, live]);
  useEffect(() => setRootAttr("data-transparency", reduceTransparency ? "reduced" : null), [reduceTransparency]);
  // During a game session animations are off (Step 2), whatever the motion setting says.
  const motionOff = reduceMotion || gameRunning;
  useEffect(() => setRootAttr("data-motion", motionOff ? "reduced" : null), [motionOff]);
  useEffect(() => setRootAttr("data-accent", s.accent === "green" ? null : s.accent), [s.accent]);
  useEffect(() => setRootVar("--ui-scale", String(s.uiScale)), [s.uiScale]);
  useEffect(() => void applyWindowSize(s.windowSize), [s.windowSize]);

  // Data-reactive backdrop: load = max(CPU, GPU); the CSS transition on the orbs smooths it
  useEffect(() => setRootVar("--load", load.toFixed(2)), [load]);

  useSpecular(glass === "full" && !paused);
  useDesktopIntegration();

  const sidebarW = collapsed ? SIDEBAR_W.collapsed : SIDEBAR_W.open;
  const Page = Gallery ?? pages[page];

  return (
    <MotionConfig reducedMotion={s.reduceMotion === "on" || gameRunning ? "always" : s.reduceMotion === "off" ? "never" : "user"}>
      <div className="otx-window" style={{ ["--sidebar-w" as string]: `${sidebarW}px` }}>
        <LensFilterDefs />
        {glass !== "off" && <Backdrop />}
        <DragStrip />

        <main className="otx-scroll" id="main" tabIndex={-1}>
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.div
              key={page}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={pageTransition}
              className="mx-auto max-w-[1480px]"
            >
              <Suspense fallback={<div className="p-10 text-t2">{tr("ui.shell_sidebar.loading")}</div>}>
                <Page />
              </Suspense>
            </motion.div>
          </AnimatePresence>
          <footer className="mx-auto mt-10 max-w-[1480px] pb-2 text-center text-[12px] text-t2">{tr("brand.line")}</footer>
        </main>

        <Sidebar />
        <TopBar left={sidebarW + 28} />
        <CommandPalette />
        <Toasts />
        {!s.firstRunDone && (
          <Suspense fallback={null}>
            <FirstRun open={!splash} />
          </Suspense>
        )}
      </div>
    </MotionConfig>
  );
}
