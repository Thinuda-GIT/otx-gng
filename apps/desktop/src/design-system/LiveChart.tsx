/** Canvas line/area chart (no chart library). Redraws only when data changes, inside rAF,
 *  and never while the UI is paused (game in foreground). DPR-aware. */
import { tr } from "../i18n";
import "../i18n/ui/designsystem_liveChart";
import { useEffect, useRef } from "react";
import { useLive } from "../store/live";

/** "#rgb" / "#rrggbb" → "r g b"; anything else unchanged. */
export function hexToRgb(c: string): string {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c.trim());
  if (!m) return c.trim();
  const h = m[1]!.length === 3 ? [...m[1]!].map((x) => x + x).join("") : m[1]!;
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).join(" ");
}

/** Canvas cannot read CSS variables, so "var(--x)" is resolved from the root element. Accepts
 *  "r g b" tokens and hex colour tokens (e.g. var(--accent), which holds "#1ef2a0"). */
export function resolveRgb(color: string): string {
  const m = /^var\((--[\w-]+)\)$/.exec(color.trim());
  if (!m) return hexToRgb(color);
  const v = getComputedStyle(document.documentElement).getPropertyValue(m[1]!).trim();
  // Tokens may themselves reference another var (e.g. --rgb-accent: var(--rgb-green))
  return v.startsWith("var(") ? resolveRgb(v) : hexToRgb(v) || "255 255 255";
}

export interface Series {
  values: number[];
  color: string; // "r g b"
  fill?: boolean;
  label?: string;
}

export interface LiveChartProps {
  series: Series[];
  max?: number; // fixed y max; auto when omitted
  height?: number;
  grid?: boolean;
  ariaLabel: string;
}

export function LiveChart({ series, max, height = 120, grid = true, ariaLabel }: LiveChartProps) {
  const ref = useRef<HTMLCanvasElement>(null);
  const paused = useLive((s) => s.paused);
  const frame = useRef(0);

  useEffect(() => {
    if (paused) return;
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => {
      const cv = ref.current;
      if (!cv) return;
      const dpr = window.devicePixelRatio || 1;
      const w = cv.clientWidth;
      const h = cv.clientHeight;
      if (w === 0 || h === 0) return;
      if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) {
        cv.width = Math.round(w * dpr);
        cv.height = Math.round(h * dpr);
      }
      const ctx = cv.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);

      if (grid) {
        ctx.strokeStyle = "rgba(255,255,255,0.06)";
        ctx.lineWidth = 1;
        for (let i = 1; i < 4; i++) {
          const y = Math.round((h * i) / 4) + 0.5;
          ctx.beginPath();
          ctx.moveTo(0, y);
          ctx.lineTo(w, y);
          ctx.stroke();
        }
      }
      const yMax = max ?? Math.max(1, ...series.flatMap((s) => s.values)) * 1.15;
      for (const s of series) {
        const n = s.values.length;
        if (n < 2) continue;
        const pts = s.values.map((v, i) => [(i / (n - 1)) * w, h - (Math.min(v, yMax) / yMax) * (h - 4) - 2] as const);
        ctx.beginPath();
        pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
        const rgb = resolveRgb(s.color).split(/\s+/).join(",");
        ctx.strokeStyle = `rgba(${rgb},0.95)`;
        ctx.lineWidth = 2;
        ctx.lineJoin = "round";
        ctx.shadowColor = `rgba(${rgb},0.6)`;
        ctx.shadowBlur = 8;
        ctx.stroke();
        ctx.shadowBlur = 0;
        if (s.fill) {
          ctx.lineTo(w, h);
          ctx.lineTo(0, h);
          ctx.closePath();
          const g = ctx.createLinearGradient(0, 0, 0, h);
          g.addColorStop(0, `rgba(${rgb},0.28)`);
          g.addColorStop(1, `rgba(${rgb},0)`);
          ctx.fillStyle = g;
          ctx.fill();
        }
      }
    });
    return () => cancelAnimationFrame(frame.current);
  }, [series, max, grid, paused]);

  return <canvas ref={ref} role="img" aria-label={chartSummary(ariaLabel, series)} className="block w-full" style={{ height }} />;
}

/** Text summary for screen readers: latest, low and high of each series (Step 3 accessibility). */
export function chartSummary(label: string, series: Series[]): string {
  const parts = series
    .filter((s) => s.values.length > 0)
    .map((s) => {
      const v = s.values;
      const r = (n: number) => (Math.abs(n) >= 10 ? Math.round(n) : Math.round(n * 10) / 10);
      const name = s.label ? `${s.label}: ` : "";
      return name + tr("ui.designsystem_liveChart.nowLowHigh", { now: r(v[v.length - 1]!), low: r(Math.min(...v)), high: r(Math.max(...v)) });
    });
  return parts.length ? `${label}. ${parts.join("; ")}.` : `${label}. ${tr("ui.designsystem_liveChart.noData")}`;
}

/** Tiny sparkline, used as a faint "heartbeat" behind key stats. */
export function Sparkline({ values, color, height = 36, label = tr("ui.designsystem_liveChart.trend") }: { values: number[]; color: string; height?: number; label?: string }) {
  return <LiveChart series={[{ values, color, fill: true }]} height={height} grid={false} ariaLabel={label} />;
}
