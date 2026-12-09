import { expect, test } from "@playwright/test";

/** The README hero image (Step 18): Home in dry run with the mock backend's demo data, so it holds
 *  no personal data. Only runs when asked: `$env:OTX_README_SHOT="1"; npx playwright test readme-shot`. */
test.skip(!process.env.OTX_README_SHOT, "set OTX_README_SHOT=1 to refresh docs/images/home.png");

test("README hero screenshot", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 810 });
  await page.addInitScript(() => {
    localStorage.setItem("otx-gng.settings", JSON.stringify({ state: { glassQuality: "full", firstRunDone: true, reduceMotion: "on", dryRun: true }, version: 3 }));
  });
  await page.goto("/");
  await expect(page.locator("#boot-splash")).toHaveCount(0, { timeout: 20_000 }); // the first page load on a cold CI runner can take >5 s
  await page.waitForTimeout(2_500); // charts fill with a few samples
  await page.screenshot({ path: "../../docs/images/home.png" });
});
