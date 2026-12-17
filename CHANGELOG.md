# Changelog

OTX.GNG — Built and performed by Thinuda. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.2] - 2026-12-17

### Fixed
- **Windows 10: ending a boost left the PC on the High performance power plan.** Without Windows 11
  power modes the boost switches the power plan instead, and the revert's safety check refused that
  entry. It is now accepted (only as one valid power-plan GUID). A plan left over from an earlier
  boost is restored the next time the Core starts, for example after updating.

## [0.3.1] - 2026-12-09

### Fixed
- **Boost showed "Core: Error" on slower PCs** and stayed on "Applying Game Mode…": the app waited
  only 5 seconds for the Core, but pausing Windows services can take longer. Starting and ending a
  boost and reverting now wait up to 3 minutes on their own connection, so the status stays live.
- A request that timed out was sent to the Core a second time. Requests are no longer resent after
  a timeout (only after a broken connection).

## [0.3.0] - 2026-12-08

Only what works, proven on your PC, never touching the game.

### Added
- **Tweak Cards** for every tweak (what it changes, risk, evidence, when not to use it, how to
  test it) and the **Only what works** preset built from your own results.
- **PC Checkup**: wrong refresh rate, monitor on the motherboard, RAM below rated speed, game on
  the integrated GPU, "FPS pack" leftovers, DNS, interrupt latency, anti-cheat readiness, with
  ten undoable repairs (nine Safe, one Moderate).
- **Sessions**: a match report after every game with stutter forensics and export.
- **Bottleneck Analyzer** in the Usage Monitor, the active game card and match reports.
- **Boost 2.0**: Windows 11 power mode, power-throttling opt-out for the game, memory cleaning only
  under pressure, close apps during play, pause curated services, Wi-Fi game mode.
- **Sensors without drivers**: GPU temperature, fan, power and clocks; CPU clocks and throttling;
  CPU temperature through an optional local bridge.
- **Library 2.0**: GOG Galaxy, EA app, Ubisoft Connect, Battle.net (Experimental), itch.io
  (Experimental), Xbox / Microsoft Store, Rockstar and Amazon Games, games added by hand, launcher
  art, Profiles 2.0 with templates. Play through the launcher: Steam and Xbox; Experimental for the
  community-sourced commands; not for EA app and itch.io.
- **Network 2.0**: Bufferbloat Wizard, Wi-Fi Doctor, background downloads paused during play,
  network names from DB-IP (downloaded on request), "Would a relay help?", Traffic Shaper safeguards.
- **Benchmark Lab 2.0**: warm-up, interleaved runs, 0.1 % lows, stutter counts, Mann–Whitney
  statistics, verdicts on the Tweak Cards, re-tests after driver or Windows updates.
- **Mini HUD**: an optional external, click-through overlay per game (never injected).
- **Startup** and **Background** tabs in PC Boost.
- **Game-time etiquette**: messages wait while you play; tray Boost, End boost and Revert everything.
- **Signed community server lists** and a hardened OTX Relay (authenticated control frames, ICMP probe).
- **Settings → Privacy** listing every network request; **Diagnostics** export with preview and
  redaction; local-only crash reports; backups of settings, profiles and results.
- Every UI string in translation files; pseudo-locale for layout tests; accessibility checks on every page.
- Release pipeline: CI on windows-2025 and windows-2022, supply-chain checks, SBOMs, checksums,
  provenance, SignPath-ready signing.

- **In-app updates** (Settings → Updates): stable or beta channel, check on request or at most once
  a day (off by default), signed installers only, never during a game; changes and data are kept.

### Changed
- **Neon Glass 2.0** interface: glass only on the shell and dialogs, grouped sidebar, Inter for
  text (Rajdhani removed), status chips; the idle window uses far less CPU.
- **Uninstall policy:** every tweak and temporary change is still undone. PC Checkup **repairs**
  (Windows defaults) and **your choices** (startup apps you turned off) are new in 0.3 and are kept
  unless you say otherwise; a silent uninstall keeps them. Every OTX.GNG firewall rule and QoS
  policy is removed even if the journal was lost. Your data is deleted only if you tick "Delete the
  application data"; cancelling the uninstall undoes nothing; upgrading keeps every change.
- **Hotkeys** are off until you turn each on; the restart default moved from Shift+Ctrl+Q to
  Shift+Ctrl+Alt+Q (settings migrate automatically).
- **Home's ping without a game** (1.1.1.1) is off by default; turn it on in Settings → Privacy.
- The RAM Cleaner no longer cleans a healthy PC (the old 25 % / 85 % rule is replaced by pressure levels).
- Change journal v2 with change classes; v0.2 journals migrate automatically.
- Core protocol 2 (strict fields, rate limits); the Core drops privileges it doesn't need.

### Removed
- The "share anonymous usage statistics" switch: it never sent anything, and there is no server.

### Security
- The Core never opens processes with memory or thread rights (tested), refuses anti-cheat and
  security software everywhere, and its data folder is writable only by SYSTEM and Administrators.
- Relay replies and requests are authenticated and replay-protected.

## [0.2.0] - not tagged

First complete build of all ten phases: glass UI, Core service with a secured named pipe and
hardware detection, Usage Monitor, PC Boost (20 tweaks, RAM Cleaner, DNS Optimizer), Library and
Game Mode with an automatic revert watchdog, per-app network traffic, Traffic Shaper, Quality Test,
Multi Internet failover, Benchmark Lab with frame-time capture, the OTX Relay server, performance
budgets, documentation and a release workflow.

[Unreleased]: https://github.com/Thinuda-GIT/otx-gng/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/Thinuda-GIT/otx-gng/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/Thinuda-GIT/otx-gng/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Thinuda-GIT/otx-gng/compare/v0.2.0...v0.3.0
