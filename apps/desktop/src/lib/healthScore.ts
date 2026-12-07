/** PC Health Score: a transparent 0-100 score built from measured factors.
 *  Each factor reports its own score, weight, the measured value and a plain explanation. */
import { tr } from "../i18n";
import "../i18n/ui/lib_healthScore";
import { checkupScore } from "./checkup";

export interface HealthInputs {
  ramAvailablePct: number; // available / total * 100
  commitPct: number; // commit / commit limit * 100
  backgroundCpuPct: number; // CPU used by non-game, non-system processes
  backgroundGpuPct: number;
  diskActivePct: number;
  pingMs: number | null;
  jitterMs: number | null;
  lossPct: number | null;
  powerPlan: "ultimate" | "high" | "balanced" | "saver" | "unknown";
  startupApps: number;
  /** Last PC Checkup, without the findings other factors already measure (power plan, startup). */
  checkup?: { problems: number; canImprove: number } | null;
}

export interface HealthFactor {
  id: string;
  label: string;
  score: number; // 0-100
  weight: number;
  value: string;
  explain: string;
}

export interface HealthResult {
  score: number;
  factors: HealthFactor[];
}

/** 100 at `good`, 0 at `bad`, linear between. Works whether higher or lower is better. */
export function lerpScore(v: number, good: number, bad: number): number {
  const t = (v - good) / (bad - good);
  return Math.round(100 * Math.min(1, Math.max(0, 1 - t)));
}

const PLAN_SCORE: Record<HealthInputs["powerPlan"], number> = {
  ultimate: 100,
  high: 95,
  balanced: 70,
  saver: 20,
  unknown: 60,
};

export function computeHealth(i: HealthInputs): HealthResult {
  const netScore =
    i.pingMs === null
      ? 50
      : Math.round(
          0.5 * lerpScore(i.pingMs, 25, 150) +
            0.25 * lerpScore(i.jitterMs ?? 0, 3, 30) +
            0.25 * lerpScore(i.lossPct ?? 0, 0, 5),
        );

  const factors: HealthFactor[] = [
    {
      id: "memory",
      label: tr("ui.lib_healthScore.memoryPressure"),
      weight: 22,
      score: Math.min(lerpScore(i.ramAvailablePct, 35, 8), lerpScore(i.commitPct, 70, 97)),
      value: tr("ui.lib_healthScore.memoryValue", { available: i.ramAvailablePct.toFixed(0), commit: i.commitPct.toFixed(0) }),
      explain: tr("ui.lib_healthScore.lowAvailableMemoryOrA"),
    },
    {
      id: "bgcpu",
      label: tr("ui.lib_healthScore.backgroundCpu"),
      weight: 20,
      score: lerpScore(i.backgroundCpuPct, 5, 45),
      value: `${i.backgroundCpuPct.toFixed(0)}% used by background apps`,
      explain: tr("ui.lib_healthScore.cpuTimeUsedByApps"),
    },
    {
      id: "bggpu",
      label: tr("ui.lib_healthScore.backgroundGpu"),
      weight: 14,
      score: lerpScore(i.backgroundGpuPct, 3, 30),
      value: `${i.backgroundGpuPct.toFixed(0)}% used by background apps`,
      explain: tr("ui.lib_healthScore.browsersVideoAndOverlaysThat"),
    },
    {
      id: "disk",
      label: tr("ui.lib_healthScore.diskActivity"),
      weight: 10,
      score: lerpScore(i.diskActivePct, 15, 90),
      value: `${i.diskActivePct.toFixed(0)}% active time`,
      explain: "A busy disk slows asset streaming. This matters most on hard drives.",
    },
    {
      id: "network",
      label: tr("ui.lib_healthScore.networkQuality"),
      weight: 18,
      score: netScore,
      value:
        i.pingMs === null
          ? "Not measured yet"
          : `${i.pingMs.toFixed(0)} ms ping, ${(i.jitterMs ?? 0).toFixed(0)} ms jitter, ${(i.lossPct ?? 0).toFixed(1)}% loss`,
      explain: tr("ui.lib_healthScore.latencyJitterAndPacketLoss"),
    },
    {
      id: "power",
      label: tr("ui.lib_healthScore.powerPlan"),
      weight: 8,
      score: PLAN_SCORE[i.powerPlan],
      value: i.powerPlan === "unknown" ? "Unknown" : i.powerPlan[0]!.toUpperCase() + i.powerPlan.slice(1),
      explain: "Power saver caps CPU clocks. Balanced is fine on most desktops; High performance helps some laptops when plugged in.",
    },
    {
      id: "startup",
      label: tr("ui.lib_healthScore.startupLoad"),
      weight: 8,
      score: lerpScore(i.startupApps, 4, 20),
      value: tr("ui.lib_healthScore.startupValue", { count: i.startupApps }),
      explain: tr("ui.lib_healthScore.appsThatStartWithWindows"),
    },
  ];
  if (i.checkup) {
    const { problems, canImprove } = i.checkup;
    factors.push({
      id: "checkup",
      label: tr("ui.lib_healthScore.pcCheckup"),
      weight: 10,
      score: checkupScore(i.checkup),
      value: problems + canImprove === 0 ? "Nothing to fix" : `${problems} problem${problems === 1 ? "" : "s"}, ${canImprove} to improve`,
      explain: tr("ui.lib_healthScore.fromYourLastPcCheckup"),
    });
  }
  const total = factors.reduce((a, f) => a + f.weight, 0);
  const score = Math.round(factors.reduce((a, f) => a + f.score * f.weight, 0) / total);
  return { score, factors };
}

/** Health from one live sample (Home and the first-run Quick check use the same mapping).
 *  Background CPU/GPU are estimates until the per-process attribution of Step 7. */
export function healthFromSample(
  m: import("../backend/types").Metrics,
  sys: import("../backend/types").SystemSnapshot,
  gameRunning: boolean,
  checkup?: HealthInputs["checkup"],
): HealthResult {
  return computeHealth({
    ramAvailablePct: (m.ram.availableMB / m.ram.totalMB) * 100,
    commitPct: (m.ram.commitMB / m.ram.commitLimitMB) * 100,
    backgroundCpuPct: gameRunning ? Math.max(0, m.cpu - 38) : m.cpu * 0.6,
    backgroundGpuPct: gameRunning ? 2 : m.gpu.d3 * 0.7,
    diskActivePct: m.disk.activePct ?? 0,
    pingMs: m.ping?.ms ?? null,
    jitterMs: m.ping?.jitter ?? null,
    lossPct: m.ping?.loss ?? null,
    powerPlan: sys.info.power.plan,
    startupApps: sys.startupApps,
    checkup,
  });
}
