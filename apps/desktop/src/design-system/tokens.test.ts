import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { color, contrast, glassFill, hexToRgb, over, textAlpha } from "./tokens";

const css = readFileSync(new URL("../styles/tokens.css", import.meta.url), "utf8");
const WHITE = [255, 255, 255] as const;

/** Worst case behind a panel: the brightest backdrop spot (an accent orb at its peak alpha over the
 *  canvas) and the darkest (bare canvas). */
const backdrops = {
  canvas: hexToRgb(color.bg0),
  greenOrb: over(hexToRgb(color.green), 0.34, hexToRgb(color.bg1)),
  violetOrb: over(hexToRgb(color.violet), 0.26, hexToRgb(color.bg1)),
};

function panelColour(level: 1 | 2 | 3, behind: readonly [number, number, number]) {
  const [r, g, b, a] = glassFill[level];
  // Level 2 is blurred, which only averages the backdrop; the worst case is still the brightest spot.
  return over([r, g, b], a, behind);
}

describe("design tokens", () => {
  it("CSS and TS agree on colours", () => {
    for (const [name, hex] of [
      ["--bg-0", color.bg0],
      ["--bg-2", color.bg2],
      ["--accent-green", color.green],
      ["--accent-red", color.red],
      ["--accent-cyan", color.cyan],
      ["--accent-violet", color.violet],
      ["--accent-amber", color.amber],
      ["--danger", color.danger],
    ] as const) {
      expect(css, name).toMatch(new RegExp(`${name}: *${hex}`, "i"));
    }
    expect(css).toMatch(/--text-2: rgb\(255 255 255 \/ 0\.7\)/);
    expect(css).toMatch(/--glass-1-fill: rgb\(20 24 35 \/ 0\.62\)/);
    expect(css).toMatch(/--dur-base: 200ms/);
  });

  it("body text meets WCAG AA 4.5:1 on every glass level and backdrop", () => {
    for (const level of [1, 2, 3] as const) {
      for (const [name, behind] of Object.entries(backdrops)) {
        const bg = panelColour(level, behind);
        for (const t of ["t1", "t2"] as const) {
          const fg = over(WHITE, textAlpha[t], bg);
          expect(contrast(fg, bg), `${t} on level ${level} over ${name}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    }
  });

  it("neon accents and semantic colours meet 4.5:1 as text on panels", () => {
    for (const hex of [color.green, color.cyan, color.amber, color.danger, color.success, color.warning, color.info]) {
      for (const [name, behind] of Object.entries(backdrops)) {
        const bg = panelColour(1, behind);
        expect(contrast(hexToRgb(hex), bg), `${hex} over ${name}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("violet and red reach 3:1 (large text and UI components only)", () => {
    for (const hex of [color.violet, color.red]) {
      for (const behind of Object.values(backdrops)) {
        expect(contrast(hexToRgb(hex), panelColour(1, behind))).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it("the contrast helper matches known values", () => {
    expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 0);
    expect(contrast([118, 118, 118], [255, 255, 255])).toBeCloseTo(4.54, 1);
  });
});
