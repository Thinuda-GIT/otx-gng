# OTX.GNG performance budgets (Part 8)

Method rules: measure on the same PC with the same method each time; release builds only; read-only on the
development PC. "Private" = private bytes summed over `otx-gng.exe` and all of its WebView2 child processes.

| Metric | Target | Before (v0.2.0) | After Step 2 | After Step 19 |
|---|---|---|---|---|
| Window open on Home, idle — private memory (app + WebView2) | ≤ 150 MB | 164 MB (369 MB working set) ¹ | **518 MB** (712 MB working set; GPU process 385 MB) ³ — missed; 397 MB with glass Off | |
| Tray mode | ≤ 6 MB | 5 MB private, 26 MB working set, 1 process ¹ | 5.7 MB private, 28.7 MB working set, 1 process ³ (12.8 MB after the window had been open) | |
| Core CPU idle (no window, no game) | ≤ 0.5% of one core (5-min avg) | 0.000% of one core over 60 s ² | | |
| Core memory idle | (report) | 6.1 MB private, 13.0 MB working set ² | | |
| Core CPU in a game session (recorder + frame capture) | ≤ 1.5% of one core | not measured (no recorder in v0.2.0) — CI test game in Step 5 | | |
| UI CPU visible and idle | ≤ 2% of one core | 0.05% of total CPU ≈ 0.6% of one core ¹ | **3.3%** of one core ³ (169% before the idle fixes) — missed; 2.15% with glass Off | |
| Cold start to interactive | ≤ 2 s | not measured — to be measured in CI (Playwright + timing) | not measured | |
| Page switch | ≤ 150 ms | not measured — Playwright in Step 3 | **30–33 ms** median of 20 (Playwright, Edge, dev build, Home ↔ Usage Monitor) ⁴ | |
| Mini HUD | ≤ 10 MB, ≤ 0.5% core | n/a (new) | Step 13: window 0.08–0.18% of one core at 2 updates/s, +0.4–0.7 MB private (`otx-hud` test, debug build); sampler (system counters every 2 s, sensors every 10 s) about 0.28% of one core (`hud_cost` example: `system()` ≈ 3.1 ms, `sensors()` ≈ 12.5 ms per call) | |
| Installer size | ≤ 10 MB without DB-IP | 2.50 MB (2,500,968 bytes) ² | | |

¹ Measured 2026-11-16 on this PC with the v0.2 release build (PROGRESS.md v0.2 "Measured on this PC"):
`Get-Process` private bytes / working set of `otx-gng` + `msedgewebview2` children, CPU from
`TotalProcessorTime` deltas over 60 s. Not re-measured in Step 0 because launching the installed app could start
automatic actions on the development PC (rule 2.6); Step 2 re-measures with the same method in dry-run.

² Measured 2026-12-06, installed service `OTXGNGCore` (build `459e7f0`), `TotalProcessorTime` delta over 60 s,
12 logical cores, no window, no game.

³ Measured 2026-12-06 on this PC (Thinuda's OK, NEEDS_YOU #9) with the v0.3 release build (`tauri build
--no-bundle`, working tree after `fb8808e` plus the idle-redraw fixes), 60 s windows after a 30–45 s settle,
same method as ¹. Autostart keys were exported before and compared after: unchanged. Core rows were not re-measured
(the installed v0.2 Core was left alone).

**Why the window misses its budgets.** The gaming restyle (v0.2) draws ~17 `backdrop-filter` glass layers (28 px
blur plus an SVG lens filter) over an animated floor. WebView2 re-filters every glass layer whenever anything inside
or behind it changes, so the animated floor, per-second springs on gauges and CSS transitions on 1 Hz data kept the
GPU process redrawing at full frame rate (169% of one core). Fixes in this step: static floor, all animations and
transitions paused after 15 s without input (`data-idle`), gauges jump instead of spring while idle, `--load`
quantised to 10% steps, no blend mode on the scanlines. Memory is dominated by the GPU process's glass surfaces;
Step 3 (Neon Glass 2.0) must cut the number and size of blurred layers to reach ≤ 150 MB and ≤ 2% (see
DECISIONS D-v3-07).

⁴ Measured inside the page: click on the sidebar item → the new page's `h1` is in the DOM → next painted frame.
Dev build (unminified React, StrictMode), so the release build is no slower. Runs in CI (`npm run test:e2e`).

### Re-measured after Step 3 (Neon Glass 2.0), 2026-12-06

Same PC and method as ³ (Thinuda's OK, NEEDS_YOU #10), release build of `705e875`, glass Auto (= Full on this PC),
window on Home, idle. Autostart keys compared before and after: unchanged.

| Metric | After Step 2 | After Step 3 | Target |
|---|---|---|---|
| Window idle, private memory (7 processes) | 518 MB | **384–425 MB** (two runs; GPU process 294 MB) | ≤ 150 MB — still missed |
| Window idle, CPU (all 7 processes) | 3.3% of one core | **2.7–3.4%** of one core | ≤ 2% — still missed |
| GPU process CPU | 1.0% | 0.36% | — |
| Tray mode | 12.8 MB, 0.10% | 11.9 MB private, 38 MB working set, 0.13% | ≤ 6 MB after the window was open — missed |

Breakdown of the second run: app process 0.91% / 18.6 MB (Rust sampling at 1 Hz while visible), WebView2 browser
0.57% / 34.5 MB, renderer 0.70% / 55.9 MB, GPU process 0.36% / 294 MB, utilities 0.13% / 22 MB.

**Reading:** removing backdrop blur from panels cut ~100–130 MB and two thirds of the GPU process's CPU. What is
left is mostly WebView2's own GPU-process memory (tiles, shared images) and per-second work in three processes.
Next levers, to try in a later step with another measurement OK: WebView2 browser arguments that cap GPU memory and
raster threads, fewer composited layers (the orbs use `will-change`), dropping the blur on the two shell bars (glass
Lite/Off already do this), and moving the visible-window sampling of the app process to every 2 s. The tray figure
is higher after the window has been open because WebView2 is destroyed but the app's heap keeps its peak; a fresh
minimized start measured 5.7 MB.

## Method details

- **Memory:** `Get-CimInstance Win32_Process` to find children of `otx-gng.exe`; sum `PrivatePageCount`.
- **CPU:** `(Δ TotalProcessorTime ms) / (duration ms) × 100` = % of one logical core.
- **Cold start:** time from process start to the Home page's `data-ready` marker (Step 3 adds it).
- **Page switch:** Playwright, click sidebar item → next page's ready marker, median of 20.
