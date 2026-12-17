// Release smoke test (CI only, via tools/ci/release-smoke.ps1 on a disposable GitHub runner).
// Drives the INSTALLED app through WebView2's DevTools port: the real Core service, no mock.
// Checks the Core connects, runs one boost and its revert, and screenshots every page.
// Not a Playwright test file (no .spec), so `npx playwright test` never picks it up.
import { chromium } from "@playwright/test";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const out = process.argv[2] ?? "smoke-shots";
const JOURNAL = "C:/ProgramData/OTX.GNG/journal.json";
/** Every page, by its sidebar label (same list as e2e/ui.spec.ts). */
const PAGES = [
  "Home",
  "Library",
  "Sessions",
  "PC Checkup",
  "PC Boost",
  "Benchmark Lab",
  "Usage Monitor",
  "Network Analyzer",
  "Traffic Shaper",
  "Connections",
  "Multi Internet",
  "Community Servers",
  "General Settings",
];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(out, { recursive: true });

function journalCount() {
  if (!existsSync(JOURNAL)) return 0;
  try {
    const v = JSON.parse(readFileSync(JOURNAL, "utf8"));
    return Array.isArray(v) ? v.length : (v.entries?.length ?? 0);
  } catch (e) {
    return `unreadable (${e.message})`;
  }
}

async function connect() {
  for (let i = 0; i < 90; i++) {
    try {
      return await chromium.connectOverCDP("http://127.0.0.1:9222");
    } catch {
      await sleep(1000);
    }
  }
  throw new Error("the app's WebView2 DevTools port 9222 never opened");
}

const browser = await connect();
const ctx = browser.contexts()[0];
let page = ctx.pages().find((p) => !p.url().startsWith("devtools"));
if (!page) page = await ctx.waitForEvent("page", { timeout: 60_000 });
const pageErrors = [];
page.on("pageerror", (e) => pageErrors.push(e.message));
page.on("console", (m) => m.type() === "error" && console.log(`console error: ${m.text()}`));
await page.waitForLoadState();
console.log(`app URL: ${page.url()}`);

// Mark first run done so the wizard stays shut, then reload with that setting.
await page.evaluate(() => {
  const key = "otx-gng.settings";
  const s = JSON.parse(localStorage.getItem(key) ?? '{"state":{},"version":2}');
  s.state = { ...s.state, firstRunDone: true, reduceMotion: "on" };
  localStorage.setItem(key, JSON.stringify(s));
});
await page.reload();
await page.locator("#boot-splash").waitFor({ state: "detached", timeout: 60_000 });

const shot = (name) => page.screenshot({ path: join(out, `${name}.png`) });
/** The Core badge's own text: an element whose whole text is one of the badge labels. */
const BADGE_LABELS = [
  "Checking…",
  "Connected · Safe Mode",
  "Connected · developer console",
  "Connected",
  "Not running",
  "Untrusted pipe: not connected",
  "Refused by the Core",
  "OTX needs to be repaired or restarted",
  "Error",
];
const badge = () =>
  page.evaluate((labels) => {
    for (const el of document.querySelectorAll("body *")) {
      if (el.children.length) continue;
      const text = (el.textContent ?? "").trim();
      if (labels.includes(text)) return text;
    }
    return "(no Core badge found)";
  }, BADGE_LABELS);
const connected = (b) => /^connected/i.test(b);

// 1. The Core service accepts the installed app.
for (let i = 0; i < 60 && !connected(await badge()); i++) await sleep(1000);
if ((await badge()) === "(no Core badge found)") {
  // Not on this page: Settings always shows it.
  await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: /^General Settings/ }).click();
  for (let i = 0; i < 10 && !connected(await badge()); i++) await sleep(1000);
}
if (!connected(await badge())) {
  await shot("00-core-not-connected");
  throw new Error(`the app did not connect to the Core: badge says "${await badge()}"`);
}
console.log(`Core badge: ${await badge()}`);
await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: /^Home/ }).click();
await sleep(1500);
await shot("01-home-ready");

// 2. One real boost, then its revert (long timeouts: pausing services can be slow, 0.3.1 fix).
const before = journalCount();
const t0 = Date.now();
await page.getByRole("button", { name: /^BOOST/ }).first().click();
await page.getByRole("button", { name: /^ACTIVE/ }).waitFor({ timeout: 180_000 });
const during = journalCount();
console.log(`boost active after ${((Date.now() - t0) / 1000).toFixed(1)} s; journal entries ${before} -> ${during}; badge "${await badge()}"`);
await shot("02-home-boost-active");

const t1 = Date.now();
await page.getByRole("button", { name: "End boost and revert" }).click();
await page.getByRole("button", { name: /^BOOST Ready/ }).waitFor({ timeout: 180_000 });
await sleep(2000);
const after = journalCount();
console.log(`boost ended after ${((Date.now() - t1) / 1000).toFixed(1)} s; journal entries now ${after}`);
await shot("03-home-after-revert");

// 3. Every page opens (screenshots for review).
for (const [i, name] of PAGES.entries()) {
  const label = new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}( New)?$`);
  await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: label }).click();
  await sleep(1500);
  await shot(`page-${String(i + 1).padStart(2, "0")}-${name.toLowerCase().replace(/\s+/g, "-")}`);
}
const finalBadge = await badge();
console.log(`final Core badge: ${finalBadge}`);
await browser.close();

const problems = [];
// A bare runner may have nothing to calm, so no journal entries is a note, not a failure.
if (typeof during !== "number" || during <= before) console.log(`NOTE: the boost journaled no changes (${before} -> ${during})`);
if (after !== 0) problems.push(`changes left in the journal after the revert: ${after}`);
if (!connected(finalBadge)) problems.push(`Core badge ended as "${finalBadge}"`);
for (const e of pageErrors) problems.push(`page error: ${e}`);
if (problems.length) {
  for (const p of problems) console.log(`FAIL: ${p}`);
  process.exit(1);
}
console.log("Release smoke OK: Core connected, boost applied and fully reverted, every page opened.");
