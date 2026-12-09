import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

/** Every page, by its sidebar label (src/i18n/en.json → nav). */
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
const SIZES = [
  { width: 1024, height: 640 },
  { width: 1920, height: 1080 },
];
const GLASS = ["full", "lite"] as const;

/** Settings are persisted by zustand under this key; first run is marked done so the wizard stays shut. */
async function boot(page: Page, glass: (typeof GLASS)[number], query = "", extra: Record<string, unknown> = {}) {
  await page.addInitScript(
    ([g, x]) => {
      localStorage.setItem("otx-gng.settings", JSON.stringify({ state: { glassQuality: g, firstRunDone: true, reduceMotion: "on", ...x }, version: 2 }));
    },
    [glass, extra] as const,
  );
  await page.goto(`/${query}`);
  await expect(page.locator("#boot-splash")).toHaveCount(0, { timeout: 20_000 }); // the first page load on a cold CI runner can take >5 s
}

async function open(page: Page, name: string) {
  // A "New" badge is part of the button's name.
  const label = new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}( New)?$`);
  await page.getByRole("navigation", { name: "Main" }).getByRole("button", { name: label }).click();
  await page.waitForTimeout(400); // page chunk + one metrics tick
}

/** Nothing may spill sideways out of the content area. */
async function expectNoHorizontalOverflow(page: Page) {
  const over = await page.evaluate(() => {
    const main = document.getElementById("main")!;
    return main.scrollWidth - main.clientWidth;
  });
  expect(over, "horizontal overflow in #main (px)").toBeLessThanOrEqual(1);
}

async function expectAccessible(page: Page, label: string) {
  const r = await new AxeBuilder({ page }).include("#root").analyze();
  const bad = r.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
  expect(bad.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).slice(0, 3).join(", ")}`), label).toEqual([]);
}

for (const size of SIZES) {
  for (const glass of GLASS) {
    test(`pages at ${size.width}x${size.height}, glass ${glass}`, async ({ page }) => {
      await page.setViewportSize(size);
      await boot(page, glass);
      for (const name of PAGES) {
        await open(page, name);
        await expect(page.locator("h1").first()).toBeVisible();
        await expectNoHorizontalOverflow(page);
        await page.screenshot({ path: `test-results/shots/${size.width}x${size.height}-${glass}-${name.replace(/\W+/g, "_")}.png` });
        if (size.width === 1024 && glass === "full") await expectAccessible(page, name);
      }
    });
  }
}

test("component gallery: every state, accessible", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full", "?gallery");
  await expect(page.locator("[data-gallery]")).toBeVisible();
  await page.screenshot({ path: "test-results/shots/gallery.png", fullPage: true });
  await expectAccessible(page, "gallery");
  await page.getByRole("button", { name: "Open confirm dialog" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expectAccessible(page, "confirm dialog");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("truncated text gets its full text as a tooltip", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 640 });
  await boot(page, "full", "?gallery");
  const label = page.getByText("A very long label that has to be truncated with a tooltip");
  await label.hover();
  await expect(label).toHaveAttribute("title", /A very long label/);
});

test("keyboard: tabs, table rows and Revert everything", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full", "?gallery");
  const tabs = page.getByRole("tablist", { name: "Example tabs" });
  await tabs.getByRole("tab", { name: "Overview" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(tabs.getByRole("tab", { name: /Details/ })).toBeFocused();
  await expect(tabs.getByRole("tab", { name: /Details/ })).toHaveAttribute("aria-selected", "true");

  const table = page.getByRole("table", { name: "Example table" });
  await table.getByRole("row").nth(1).focus();
  await page.keyboard.press("ArrowDown");
  await expect(table.locator('[data-index="1"]')).toBeFocused();
  await page.keyboard.press("End");
  await expect(table.locator('[data-index="199"]')).toBeFocused();

  await page.getByRole("button", { name: "Revert everything" }).click();
  await expect(page.getByRole("dialog", { name: "Revert everything?" })).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("page switch stays within 150 ms (median of 20)", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await boot(page, "full");
  // Warm the page chunks first; the budget is for switching, not first download.
  for (const name of PAGES) await open(page, name);
  const times: number[] = [];
  for (let i = 0; i < 20; i++) {
    const name = i % 2 ? "Usage Monitor" : "Home";
    // Measured inside the page: click → the new page's heading is in the DOM → next painted frame.
    const ms = await page.evaluate(async (label) => {
      const btn = [...document.querySelectorAll<HTMLButtonElement>('nav[aria-label="Main"] button')].find((b) => b.textContent?.trim() === label)!;
      const t0 = performance.now();
      btn.click();
      await new Promise<void>((done) => {
        const check = () =>
          [...document.querySelectorAll("h1")].some((h) => h.textContent?.toLowerCase() === label.toLowerCase())
            ? requestAnimationFrame(() => done())
            : requestAnimationFrame(check);
        check();
      });
      return performance.now() - t0;
    }, name);
    times.push(Math.round(ms));
  }
  times.sort((a, b) => a - b);
  const median = times[10]!;
  console.log(`page switch median ${median} ms (${times.join(", ")})`);
  expect(median).toBeLessThanOrEqual(150);
});

/** Home Boost 2.0 (Step 4): Ready → Boosting → Active → End → Ready, with a screenshot of each state. */
test("home boost: every state", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  const orb = page.getByRole("button", { name: /^(BOOST|BOOSTING|ACTIVE|REVERTING|DRY RUN)/ });
  await expect(orb).toHaveAccessibleName(/^BOOST/);
  await page.screenshot({ path: "test-results/shots/home-ready.png" });

  await orb.click();
  await expect(orb).toHaveAccessibleName(/^BOOSTING/);
  await expect(page.getByRole("list", { name: /steps/i }).first()).toBeVisible();
  await page.screenshot({ path: "test-results/shots/home-boosting.png" });

  await expect(orb).toHaveAccessibleName(/^ACTIVE/, { timeout: 10_000 });
  await expect(page.getByRole("button", { name: "End boost and revert" })).toBeVisible();
  await expectAccessible(page, "home active");
  await page.screenshot({ path: "test-results/shots/home-active.png" });

  await page.getByRole("button", { name: "End boost and revert" }).click();
  await expect(orb).toHaveAccessibleName(/^BOOST Ready/, { timeout: 10_000 });
  await expect(page.getByRole("button", { name: "End boost and revert" })).toHaveCount(0);
});

test("home boost: dry run changes nothing", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full", "", { dryRun: true });
  const orb = page.getByRole("button", { name: /^(BOOST|BOOSTING|ACTIVE|REVERTING|DRY RUN)/ });
  await orb.click();
  await expect(orb).toHaveAccessibleName(/^DRY RUN/, { timeout: 10_000 });
  await expect(page.getByRole("button", { name: "End boost and revert" })).toHaveCount(0);
  await page.screenshot({ path: "test-results/shots/home-dry.png" });
});

test("first-run wizard: quick check, preset, privacy off by default", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full", "", { firstRunDone: false });
  const dlg = page.getByRole("dialog", { name: "Welcome to OTX.GNG" });
  await expect(dlg).toBeVisible();
  const next = dlg.getByRole("button", { name: "Next" });
  await next.click(); // Your PC
  await next.click(); // Quick check
  await expect(dlg.getByText(/Nothing has been changed|Nothing stands out|first reading/)).toBeVisible();
  await next.click(); // Safety
  await next.click(); // Preset
  await expect(dlg.getByRole("radio", { name: /Only what works/ })).toBeChecked();
  await dlg.getByRole("radio", { name: /Custom/ }).check();
  await expectAccessible(page, "wizard preset");
  await next.click(); // Your choices
  await expect(dlg.getByRole("switch", { name: "Download community server lists" })).not.toBeChecked();
  await expect(dlg.getByRole("switch", { name: "Show ping when no game runs" })).not.toBeChecked(); // optional requests off by default
  await page.screenshot({ path: "test-results/shots/wizard-choices.png" });
  await dlg.getByRole("button", { name: "Finish" }).click();
  await expect(dlg).toHaveCount(0);
  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("otx-gng.settings")!).state.preferredPreset);
  expect(saved).toBe("custom");
});

/** Sessions (Step 5): report, "What happened", compare warning, export, marks, delete. */
test("sessions: report, compare, export, marks", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "Sessions");
  await expect(page.getByText(/stutters started within 1 s of heavy disk use by OneDrive\.exe \(likely related\)/)).toBeVisible();
  await expect(page.getByRole("group", { name: "Bottleneck: Storage hitches" })).toBeVisible();
  await page.getByText("How we decided").first().click();
  await expect(page.getByText(/stutters started within 1 s of disk latency ≥ 20 ms/)).toBeVisible();
  await page.screenshot({ path: "test-results/shots/sessions-report.png", fullPage: true });
  await expectAccessible(page, "sessions");

  await page.getByLabel(/Compare with/).selectOption({ index: 1 });
  await expect(page.getByText("One session each — not a controlled test. Use Benchmark Lab for proof.")).toBeVisible();
  await expect(page.getByRole("table", { name: "Session comparison" })).toBeVisible();

  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "JSON" }).click();
  expect((await download).suggestedFilename()).toMatch(/^OTX\.GNG Counter-Strike 2 session 3\.json$/);

  // Too few frames for the 1 % low → says so instead of a number.
  await page.getByRole("list", { name: "Recorded sessions" }).getByRole("button", { name: /VALORANT/ }).click();
  await expect(page.getByText("Not enough frames (needs 1,000)")).toBeVisible();

  await page.getByRole("textbox", { name: "Program file name" }).fill("MyIndieGame.exe");
  await page.getByRole("button", { name: "This is a game" }).click();
  const marks = page.getByRole("list", { name: "Your marks" });
  await expect(marks.getByText("myindiegame.exe")).toBeVisible();
  await marks.getByRole("button", { name: "Remove" }).click();
  await expect(page.getByRole("list", { name: "Your marks" })).toHaveCount(0);

  await page.getByRole("button", { name: "Delete" }).click();
  await page.getByRole("dialog", { name: "Delete this session?" }).getByRole("button", { name: "Delete" }).click();
  await expect(page.getByRole("list", { name: "Recorded sessions" }).getByRole("button")).toHaveCount(2);
});

/** Step 6: the live analyzer replaces "Why is my game slow?" and shows on the active game card. */
test("bottleneck analyzer: live in Usage Monitor and on Home", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full", "", { simulateGameId: "valorant" });
  await expect(page.getByText("Live bottleneck (last 30 s)")).toBeVisible({ timeout: 15_000 });
  await open(page, "Usage Monitor");
  await expect(page.getByRole("button", { name: "Why is my game slow?" })).toHaveCount(0);
  await page.waitForTimeout(11_000); // at least 10 s of samples
  await page.getByRole("button", { name: "Bottleneck Analyzer" }).click();
  const dlg = page.getByRole("dialog", { name: "Bottleneck Analyzer" });
  await expect(dlg.getByRole("group", { name: /^Bottleneck: / })).toBeVisible();
  await expect(dlg.getByText(/confidence/)).toBeVisible();
  await expectAccessible(page, "analyzer");
  await page.screenshot({ path: "test-results/shots/analyzer.png" });
});

/** Step 7: PC Checkup scan, Fix all safe items, the refresh-rate keep/revert countdown, and Home. */
test("pc checkup: scan, fix safe items, refresh countdown, home card", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "PC Checkup");
  await page.getByRole("button", { name: "Run a quick scan" }).click();
  await expect(page.getByRole("status").filter({ hasText: /^Quick scan/ })).toBeVisible({ timeout: 5_000 });
  await expect(page.getByRole("listitem", { name: "SSD TRIM: Problem" })).toBeVisible();
  await expectAccessible(page, "checkup");
  await page.screenshot({ path: "test-results/shots/checkup.png" });

  const fixAll = page.getByRole("button", { name: /^Fix all safe items \(\d+\)$/ });
  await fixAll.click();
  const dlg = page.getByRole("dialog", { name: /^Fix \d+ safe items\?$/ });
  await expect(dlg.getByText(/Re-enable SSD TRIM/).first()).toBeVisible();
  await dlg.getByRole("button", { name: "Fix all" }).click();
  await expect(page.getByRole("button", { name: "Fix all safe items (0)" })).toBeDisabled({ timeout: 10_000 });
  await page.getByRole("radio", { name: "All checks" }).click();
  await expect(page.getByRole("listitem", { name: "SSD TRIM: OK" })).toBeVisible({ timeout: 10_000 });

  // Refresh rate: no answer within 15 s switches back.
  await page.getByRole("listitem", { name: /^Refresh rate/ }).getByRole("button", { name: "Switch and confirm" }).click();
  const keep = page.getByRole("dialog", { name: "Keep these display settings?" });
  await expect(keep.getByRole("timer")).toContainText("60 Hz");
  await page.screenshot({ path: "test-results/shots/checkup-keep.png" });
  await keep.getByRole("button", { name: "Keep 144 Hz" }).click();
  await expect(page.getByRole("listitem", { name: /^Refresh rate.*: OK$/ })).toBeVisible({ timeout: 5_000 });

  await open(page, "Home");
  await expect(page.getByRole("button", { name: "Open PC Checkup" })).toBeVisible();
});

/** Step 8.2/8.3: a manual Clean on healthy memory explains first; DNS says what it does not do. */
test("ram cleaner: healthy memory asks first; dns honest label", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "PC Boost");
  await page.getByRole("tab", { name: "RAM Cleaner" }).click();
  await expect(page.getByText("Healthy", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Clean", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Memory is healthy" });
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Cancel" }).click();
  await expect(ask).toHaveCount(0);
  await page.getByRole("tab", { name: "DNS Optimizer" }).click();
  await expect(page.getByText("Faster lookups when connections start. It does not change in-game ping.")).toBeVisible();
});

/** Step 8.1: Tweak Cards with Part 5 details; presets preview before they apply. */
test("pc boost: tweak cards and Only what works preset", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "PC Boost");
  await page.getByRole("button", { name: "When it helps, side effects" }).first().click();
  await expect(page.getByText("How to tell if it helps").first()).toBeVisible();
  await expectAccessible(page, "tweak cards");
  await page.screenshot({ path: "test-results/shots/boost-cards.png" });
  await page.getByRole("radio", { name: /^Only what works/ }).click();
  const dlg = page.getByRole("dialog", { name: "Apply “Only what works”?" });
  await expect(dlg).toBeVisible();
  await dlg.getByRole("button", { name: "Apply" }).click();
  await expect(page.getByText("Only what works applied")).toBeVisible();
  await page.getByRole("button", { name: "Test this on my PC" }).first().click();
  await expect(page.getByRole("tab", { name: "One tweak" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("combobox", { name: "Tweak" })).toHaveValue(/.+/);
});

test("pc boost: startup tab turns an app off like Task Manager", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "PC Boost");
  await page.getByRole("tab", { name: /Startup/ }).click();
  const apps = page.getByRole("list", { name: "Startup apps" });
  await expect(apps.getByRole("listitem", { name: "Discord" })).toBeVisible();
  await expectAccessible(page, "startup tab");
  await page.screenshot({ path: "test-results/shots/boost-startup.png" });
  await apps.getByRole("switch", { name: "Discord starts with Windows" }).click();
  await expect(page.getByText("Discord won't start with Windows")).toBeVisible();
  await expect(apps.getByRole("switch", { name: "Discord starts with Windows" })).not.toBeChecked();
  await page.getByRole("list", { name: "Automatic services" }).getByRole("switch", { name: "Delay Epic Online Services" }).click();
  await expect(page.getByText("Epic Online Services starts a little after sign-in")).toBeVisible();
  await page.getByRole("button", { name: "What is this? (Steam)" }).click();
  await expect(page.getByRole("dialog", { name: "Steam" })).toBeVisible();
});

test("pc boost: background tab — close, keep untouched, pause a service", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "PC Boost");
  await page.getByRole("tab", { name: /Background/ }).click();
  const apps = page.getByRole("list", { name: "Apps during play" });
  await expect(apps.getByRole("listitem", { name: "OneDrive.exe" })).toBeVisible();
  await expectAccessible(page, "background tab");
  await apps.getByRole("combobox", { name: "During play: OneDrive.exe" }).selectOption("close");
  await expect(apps.getByRole("listitem", { name: "OneDrive.exe" }).getByRole("checkbox", { name: "Force" })).toBeVisible();
  await apps.getByRole("combobox", { name: "During play: Spotify.exe" }).selectOption("keep");
  await page.getByRole("textbox", { name: "Program name to add" }).fill("Notion.exe");
  await page.getByRole("button", { name: "Add" }).click();
  await expect(apps.getByRole("combobox", { name: "During play: Notion.exe" })).toHaveValue("calm");
  const svc = page.getByRole("switch", { name: "Pause Windows Search indexer during play" });
  await expect(svc).not.toBeChecked();
  await svc.click();
  await expect(svc).toBeChecked();
  await page.screenshot({ path: "test-results/shots/boost-background.png" });
});

test("usage monitor: sensors panel shows GPU and CPU values (Step 9)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "General Settings");
  await page.getByRole("switch", { name: "Hardware data monitoring" }).click();
  await open(page, "Usage Monitor");
  const panel = page.getByLabel("Sensors");
  await expect(panel.getByText("NVIDIA GeForce RTX 4070")).toBeVisible();
  await expect(panel.getByText(/MHz \(base 3,200\)/)).toBeVisible();
  await expect(panel.getByText("None right now")).toBeVisible();
  await expect(panel.getByText("Needs a sensor tool")).toBeVisible();
  await page.getByRole("switch", { name: "Sensor bridge" }).click();
  await expect(panel.getByText(/°C \(from LibreHardwareMonitor\)/)).toBeVisible();
  await expect(page.getByText(/FACEIT blocks PawnIO/)).toBeVisible();
  await expectAccessible(page, "sensors panel");
  await page.screenshot({ path: "test-results/shots/usage-sensors.png" });
});

test("library 2.0: launchers, add a game, profile template applies and reverts (Step 10)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "Library");

  // A launcher without a documented launch command: Play is off and says why.
  await expect(page.getByTitle("Start it from the EA app: it has no documented launch command.")).toBeDisabled();
  await expect(page.getByTestId("art-placeholder").first()).toBeVisible();

  // Add a game by hand; Windows programs are refused.
  await page.getByRole("button", { name: "Add game" }).click();
  const add = page.getByRole("dialog", { name: "Add a game" });
  await add.getByLabel("Program file").fill(String.raw`C:\Windows\notepad.exe`);
  await add.getByRole("button", { name: "Add to Library" }).click();
  await expect(add.getByRole("alert")).toContainText("can't be added");
  await add.getByLabel("Program file").fill(String.raw`D:\Games\Indie\Indie.exe`);
  await add.getByLabel("Name (optional)").fill("Indie Test");
  await add.getByRole("button", { name: "Add to Library" }).click();
  await expect(page.getByRole("button", { name: "Indie Test" })).toBeVisible();

  // Profiles 2.0: a template, an app to close, then an import checked against Part 3.
  await page.getByRole("button", { name: "Counter-Strike 2", exact: true }).click();
  const dlg = page.getByRole("dialog", { name: "Counter-Strike 2 profile" });
  await dlg.getByLabel("Apply a template").selectOption("battery");
  await expect(dlg.getByLabel("Power mode")).toHaveValue("leave");
  await expect(dlg.getByLabel("CPU priority")).toHaveValue("normal");
  await dlg.getByLabel("App to close (program name)").fill("Spotify.exe");
  await dlg.getByRole("button", { name: "Add", exact: true }).click();
  await expect(dlg.getByRole("list", { name: "Apps to close" })).toContainText("Spotify.exe");
  await expectAccessible(page, "profile editor");
  const bad = { format: "otx-gng.profile", version: 1, profile: { cpuPriority: "realtime", backgroundApps: ["vgc.exe", "OneDrive.exe"], powerMode: "leave", closeApps: [{ exe: "Spotify.exe", force: false, relaunch: false }] } };
  await dlg.getByLabel("Profile file to import").setInputFiles({ name: "p.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(bad)) });
  await expect(page.getByText(/Removed vgc\.exe/)).toBeVisible();
  await expect(dlg.getByLabel("CPU priority")).toHaveValue(/high|above|normal/);
  await page.screenshot({ path: "test-results/shots/library-profile.png" });
  await page.keyboard.press("Escape");

  // Play → Game Mode with this profile → End reverts it.
  await page.getByTitle("Start Counter-Strike 2 through Steam").click();
  const orb = page.getByRole("button", { name: /^(BOOST|BOOSTING|ACTIVE|REVERTING|DRY RUN)/ });
  await expect(page.locator("main select").first()).toHaveValue("cs2");
  await expect(orb).toHaveAccessibleName(/^BOOST/);
  await orb.click();
  await expect(orb).toHaveAccessibleName(/^ACTIVE/, { timeout: 10_000 });
  const steps = page.getByRole("list", { name: /steps/i }).first();
  // The import replaced the template: its invalid "realtime" became the default, High.
  await expect(steps).toContainText("priority High");
  await expect(steps).toContainText("Closed Spotify.exe");
  await expect(steps).toContainText("leaves the power mode as it is");
  await page.getByRole("button", { name: "End boost and revert" }).click();
  await expect(orb).toHaveAccessibleName(/^BOOST/, { timeout: 10_000 });
  await expect(page.getByRole("button", { name: "End boost and revert" })).toHaveCount(0);
});

test("network 2.0: bufferbloat wizard, Wi-Fi Doctor, pause during play, shaper safeguards (Step 11)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "Network Analyzer");
  await page.getByRole("tab", { name: "Bufferbloat" }).click();
  await expect(page.getByRole("list", { name: "Bufferbloat grade scale" })).toContainText("400 ms or more");
  await page.getByRole("button", { name: "Start test" }).click();
  await expect(page.getByText("Grade D", { exact: true })).toBeVisible({ timeout: 10_000 });
  await expect(page.getByText("Fix it on your router")).toBeVisible();
  await expect(page.getByText("OTX.GNG can't change that queue from this PC.", { exact: false })).toBeVisible();
  await expect(page.getByText("OneDrive")).toBeVisible();
  await page.getByRole("button", { name: "Re-test and compare" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Better: grade D → B" })).toBeVisible({ timeout: 10_000 });

  await page.getByRole("tab", { name: "Wi-Fi Doctor" }).click();
  await expect(page.getByText("-67 dBm", { exact: true })).toBeVisible();
  await expect(page.getByText("Neighbour-5G-ext")).toBeVisible();

  await page.getByRole("tab", { name: "Background" }).click();
  const field = page.getByLabel("App to pause during play");
  await field.fill("Discord.exe");
  await expect(page.getByText("Never paused: voice chat is kept working during play.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Add", exact: true })).toBeDisabled();
  await field.fill("OneDrive.exe");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("button", { name: "Remove OneDrive.exe" })).toBeVisible();
  await expect(page.getByText('Settings shows "Some settings are managed by your organization"', { exact: false })).toBeVisible();

  // Traffic Shaper: a rule for voice chat can't be saved; download limits and DSCP are honest.
  await open(page, "Traffic Shaper");
  await page.getByRole("button", { name: "Add rule" }).click();
  const dlg = page.getByRole("dialog");
  await dlg.getByLabel("App exe name").fill("Discord.exe");
  await expect(dlg.getByText("Discord.exe is never blocked or limited: voice chat is kept working during play.")).toBeVisible();
  await expect(dlg.getByRole("button", { name: "Save" })).toBeDisabled();
  await expect(dlg.getByText("Download limits and DSCP priority are Not available", { exact: false })).toBeVisible();
  await dlg.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByText("Download limits are Not available", { exact: false })).toBeVisible();
});

test("benchmark lab 2.0: checklist, warm-up and interleaved runs, verdict on the Tweak Card (Step 12)", async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "Benchmark Lab");
  await page.getByRole("tab", { name: "One tweak" }).click();
  await expect(page.getByText("At least 4: with 3 runs per side the smallest possible p-value is 0.100", { exact: false })).toBeVisible();
  const startTest = page.getByRole("button", { name: "Start test" });
  await expect(startTest).toBeDisabled();
  const boxes = page.getByRole("list", { name: "Checklist" }).getByRole("checkbox");
  for (let i = 0; i < (await boxes.count()); i++) await boxes.nth(i).check();
  await expect(startTest).toBeEnabled();

  // A short test (1 s runs) on the Windows Game Mode card, so the whole protocol runs here.
  await page.evaluate(() =>
    localStorage.setItem(
      "otx-bench",
      JSON.stringify({
        state: {
          progress: { mode: "tweak", cardId: "game-mode", game: "Counter-Strike 2", kind: "fps", primary: "low1Fps", runsPerSide: 4, seconds: 1, scene: "Practice range", interleaved: true, plan: ["W", "A", "B", "B", "A", "A", "B", "B", "A"], done: [], tweakWasOn: false, startedAt: Date.now() },
          last: null,
          results: {},
        },
        version: 1,
      }),
    ),
  );
  await page.reload();
  await open(page, "Benchmark Lab");
  await expect(page.getByText("Warm-up (doesn't count)").first()).toBeVisible();
  const results = page.getByRole("table", { name: "Benchmark results" });
  for (let i = 0; i < 90 && !(await results.isVisible()); i++) {
    const keep = page.getByRole("button", { name: "Keep it" });
    const start = page.getByRole("button", { name: "Start run" });
    if (await keep.isVisible()) await keep.click();
    else if (await start.isVisible()) await start.click();
    await page.waitForTimeout(1000);
  }
  await expect(results).toBeVisible();
  await expect(page.getByText(/1% low FPS [+-]\d+\.\d% \(4 vs 4 runs, p = /)).toBeVisible();
  await expect(page.getByRole("button", { name: "CSV" })).toBeVisible();

  await open(page, "PC Boost");
  await expect(page.getByText(/(Helped on this PC|No measurable difference|Worse on this PC)/).first()).toBeVisible();
  await expect(page.getByText(/4 vs 4 runs, p = /).first()).toBeVisible();
});

test("mini hud: settings show the chosen style and corner; allowed per game (Step 13)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "General Settings");
  await page.getByText("Show/hide shortcut").scrollIntoViewIfNeeded();
  await expect(page.getByText("144 FPS").first()).toBeVisible();
  await expect(page.getByText("Exclusive fullscreen hides it", { exact: false })).toBeVisible();
  await page.getByRole("radio", { name: "Neon" }).click();
  await expect(page.getByText("1% low").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Shift+Ctrl+Alt+H" })).toBeVisible();
  await expectAccessible(page, "mini hud settings");
  await page.screenshot({ path: "test-results/shots/settings-hud.png" });
  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("otx-gng.settings") ?? "{}").state?.hudStyle);
  expect(saved).toBe("neon");
});

test("game-time etiquette: hotkeys are off until turned on (Step 14)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "General Settings");
  const hud = page.getByRole("button", { name: "Shift+Ctrl+Alt+H" });
  await hud.scrollIntoViewIfNeeded();
  await expect(hud).toBeDisabled();
  await expect(page.getByText("Turn it on to register it with Windows", { exact: false }).first()).toBeVisible();
  await page.getByRole("switch", { name: "Show/hide shortcut: register this hotkey" }).click();
  await expect(hud).toBeEnabled();
  await expect(page.getByRole("button", { name: "Shift+Ctrl+Alt+Q" })).toBeVisible();
  await expectAccessible(page, "hotkey switches");
  const on = await page.evaluate(() => JSON.parse(localStorage.getItem("otx-gng.settings") ?? "{}").state?.hudShortcutOn);
  expect(on).toBe(true);
});

test("community servers: bundled list, client ID and token needed to add a relay (Step 15)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "Community Servers");
  await expect(page.getByText("Quad9").first()).toBeVisible();
  await expect(page.getByText(/List bundled with this version \(v1\)/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Check for a newer list" })).toBeDisabled();
  await page.getByLabel("Relay address").fill("relay.example.org:51888");
  await page.getByLabel("Relay access token").fill("0123456789abcdef0123");
  const add = page.getByRole("button", { name: "Add relay" });
  await expect(add).toBeDisabled();
  await page.getByLabel("Relay client ID").fill("nothex");
  await expect(add).toBeDisabled();
  await page.getByLabel("Relay client ID").fill("1a2b3c");
  await expect(add).toBeEnabled();
  await expectAccessible(page, "community servers");
});

test("settings: privacy list, diagnostics preview with redaction, backups (Step 16)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  await open(page, "General Settings");
  const privacy = page.getByRole("list", { name: "Privacy" });
  await expect(privacy.getByText("Live ping when no game runs")).toBeVisible();
  await expect(privacy.getByRole("switch", { name: "Allow: Live ping when no game runs" })).not.toBeChecked();
  await expect(privacy.getByRole("switch", { name: "Allow: Community server list" })).not.toBeChecked();
  await expect(page.getByText(/No telemetry, no account, no ads/)).toBeVisible();
  await page.getByRole("button", { name: "Create diagnostics…" }).click();
  const dlg = page.getByRole("dialog", { name: "Diagnostics: check before saving" });
  await expect(dlg).toBeVisible();
  await expect(dlg.getByRole("list", { name: "Files in the export" }).getByRole("button")).toHaveCount(8);
  await dlg.getByRole("button", { name: /^settings\.json/ }).click();
  const shown = await dlg.getByRole("region").or(dlg.locator("pre")).first().innerText();
  expect(shown).not.toContain("GAMING-PC");
  await dlg.getByRole("button", { name: /^README\.txt/ }).click();
  await expect(dlg.locator("pre")).toContainText("Public IP addresses are replaced");
  await expectAccessible(page, "diagnostics preview");
  await dlg.getByRole("button", { name: "Cancel" }).click();
  await expect(dlg).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Back up everything" })).toBeVisible();
  await expect(page.getByText(/Relay tokens are left out/)).toBeVisible();
});

test("accessibility: every page passes axe (Step 16)", async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await boot(page, "full");
  const nav = page.locator("nav [role=group] li button");
  const n = await nav.count();
  for (let i = 0; i < n; i++) {
    const b = nav.nth(i);
    if (!(await b.isVisible())) continue;
    const name = (await b.innerText()).replace(/\s*New$/, "");
    await b.click();
    await page.waitForTimeout(500);
    await expectAccessible(page, `page ${name}`);
  }
});
