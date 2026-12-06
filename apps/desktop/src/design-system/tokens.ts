/** Design tokens for TypeScript (charts, canvas, motion). The CSS variables in styles/tokens.css are
 *  the source for styling; tokens.test.ts checks that both agree and that text contrast meets
 *  WCAG 2.2 AA on every glass level. */
import type { Transition } from "motion/react";

export const color = {
  bg0: "#05060a",
  bg1: "#0b0d14",
  bg2: "#121621",
  bg3: "#191e2b",
  green: "#1ef2a0",
  red: "#ff3d5a",
  cyan: "#2de2ff",
  violet: "#8b6cff",
  amber: "#ffb020",
  success: "#1ef2a0",
  warning: "#ffb020",
  danger: "#ff5c74",
  info: "#2de2ff",
} as const;

/** Text levels as white with this alpha. */
export const textAlpha = { t1: 0.94, t2: 0.7, t3: 0.42 } as const;

/** Glass level fills as [r, g, b, alpha] (Full quality). */
export const glassFill = {
  1: [20, 24, 35, 0.62],
  2: [14, 17, 26, 0.55],
  3: [18, 22, 32, 0.9],
} as const;

export const space = { 1: 4, 2: 8, 3: 12, 4: 16, 5: 24, 6: 32, 7: 48, 8: 64 } as const;
export const radius = { window: 28, panel: 22, control: 14, pill: 999 } as const;
export const duration = { fast: 120, base: 200, slow: 320 } as const;
export const z = { base: 0, raised: 10, shell: 50, drawer: 70, popover: 80, modal: 90, toast: 95, splash: 100 } as const;
export const blur = { full: 28, lite: 12, off: 0 } as const;

const ease = [0.2, 0.8, 0.2, 1] as const;
/** Page transitions: at most 200 ms (Step 3). */
export const pageTransition: Transition = { duration: duration.base / 1000, ease };
export const fastTransition: Transition = { duration: duration.fast / 1000, ease };

/* ---------- WCAG contrast (pure, unit-tested) ---------- */
type Rgb = readonly [number, number, number];

export function hexToRgb(hex: string): Rgb {
  const h = hex.replace("#", "");
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as unknown as Rgb;
}

/** Alpha-composites `top` (with `alpha`) over an opaque `bottom`. */
export function over(top: Rgb, alpha: number, bottom: Rgb): Rgb {
  return [0, 1, 2].map((i) => Math.round(top[i]! * alpha + bottom[i]! * (1 - alpha))) as unknown as Rgb;
}

function luminance([r, g, b]: Rgb): number {
  const f = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

export function contrast(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m) as [number, number];
  return (x + 0.05) / (y + 0.05);
}
