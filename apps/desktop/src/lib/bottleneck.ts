/** Bottleneck Analyzer (Step 6), live side. A line-by-line port of
 *  `crates/otx-sessions/src/bottleneck.rs` (which analyzes saved sessions). Both are tested
 *  against `data/bottleneck_fixtures.json`, so a change to one must be made to the other. */
import type { BnSample } from "../backend/generated/BnSample";
import type { BnWindow } from "../backend/generated/BnWindow";
import type { Confidence } from "../backend/generated/Confidence";
import type { Verdict } from "../backend/generated/Verdict";
import type { VerdictId } from "../backend/generated/VerdictId";

export const MIN_SAMPLES = 10;
export const MIN_FRAMES = 100;
export const CAP_TOLERANCE = 0.03;
export const CAP_CLUSTER_SHARE = 0.8;
export const CAP_GPU_BELOW = 90;
export const GPU_LIMITED = 95;
export const CPU_GPU_BELOW = 85;
export const CPU_CORE_BUSY = 90;
export const RAM_AVAILABLE_BELOW = 10;
export const HARD_FAULTS_AT_STUTTERS = 100;
export const VRAM_FULL = 95;
export const CPU_LIMIT_BELOW = 90;
export const CPU_UNDER_LOAD = 50;
export const DISK_LATENCY_HIGH_MS = 20;
export const NEAR_MS = 1000;
export const MIN_STUTTERS = 3;
export const RATIO = 2;
export const JITTER_RISE_MIN_MS = 5;
export const LOSS_RISE_PP = 2;
export const MIN_CONFIDENT_SAMPLES = 30;
export const REFRESH_RATES = [30, 48, 50, 60, 72, 75, 90, 100, 120, 144, 165, 170, 180, 200, 240, 280, 300, 360, 480, 500];

export const TITLE: Record<VerdictId, string> = {
  capped: "Capped",
  gpuLimited: "GPU-limited",
  cpuLimited: "CPU-limited",
  ramPressure: "RAM pressure",
  vramFull: "VRAM full",
  throttling: "Throttling",
  storageHitches: "Storage hitches",
  network: "Network",
  noClearLimit: "No clear limit",
  unknown: "Unknown",
};

export const ADVICE: Record<VerdictId, string> = {
  capped: "Running at your FPS cap or V-Sync — not a bottleneck.",
  gpuLimited: "Windows tweaks won't add much. Lower the resolution scale, use DLSS, FSR or XeSS, lower shadows and effects.",
  cpuLimited: "Background load, power mode and CPU throttling matter here. Check what else uses the CPU and the power mode.",
  ramPressure: "Close memory-heavy apps; consider more RAM.",
  vramFull: "Lower texture quality.",
  throttling: "Heat or power limits: check cooling, keep a laptop on a hard surface, check the power mode.",
  storageHitches: "Game on a hard drive? Move it to an SSD.",
  network: "Bufferbloat: other apps' uploads slow your connection. Open the Bufferbloat Wizard.",
  noClearLimit: "The PC is fairly balanced; in-game settings help most.",
  unknown: "Not enough data to tell.",
};

function median(v: number[]): number | null {
  if (v.length === 0) return null;
  const s = [...v].sort((a, b) => a - b);
  const n = s.length;
  return n % 2 === 1 ? s[(n - 1) / 2]! : (s[n / 2 - 1]! + s[n / 2]!) / 2;
}

const present = <T,>(v: (T | null)[]): T[] => v.filter((x): x is T => x !== null);
const pct = (v: number) => `${v.toFixed(0)}%`;

function nearIdx(n: number, t: number): number[] {
  const lo = Math.max(0, Math.ceil((t - NEAR_MS) / 1000));
  const hi = Math.min(n - 1, Math.floor((t + NEAR_MS) / 1000));
  const out: number[] = [];
  for (let i = lo; i <= hi; i++) out.push(i);
  return out;
}

export function analyzeBottleneck(w: BnWindow): Verdict {
  const s = w.samples;
  const n = s.length;
  const how: string[] = [];
  const evidence: [string, string][] = [];
  const missing: string[] = [];

  if (n < MIN_SAMPLES) {
    return {
      id: "unknown",
      title: TITLE.unknown,
      advice: `Play for at least ${MIN_SAMPLES} seconds with the game in focus.`,
      confidence: "low",
      evidence,
      how: [`Only ${n} s of data; at least ${MIN_SAMPLES} s are needed.`],
      missing: ["enough samples"],
      also: [],
    };
  }

  const gpuVals = present(s.map((x) => x.gpu));
  const gpu = gpuVals.length * 2 >= n ? median(gpuVals) : null;
  const core = median(s.map((x) => x.busiestCore)) ?? 0;
  const cpu = median(s.map((x) => x.cpu)) ?? 0;
  const ram = median(s.map((x) => x.ramAvailablePct)) ?? 100;
  if (gpu !== null) evidence.push(["GPU (median)", pct(gpu)]);
  else missing.push("GPU usage counters");
  evidence.push(["Busiest CPU core (median)", pct(core)]);
  evidence.push(["CPU total (median)", pct(cpu)]);
  evidence.push(["Available RAM (median)", pct(ram)]);

  const frames = w.frameTimes.length >= MIN_FRAMES;
  const medFt = frames ? median(w.frameTimes) : null;
  if (medFt !== null) {
    evidence.push(["Frame time (median)", `${medFt.toFixed(2)} ms (${(1000 / medFt).toFixed(0)} FPS)`]);
    evidence.push(["Stutters", String(w.stutterMs.length)]);
  } else missing.push("frame times (start a session or a Benchmark Lab capture)");

  const matched: VerdictId[] = [];

  // Capped
  if (medFt !== null) {
    const m = medFt;
    const cluster = w.frameTimes.filter((f) => Math.abs(f - m) <= m * CAP_TOLERANCE).length / w.frameTimes.length;
    const fromCap = w.capFps !== null ? 1000 / w.capFps : null;
    const target =
      fromCap !== null && Math.abs(fromCap - m) <= fromCap * CAP_TOLERANCE ? fromCap : (REFRESH_RATES.map((r) => 1000 / r).find((t) => Math.abs(t - m) <= t * CAP_TOLERANCE) ?? null);
    const gpuOk = gpu === null || gpu < CAP_GPU_BELOW;
    if (cluster >= CAP_CLUSTER_SHARE && target !== null && gpuOk) {
      matched.push("capped");
      how.push(
        `${(cluster * 100).toFixed(0)}% of frame times are within ±3% of ${target.toFixed(2)} ms (${(1000 / target).toFixed(0)} FPS, a cap or refresh rate) and the GPU is below ${CAP_GPU_BELOW}% → Capped.`,
      );
    }
  }

  // VRAM full
  const vramVals = present(s.map((x) => x.vramPct));
  const vram = median(vramVals);
  if (vram !== null) {
    evidence.push(["VRAM used of budget (median)", pct(vram)]);
    if (vram >= VRAM_FULL) {
      matched.push("vramFull");
      how.push(`VRAM use is ${vram.toFixed(0)}% of the budget (≥ ${VRAM_FULL}%) → VRAM full.`);
    }
  } else missing.push("VRAM budget");

  // Throttling
  const limit = median(present(s.filter((x) => x.cpu >= CPU_UNDER_LOAD).map((x) => x.cpuLimitPct)));
  const hot = s.filter((x) => x.gpuTempC !== null && x.gpuTempWarnC !== null && x.gpuTempC >= x.gpuTempWarnC).length;
  const hasTemp = s.some((x) => x.gpuTempC !== null && x.gpuTempWarnC !== null);
  if (s.every((x) => x.cpuLimitPct === null)) missing.push("CPU performance limit");
  if (!hasTemp) missing.push("GPU temperature and its warning threshold");
  const limited = limit !== null && limit < CPU_LIMIT_BELOW;
  const tooHot = hasTemp && hot * 5 >= n;
  if (limited || tooHot) {
    matched.push("throttling");
    if (limited) how.push(`Under load the CPU ran at ${limit.toFixed(0)}% of its normal performance (< ${CPU_LIMIT_BELOW}%) → Throttling.`);
    if (tooHot) how.push(`The GPU was at its driver's warning temperature in ${hot} of ${n} seconds → Throttling.`);
  }

  // RAM pressure
  const stutters = w.stutterMs;
  const faultsAt = (idx: number[]) => {
    const v = present(idx.map((i) => s[i]!.hardFaults));
    return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
  };
  const stutterIdx = [...new Set(stutters.flatMap((t) => nearIdx(n, t)))].sort((a, b) => a - b);
  const faultsStutter = stutters.length >= MIN_STUTTERS ? faultsAt(stutterIdx) : null;
  const faultsAll = faultsAt(s.map((_, i) => i));
  const faultHit = faultsStutter !== null && faultsAll !== null && faultsStutter >= HARD_FAULTS_AT_STUTTERS && faultsStutter >= RATIO * Math.max(faultsAll, 1);
  if (ram < RAM_AVAILABLE_BELOW || faultHit) {
    matched.push("ramPressure");
    if (ram < RAM_AVAILABLE_BELOW) how.push(`Available RAM was ${ram.toFixed(0)}% (median, < ${RAM_AVAILABLE_BELOW}%) → RAM pressure.`);
    if (faultHit)
      how.push(
        `Around stutters Windows read ${faultsStutter.toFixed(0)} pages/s from disk (hard faults), ${(faultsStutter / Math.max(faultsAll ?? 1, 1)).toFixed(1)}× the session average → RAM pressure.`,
      );
  }

  // Storage hitches
  if (s.some((x) => x.diskLatencyMs !== null) && stutters.length >= MIN_STUTTERS) {
    const high = (i: number) => (s[i]!.diskLatencyMs ?? -1) >= DISK_LATENCY_HIGH_MS;
    const nearCount = stutters.filter((t) => nearIdx(n, t).some(high)).length;
    const shareNear = stutterIdx.filter(high).length / Math.max(stutterIdx.length, 1);
    const shareAll = s.filter((_, i) => high(i)).length / n;
    if (nearCount >= MIN_STUTTERS && shareAll > 0 && shareNear >= RATIO * shareAll) {
      matched.push("storageHitches");
      how.push(
        `${nearCount} of ${stutters.length} stutters started within 1 s of disk latency ≥ ${DISK_LATENCY_HIGH_MS} ms, ${(shareNear / shareAll).toFixed(1)}× more often than overall → Storage hitches.`,
      );
    }
  }

  // GPU / CPU limited
  if (gpu !== null) {
    if (gpu >= GPU_LIMITED && !matched.includes("capped")) {
      matched.push("gpuLimited");
      how.push(`GPU median ${gpu.toFixed(0)}% (≥ ${GPU_LIMITED}%) and not capped → GPU-limited.`);
    }
    if (gpu < CPU_GPU_BELOW && (core >= CPU_CORE_BUSY || cpu >= CPU_CORE_BUSY) && !matched.includes("capped")) {
      matched.push("cpuLimited");
      how.push(
        `GPU median ${gpu.toFixed(0)}% (< ${CPU_GPU_BELOW}%) while the busiest core was at ${core.toFixed(0)}% / the CPU at ${cpu.toFixed(0)}% (≥ ${CPU_CORE_BUSY}%) → CPU-limited.`,
      );
    }
  }

  // Network
  const pings = s.filter((x) => x.pingMs !== null).length;
  if (pings >= MIN_SAMPLES && w.netBusyMs.length >= MIN_STUTTERS) {
    const busy = s.map((_, i) => w.netBusyMs.some((t) => Math.abs(t - i * 1000) <= NEAR_MS));
    const stats = (want: boolean): [number, number] => {
      const idx = s.map((_, i) => i).filter((i) => busy[i] === want);
      const lost = (idx.filter((i) => s[i]!.pingMs === null).length / Math.max(idx.length, 1)) * 100;
      const diffs: number[] = [];
      for (let k = 1; k < idx.length; k++) {
        const a = idx[k - 1]!;
        const b = idx[k]!;
        const pa = s[a]!.pingMs;
        const pb = s[b]!.pingMs;
        if (b === a + 1 && pa !== null && pb !== null) diffs.push(Math.abs(pb - pa));
      }
      return [diffs.length ? diffs.reduce((x, y) => x + y, 0) / diffs.length : 0, lost];
    };
    const [jb, lb] = stats(true);
    const [jq, lq] = stats(false);
    evidence.push(["Jitter with / without other uploads", `${jb.toFixed(1)} / ${jq.toFixed(1)} ms`]);
    if ((jb >= JITTER_RISE_MIN_MS && jb >= RATIO * jq) || lb - lq >= LOSS_RISE_PP) {
      matched.push("network");
      how.push(`While other apps used the network, jitter was ${jb.toFixed(1)} ms (vs ${jq.toFixed(1)} ms) and loss ${lb.toFixed(1)}% (vs ${lq.toFixed(1)}%) → Network.`);
    }
  } else if (pings < MIN_SAMPLES) missing.push("ping to the game server");

  if (matched.length === 0) {
    if (gpu !== null) {
      matched.push("noClearLimit");
      how.push(
        `GPU median ${gpu.toFixed(0)}% and busiest core ${core.toFixed(0)}%: no rule matched (GPU-limited needs ≥ ${GPU_LIMITED}%, CPU-limited needs GPU < ${CPU_GPU_BELOW}% and a core ≥ ${CPU_CORE_BUSY}%) → No clear limit.`,
      );
    } else {
      matched.push("unknown");
      how.push("No GPU data and no other rule matched → Unknown.");
    }
  }

  const id = matched[0]!;
  const have = [frames, gpu !== null, n >= MIN_CONFIDENT_SAMPLES].filter(Boolean).length;
  const confidence: Confidence = id === "unknown" ? "low" : have === 3 ? "high" : have === 2 ? "medium" : "low";
  return { id, title: TITLE[id], advice: ADVICE[id], confidence, evidence, how, missing, also: matched.slice(1) };
}

export type { BnSample, BnWindow, Verdict, VerdictId };

/** Port of `otx_sessions::window_of` (frame times come as the chart here, so cap detection needs
 *  real frame times and is skipped for mock data). */
export function windowOfSession(
  samples: { tMs: number; cpu: number; busiestCore: number; gpu: number | null; ramAvailablePct: number; hardFaults: number | null; diskLatencyMs: number | null; pingMs: number | null }[],
  events: { tMs: number; kind: string }[],
  frameTimes: number[],
  stutterMs: number[],
): BnWindow {
  const t0 = samples[0]?.tMs ?? 0;
  return {
    samples: samples.map((s) => ({
      cpu: s.cpu,
      busiestCore: s.busiestCore,
      gpu: s.gpu,
      ramAvailablePct: s.ramAvailablePct,
      hardFaults: s.hardFaults,
      diskLatencyMs: s.diskLatencyMs,
      pingMs: s.pingMs,
      vramPct: null,
      cpuLimitPct: null,
      gpuTempC: null,
      gpuTempWarnC: null,
    })),
    frameTimes,
    stutterMs: stutterMs.map((t) => t - t0).filter((t) => t >= 0),
    netBusyMs: events.filter((e) => e.kind === "net").map((e) => e.tMs - t0),
    capFps: null,
  };
}

/** The live window: the last `seconds` of metrics, one sample per second (the newest sample of
 *  each second). Frame times are not part of live metrics, so "Capped" needs a session. */
export function liveWindow(
  history: {
    t: number;
    cpu: number;
    perCore: number[];
    gpuAvailable: boolean;
    gpu: { d3: number };
    ram: { availableMB: number; totalMB: number };
    disk: { latencyMs?: number | null };
    hardFaults?: number | null;
    ping: { ms: number } | null;
  }[],
  seconds = 30,
): BnWindow {
  const bySecond = new Map<number, (typeof history)[number]>();
  for (const m of history) bySecond.set(Math.floor(m.t / 1000), m);
  const picked = [...bySecond.values()].slice(-seconds);
  return {
    samples: picked.map((m) => ({
      cpu: m.cpu,
      busiestCore: m.perCore.length ? Math.max(...m.perCore) : m.cpu,
      gpu: m.gpuAvailable ? m.gpu.d3 : null,
      ramAvailablePct: (m.ram.availableMB / Math.max(1, m.ram.totalMB)) * 100,
      hardFaults: m.hardFaults ?? null,
      diskLatencyMs: m.disk.latencyMs ?? null,
      pingMs: m.ping?.ms ?? null,
      vramPct: null,
      cpuLimitPct: null,
      gpuTempC: null,
      gpuTempWarnC: null,
    })),
    frameTimes: [],
    stutterMs: [],
    netBusyMs: [],
    capFps: null,
  };
}
