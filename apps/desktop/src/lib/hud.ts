/** Mini HUD (Step 13) preview: the same lines the native HUD draws (crates/otx-hud/src/logic.rs;
 *  both are tested against the same strings). The HUD itself is a native window, not this. */
import { tr } from "../i18n";
import "../i18n/ui/lib_hud";
import type { HudStyle } from "../backend/generated/HudStyle";

export interface HudValues {
  fps: number | null;
  low1Fps: number | null;
  frameMs: number | null;
  cpuPct: number | null;
  gpuPct: number | null;
  gpuTempC: number | null;
  pingMs: number | null;
  /** Measured to the first internet hop, not the game's server ("ISP ping"). */
  pingIsHop: boolean;
}

export type HudRole = "label" | "value" | "main" | "frames";
export interface HudSeg {
  text: string;
  role: HudRole;
}

const num = (v: number | null, d: number) => (v === null || !Number.isFinite(v) ? "—" : v.toFixed(d));

export function hudLines(style: HudStyle, v: HudValues): HudSeg[][] {
  const fps: HudSeg = { text: num(v.fps, 0), role: "main" };
  const low: HudSeg = { text: num(v.low1Fps, 0), role: "frames" };
  const ft: HudSeg = { text: tr("ui.lib_hud.ms", { frameMs1: num(v.frameMs, 1) }), role: "frames" };
  const cpu: HudSeg = { text: `${num(v.cpuPct, 0)}%`, role: "value" };
  const gpu: HudSeg = { text: `${num(v.gpuPct, 0)}%`, role: "value" };
  const temp: HudSeg = { text: `${num(v.gpuTempC, 0)}°C`, role: "value" };
  const ping: HudSeg = { text: tr("ui.lib_hud.ms2", { pingMs0: num(v.pingMs, 0) }), role: "value" };
  const l = (text: string): HudSeg => ({ text, role: "label" });
  const pingLabel = l(v.pingIsHop ? "ISP ping " : "Ping ");
  return style === "minimal"
    ? [[fps, l(" FPS   1% "), low, l("   "), ft, l("   CPU "), cpu, l("   GPU "), gpu, l(" "), temp, l("   "), pingLabel, ping]]
    : [
        [fps, l(" FPS   1% low "), low, l("   "), ft],
        [l("CPU "), cpu, l("   GPU "), gpu, l(" "), temp, l("   "), pingLabel, ping],
      ];
}

/** Colours of the native HUD (crates/otx-hud/src/win.rs). */
export const HUD_COLOURS: Record<HudStyle, { bg: string } & Record<HudRole, string>> = {
  minimal: { bg: "rgb(16,18,22)", label: "rgb(150,156,166)", value: "rgb(242,244,247)", main: "rgb(242,244,247)", frames: "rgb(242,244,247)" },
  neon: { bg: "rgb(10,12,26)", label: "rgb(125,135,180)", value: "rgb(230,236,255)", main: "rgb(0,236,255)", frames: "rgb(255,92,205)" },
};

export const SAMPLE: HudValues = { fps: 143.6, low1Fps: 97.2, frameMs: 6.96, cpuPct: 34.4, gpuPct: 91.6, gpuTempC: 71, pingMs: 28.3, pingIsHop: false };
