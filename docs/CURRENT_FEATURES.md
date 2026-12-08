# OTX.GNG v0.3.0: what the app does

**OTX.GNG — Built and performed by Thinuda.** A free Windows 10/11 game booster. This describes
v0.3.0; the v0.2.0 baseline it builds on is in this file's git history (commit `459e7f0`).

Status labels: **Works** = built and tested · **Experimental** = built, but the effect is not
guaranteed on every PC · **Not available** = shown in the app with its reason; needs something not built.

**Product principle: only what works, proven on your PC, never touching the game.**

---

## 1. How the app is put together

| Part | What it is |
|---|---|
| **Desktop app** | Tauri 2 window (React + TypeScript), runs as you. Strings in translation files (English ships; pseudo-locale for layout tests) |
| **OTX.GNG Core** | A Windows service (SYSTEM) that makes every system change, reached over a private pipe that accepts only the installed app (checked by Windows). Drops privileges it doesn't need; restarts after a crash |
| **Change journal v2** | Every change is written down *before* it is made with its exact undo. Change classes: session, persistent, repair, user choice. Temporary changes revert after a game, a crash, sign-out, shutdown and at the next start |
| **Tweak Cards** | Every tweak is data with what it changes, risk, evidence, side effects, "not recommended if" and how to test it |
| **Installer** | NSIS, per machine. Upgrade keeps everything; uninstall undoes every tweak, removes every OTX.GNG firewall rule and QoS policy and the service, asks about repairs and choices, and deletes your data only if you tick "Delete the application data" |
| **OTX Relay** | A separate small server (Linux/Windows, Docker image) with authenticated control frames |
| **Tray mode** | Boost, End boost, Mini HUD, Revert everything and Quit from the tray; automation keeps working with the window closed |

**Safety rules built in:** never touches game files or game memory, never opens processes with
memory or thread rights, no kernel drivers, never Realtime priority, never turns off Defender,
firewall, UAC, Memory Integrity, Secure Boot, TPM or Windows Update. A restore point before the
first change of the day. **Dry run** everywhere.

---

## 2. Look and feel — Neon Glass 2.0 — **Works**

- Glass only where it helps: the sidebar, top bar and dialogs blur; panels don't. Tokens checked
  for WCAG contrast; Inter for text, Orbitron for headings and HUD numbers.
- Grouped sidebar (Play, Optimize, Monitor, Network tools, System), status chips, Revert
  everything always in the top bar, command palette (Ctrl+K).
- Lighter: idle window CPU from 169 % to about 3 % of one core; memory 384–425 MB while open
  (the 150 MB target is not met; see §4, item 7).
- Every page passes axe accessibility checks; Reduce motion, Reduce transparency, UI scale, accents.

---

## 3. Pages

### Home — **Works**
- **Boost 2.0** pipeline, step by step: priority for the game (High at most), calm the
  background apps you chose, Windows 11 power mode (or plan), power-throttling opt-out for the
  game, memory cleaning only under real pressure, close-on-boost apps, paused services, Wi-Fi
  game mode. Each step says what it did; everything reverts when the session ends.
- PC Health Score, active game card with the live bottleneck, last session, PC Checkup card,
  **What OTX.GNG changed** with Revert and Revert everything.

### Library 2.0 — **Works**
- Finding games: Steam, Epic Games, Riot, GOG Galaxy, EA app, Ubisoft Connect, Xbox / Microsoft
  Store, Rockstar, Amazon Games — **Works**; Battle.net and itch.io — **Experimental**; games added by hand.
- **Play**: Steam and Xbox — **Works** (documented commands); Epic, Riot, GOG, Ubisoft, Battle.net,
  Rockstar, Amazon — **Experimental** (community-sourced commands, see [LAUNCHERS.md](LAUNCHERS.md));
  EA app and itch.io — **Not available** (start them from their launcher).
- Art from the launchers' own files, or a placeholder (nothing downloaded).
- **Profiles 2.0** with templates, checked import/export; **Play** through the launcher's own command.
- Anti-cheat detection by folder and service; automatic Game Mode closes the profile's apps.

### Sessions — **Works** (new)
- A match report after every game: FPS, 1 % and 0.1 % lows, frame-time chart, stutter forensics
  (disk, memory, CPU, network around each stutter), bottleneck, export (HTML, JSON, CSV).

### PC Checkup — **Works** (new)
- Nine categories: power, display (refresh rate, cable on the motherboard), memory (below rated
  speed), storage (games on a hard drive), drivers (game on the integrated GPU), "FPS pack"
  leftovers, security and anti-cheat readiness, network (DNS), latency (DPC/ISR). Confidence on
  every finding.
- Ten undoable repairs (nine Safe, one Moderate), journaled as **repairs**; a refresh-rate change asks you to keep it within 15 s.

### PC Boost — **Works**
- **System tweaks:** 31 Tweak Cards (19 switchable; the rest explain held-back or per-game items), presets including **Only what works**.
  Some mechanisms are **Experimental** (see [TWEAKS.md](TWEAKS.md)).
- **RAM:** pressure levels and Smart mode; never trims the running game.
- **DNS:** benchmark from your PC, switch on request.
- **Startup** (new): turn apps off like Task Manager; anti-cheat and security items view-only.
- **Background** (new): close during play, keep untouched, pause curated services during play.

### Benchmark Lab 2.0 — **Works**
- Three modes, guided protocol with warm-up, interleaved order (ABBA), countdown and hotkey.
- FPS, 1 % and 0.1 % lows, stutters; exact Mann–Whitney test, noise band and guards.
- Verdicts **Helped / No measurable difference / Worse on this PC** on the Tweak Cards, with
  re-tests after a GPU driver or Windows update. Export to HTML, JSON and CSV.

### Usage Monitor — **Works**
- Per-app CPU, GPU, memory, I/O; per-core load; live bottleneck analyzer.
- **Sensors without drivers:** GPU temperature, fan, power and clocks where the driver reports
  them; CPU clocks and throttling. CPU temperature only through an optional local bridge
  (LibreHardwareMonitor) — **Experimental**.

### Mini HUD — **Works** (new)
- An external, click-through window (never injected), per game; FPS, 1 % low, frame time, CPU,
  GPU and temperature, ping (or "ISP ping"). Hidden in exclusive fullscreen.

### Network Analyzer — **Works**
- Per-app traffic, connections, Quality Test; **network names** from DB-IP Lite, downloaded on
  request and looked up on your PC.
- **Bufferbloat Wizard** (SQM guidance), **Wi-Fi Doctor** (from Windows' own list; no scan),
  background downloads you can pause during play.

### Traffic Shaper — **Works / Experimental**
- Block (Windows Firewall) — **Works**; upload limit (Policy-based QoS) — **Experimental**;
  download limit — **Not available** (needs a driver).
- Safeguards shared by the Core and the UI: games, launchers, voice chat and system apps are refused.

### Connections (Route Lab) — **Works**
- Route analysis with network names, live ping, **"Would a relay help?"** using your relay.
- Routing a game through a relay — **Not available** (needs a signed driver).

### Multi Internet — **Works**
- Health of each connection, prefer an adapter, automatic failover. Dual-path — **Not available**.

### Community Servers — **Works**
- Signed community server list (Ed25519, expiry and rollback protection), bundled with the app;
  newer signed versions only if you allow it. Your own relays with a client ID and token.

### General Settings — **Works**
- **Privacy:** every network request with who receives it; optional ones off by default.
  No telemetry (the v0.2 switch that did nothing is gone).
- **Diagnostics:** a ZIP with every file previewed and redacted; local-only crash reports (off by default).
- **Backups:** settings, profiles and Benchmark Lab results; relay tokens never included.
- Hold messages while I play; hotkeys off until turned on; Mini HUD look; sensor bridge; Core status.
- **Updates** (Settings → Updates): check on request or at most once a day (off by default), stable or beta
  channel, signed installers only, never while a game runs. **Not available** until the update key's
  public half is built in (NEEDS_YOU #3); until then updates are manual.

---

## 4. Not built yet (known gaps)

1. Routing game traffic through a relay and dual-path — need a signed network driver (out of scope).
2. Download speed limits — need a driver (out of scope).
3. CPU temperature without the optional bridge — needs a driver (out of scope).
4. In-app updates — built; switched on once the update key exists (NEEDS_YOU #3).
5. Code signing — pipeline ready; waits for SignPath Foundation's approval.
6. Translations beyond English — everything is extracted; Tweak Card catalog text and Core messages are still English.
7. Window memory while open is about 400 MB (target 150 MB).
8. Windows 10 — CI runs on `windows-2022`; a manual VM test is in MANUAL_TEST.md.

## 5. Tests and quality

- Rust unit, integration and fuzz-smoke tests; 176 UI unit tests; 28 Playwright tests with axe.
- CI on `windows-2025` and `windows-2022`: fmt, clippy (no warnings), tests, cargo-deny,
  cargo-audit, npm audit, licence reports, an installer round trip (install, upgrade, uninstall,
  nothing left behind) with the Core idle-CPU budget, and the test game for frame capture.

Docs: [README](../README.md) · [User guide](USER_GUIDE.md) · [Tweaks](TWEAKS.md) ·
[Security](SECURITY.md) · [Anti-cheat notes](ANTICHEAT_NOTES.md) · [Privacy](PRIVACY.md) ·
[Relay hosting](RELAY_HOSTING.md) · [Changelog](../CHANGELOG.md)
