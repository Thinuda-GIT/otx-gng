import { defineConfig } from "@playwright/test";

/** UI snapshots and accessibility checks (MASTER_PROMPT Step 3). The app runs in the browser with the
 *  built-in mock backend (src/backend/mock.ts), so no Tauri IPC and nothing on the PC is touched.
 *  Uses the installed Microsoft Edge (WebView2's engine) so no browser download is needed. */
export default defineConfig({
  testDir: "e2e",
  outputDir: "test-results",
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: [["list"]],
  use: {
    baseURL: "http://localhost:1420",
    channel: process.env.PW_CHANNEL ?? "msedge",
    colorScheme: "dark",
  },
  webServer: {
    command: "npm run dev",
    url: "http://localhost:1420",
    reuseExistingServer: true,
    timeout: 60_000,
  },
});
