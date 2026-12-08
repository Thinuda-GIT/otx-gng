import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import en from "./en.json";
import { pseudo } from "./pseudo";
import { NETWORK_REQUESTS } from "../lib/privacy";

type Tree = { [k: string]: string | Tree };

function keys(t: Tree, pre = ""): string[] {
  return Object.entries(t).flatMap(([k, v]) => (typeof v === "string" ? [pre + k] : keys(v, `${pre}${k}.`)));
}

const ROOT = join(__dirname, "..");
const ui: Tree = {};
for (const f of readdirSync(join(__dirname, "ui", "en-US"))) ui[f.replace(/\.json$/, "")] = JSON.parse(readFileSync(join(__dirname, "ui", "en-US", f), "utf8"));
const ALL = new Set([...keys(en as Tree), ...keys(ui, "ui.")]);
/** A key exists as itself or as i18next plural forms (`_one` / `_other`). */
const has = (k: string) => ALL.has(k) || (ALL.has(`${k}_one`) && ALL.has(`${k}_other`));

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) return f === "generated" ? [] : sources(p);
    return /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) ? [p] : [];
  });
}

describe("translations (Step 16)", () => {
  it("every key the code uses exists in the English files (CI fails on missing keys)", () => {
    const missing: string[] = [];
    for (const file of sources(ROOT)) {
      const src = readFileSync(file, "utf8");
      for (const m of src.matchAll(/\b(?:tr|t|i18n\.t)\(\s*"([a-zA-Z0-9_.]+)"/g)) if (!has(m[1]!)) missing.push(`${file.slice(ROOT.length)}: ${m[1]}`);
    }
    expect(missing).toEqual([]);
  });

  it("each file's strings are registered by the module the file imports", () => {
    for (const file of sources(ROOT)) {
      const src = readFileSync(file, "utf8");
      const used = new Set([...src.matchAll(/\btr\(\s*"ui\.([a-zA-Z0-9_]+)\./g)].map((m) => m[1]!));
      for (const ns of used) expect(src.includes(`i18n/ui/${ns}"`), `${file.slice(ROOT.length)} uses ui.${ns} without importing it`).toBe(true);
    }
  });

  it("keys built at run time exist (Privacy panel, accents, verdicts)", () => {
    for (const r of NETWORK_REQUESTS) {
      expect(ALL.has(`ui.pages_settings_privacyPanel.${r.id}`), r.id).toBe(true);
      expect(ALL.has(`ui.pages_settings_privacyPanel.${r.id}Detail`), r.id).toBe(true);
      expect(ALL.has(`ui.pages_settings_privacyPanel.${r.when}`), r.when).toBe(true);
    }
    for (const c of ["high", "medium", "low"]) expect(ALL.has(`ui.components_verdictCard.confidence_${c}`)).toBe(true);
    for (const a of ["allow", "block", "limit"]) expect(ALL.has(`ui.pages_trafficShaper.action_${a}`)).toBe(true);
    for (const w of ["frames1k", "frames10k", "ping"]) expect(ALL.has(`ui.lib_benchStats.notMeasured_${w}`)).toBe(true);
  });

  it("plurals use i18next forms", async () => {
    const { tr } = await import(".");
    await import("./ui/pages_home");
    expect(tr("ui.pages_home.itemToLookAt", { count: 1 })).toBe("1 item to look at");
    expect(tr("ui.pages_home.itemToLookAt", { count: 3 })).toBe("3 items to look at");
  });

  it("the pseudo-locale accents text, keeps placeholders and tags, and is about 30% longer", () => {
    const p = pseudo("Saved {{count}} files in <b>Downloads</b>");
    expect(p.startsWith("[") && p.endsWith("]")).toBe(true);
    expect(p).toContain("{{count}}");
    expect(p).toContain("<b>");
    expect(p).not.toMatch(/Saved|files/);
    expect(p.length).toBeGreaterThan("Saved {{count}} files in <b>Downloads</b>".length * 1.2);
  });
});

describe("privacy list (Step 16)", () => {
  it("PRIVACY.md describes every request the Privacy panel lists", () => {
    const doc = readFileSync(join(ROOT, "..", "..", "..", "docs", "PRIVACY.md"), "utf8");
    const names = (ui["pages_settings_privacyPanel"] as Record<string, string>)!;
    const absent = NETWORK_REQUESTS.filter((r) => !doc.includes(`**${names[r.id]}**`)).map((r) => names[r.id]);
    expect(absent).toEqual([]);
  });

  it("optional requests are off by default", async () => {
    const { DEFAULT_SETTINGS } = await import("../store/settings");
    for (const r of NETWORK_REQUESTS) if (r.setting) expect(DEFAULT_SETTINGS[r.setting], r.id).toBe(false);
  });
});
