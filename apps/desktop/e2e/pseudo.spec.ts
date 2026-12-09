import { expect, test, type Page } from "@playwright/test";
import { readFileSync, readdirSync } from "node:fs";
import ts from "typescript";

/** Text that comes from catalogs and the backend, not from the UI's own code: the data files
 *  (games, processes, Tweak Cards…) and the browser preview's mock data. Translating catalogs is a
 *  separate job (docs/TRANSLATING.md); this test is about hard-coded UI text. */
function catalogStrings(): string[] {
  const out = new Set<string>();
  const walk = (v: unknown) => {
    if (typeof v === "string") {
      if (v.length >= 6 || /\s/.test(v)) out.add(v);
    } else if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === "object") Object.values(v).forEach(walk);
  };
  const dirs = ["../../data", "../../crates/otx-tweaks/data"];
  for (const d of dirs) for (const f of readdirSync(d).filter((x) => x.endsWith(".json"))) walk(JSON.parse(readFileSync(`${d}/${f}`, "utf8")));
  // The preview backend's invented data and messages (mock*.ts): every string literal in them.
  for (const f of readdirSync("src/backend").filter((x) => /^mock.*\.ts$/.test(x))) {
    const sf = ts.createSourceFile(f, readFileSync(`src/backend/${f}`, "utf8"), ts.ScriptTarget.Latest, true);
    const visit = (n: ts.Node) => {
      if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) walk(n.text);
      else if (ts.isTemplateExpression(n)) [n.head.text, ...n.templateSpans.map((s) => s.literal.text)].forEach((x) => walk(x.trim()));
      ts.forEachChild(n, visit);
    };
    visit(sf);
  }
  return [...out].sort((a, b) => b.length - a.length);
}
const CATALOG = catalogStrings();

/** Step 16 "done when": with the pseudo-locale every UI string is accented, so plain English
 *  words left on any page are hard-coded text. Data (game, app and server names from the
 *  backend, units, brand) is allowed by the list below. */
const DATA = new Set(
  [
    // brand and product names
    "OTX", "GNG", "Thinuda", "Windows", "Microsoft", "Steam", "Epic", "Discord", "Valorant", "Riot", "Vanguard", "Fortnite", "Apex", "Legends", "Counter", "Strike",
    "Battle", "Xbox", "Ubisoft", "Connect", "Cloudflare", "Google", "Quad9", "NVIDIA", "GeForce", "Intel", "Core", "AMD", "Ryzen", "Radeon", "Realtek", "Chrome",
    "Spotify", "OneDrive", "Teams", "Edge", "WireGuard", "GitHub", "LibreHardwareMonitor", "PresentMon", "DB-IP", "Wi-Fi", "Ethernet", "DNS", "GPU", "CPU", "RAM",
    // key names in hotkeys, words inside product names
    "Shift", "Ctrl", "Quad", "Thinuda",
  ].map((w) => w.toLowerCase()),
);

/** Visible text nodes with a plain-English word (4+ ASCII letters incl. a vowel the pseudo-locale
 *  would have accented), outside [ … ] pseudo strings and code-like text. */
async function leftovers(page: Page): Promise<string[]> {
  const texts = await page.evaluate(() => {
    const out: string[] = [];
    const walker = document.createTreeWalker(document.getElementById("root")!, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const el = n.parentElement;
      if (!el || el.closest("[aria-hidden='true'], script, style, .num, code, pre, input, option")) continue;
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      const t = (n.textContent ?? "").trim();
      if (t) out.push(t);
    }
    for (const el of Array.from(document.querySelectorAll("#root [aria-label], #root [title], #root [placeholder]"))) {
      for (const a of ["aria-label", "title", "placeholder"]) {
        const v = el.getAttribute(a);
        if (v) out.push(v);
      }
    }
    return out;
  });
  const bad: string[] = [];
  // Strings were measured in the browser; the catalog check runs here in Node.
  for (const t of texts) {
    if (/^[\w.-]+\.(exe|json|zip|csv)$/i.test(t)) continue; // an example file name
    let outside = t.replace(/\[[^\]]*\]/g, " ");
    for (const c of CATALOG) if (outside.includes(c)) outside = outside.split(c).join(" ");
    const words = outside.match(/[A-Za-z][A-Za-z'-]{3,}/g) ?? [];
    const english = words.filter((w) => /[aeiou]/i.test(w) && !DATA.has(w.toLowerCase()) && !/^[A-Z0-9-]+$/.test(w) && !/[a-z][A-Z]/.test(w));
    if (english.length) bad.push(t.slice(0, 120));
  }
  return [...new Set(bad)];
}

test("pseudo-locale: no untranslated text on any page (Step 16)", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.addInitScript(() => {
    localStorage.setItem("otx-gng.settings", JSON.stringify({ state: { glassQuality: "off", firstRunDone: true, reduceMotion: "on", language: "pseudo" }, version: 3 }));
  });
  await page.goto("/");
  await expect(page.locator("#boot-splash")).toHaveCount(0, { timeout: 20_000 }); // the first page load on a cold CI runner can take >5 s
  const nav = page.locator("nav [role=group] li button");
  const count = await nav.count();
  expect(count).toBeGreaterThan(8);
  const found: Record<string, string[]> = {};
  for (let i = 0; i < count; i++) {
    const b = nav.nth(i);
    if (!(await b.isVisible())) continue;
    await b.click();
    await page.waitForTimeout(500);
    const l = await leftovers(page);
    if (l.length) found[`page ${i} (${await b.innerText()})`] = l;
  }
  expect(found, "plain English left in the pseudo-locale").toEqual({});
});
