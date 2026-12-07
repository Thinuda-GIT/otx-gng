# OTX.GNG v0.3.0 — progress

Spec: [MASTER_PROMPT.md](MASTER_PROMPT.md). Branch: `release/v0.3`. Baseline: `459e7f0`.
Legend: `[ ]` not started · `[~]` in progress · `[x]` done · `[-]` Not available (reason in app + docs).
Resume rule: re-read `CLAUDE.md`, the master prompt and this file, then continue at the first unchecked item.

## Step 0 — Read, audit and measure
- [x] Branch `release/v0.3`, master prompt committed (2500128)
- [x] Baseline quality gate run, counts recorded (AUDIT.md §1)
- [x] AUDIT.md: architecture map, feature map (100% of CURRENT_FEATURES.md), findings, dependency/licence inventory
- [x] PERF.md "Before" column
- [x] CLAUDE.md, PROGRESS.md, DECISIONS.md, NEEDS_YOU.md; .gitignore checked

## Step 1 — Foundations and hardening
- [x] Quality gate green: rustfmt + clippy -D warnings (e36e4cf), ESLint (0af35d5)
- [x] 1.1 System layer: `Platform` trait + `Windows` + `FakePlatform`, tweak `Sys` + `FakeSys`; flow tests run on fakes; `OTX_ALLOW_SYSTEM_CHANGES` gate — 73fe4f6 (WMI/PDH/ETW/display/BCD/WLAN/tasks traits are added with the feature that first needs them)
- [x] 1.2 Tweak registry v2 (Tweak Cards with detect/plan/apply/verify/revert) for all v0.2.0 tweaks — 4407a8d, 73fe4f6 (`crates/otx-tweaks/data/cards.json`, generated docs/TWEAKS.md)
- [x] 1.3 Journal v2 (schema version, checksums, scopes, migration from v0.2.0, fault-injection property tests) — 9600b2e
- [x] 1.4 Change classes (session/persistent/repair/user_choice); Revert everything + uninstall skip repair/user_choice unless asked (`--include-kept`) — 9600b2e (UI checkboxes land with repairs in Step 7)
- [x] 1.5 Session lifecycle (end, sign-out, PRESHUTDOWN, start/resume recovery) — 8ffeead
- [~] 1.6 Core security (3.5): data-dir owner + ACL + junction refusal, privilege drop (no SeDebugPrivilege), log rotation + redaction, rate-limit and pipe tests, per-machine installer test, manual checks in MANUAL_CHECKS.md — c257b97, b1c6d0b, review-fix commit. **Still open:** IPC fuzz + CI smoke (Step 17), update verification (Step 17), dev-vs-release signature check of the pipe client (Step 17), threat model in SECURITY.md (Step 18)
- [x] 1.7 IPC v2 (versioned handshake, deny_unknown_fields, rate limits, repair UI on mismatch) — 0c158e1
- [x] 1.8 ProcessAccess wrapper + forbidden-rights test + CI grep for direct OpenProcess — ab3e128 (name-based anti-cheat check until 1.9 adds path+signer)
- [x] 1.9 Data files with JSON Schemas: processes (≈200), protected, anticheat, games, services_pausable, updaters — 6d67130 (246 processes; ajv schema test; signer-based never-touch)
- [x] 1.10 Restore points: System Protection off / frequency limit handled honestly — 73fe4f6 (Turn-on button lands with the PC Boost 2.0 UI, Step 8)
- [x] Step 1 independent review (2.10) — 2 blockers + 10 should-fix + 6 nits; all fixed or decided (D-v3-05), see log

## Step 2 — Make OTX lighter
- [x] Core sampling states (idle 5 s / window 1 s / session 2 s), shared snapshot, ETW on demand (network trace stops after 60 s idle; frames only during capture), below-normal samplers — 385f144 + next. Idle detection is a 5 s NtQuerySystemInformation poll in the app, not ETW process events (kernel-process ETW needs elevation; the app is unprivileged) — D-v3-06
- [x] Core self-metrics on Settings → Core service (CPU avg, memory, last sample time, ETW sessions + lost events)
- [x] UI: code-split pages, bundle budget (scripts/check-bundle.mjs in `npm run build`), canvas charts, virtualized tables, one render per tick (v0.2 already had all but the budget)
- [x] Hidden window: stop subscriptions/timers/animations, WebView2 memory target low (guarded, runtime 114+) — 385f144
- [x] Game session UI limits (1 Hz, animations off, glass off); local subset fonts (latin subsets via @fontsource)
- [x] PERF.md "After" (Step 2) — measured 2026-12-06; window memory and UI CPU budgets not yet met → Step 3 (D-v3-07)

## Step 3 — Neon Glass 2.0
- [x] Tokens (CSS vars + TS export), Inter body / Orbitron display, tabular numbers, WCAG AA contrast — `tokens.test.ts` checks text and accents on every glass level
- [x] Components: GlassPanel, StatTile, Ring, Status/Risk/Evidence/PersonalEvidence badges, TweakCard, 3-state Toggle, Stepper, DataTable, Chart, Empty/Error/Skeleton, ConfirmDialog, Toast, Drawer, Tabs, Tooltip, CommandPalette — pages adopt TweakCard/StatTile/Stepper as they are rebuilt (Steps 4–12)
- [x] Shell: grouped sidebar (PLAY/OPTIMIZE/MONITOR/NETWORK TOOLS/SYSTEM), top-bar status chips + Revert everything, splash only while loading — Sessions (Step 5) and PC Checkup (Step 7) join the groups when built
- [x] Accessibility: keyboard, focus, ARIA, chart summaries, reduced motion, prefers-contrast, forced-colors; min window 1024×640
- [x] Component gallery (dev only); Playwright screenshots (mocked IPC) + axe — 8 tests pass locally; added to CI
- [x] Re-measure window memory and UI CPU with the cheaper glass — 384–425 MB (was 518), 2.7–3.4% CPU; budgets still missed, levers listed in PERF.md
- [ ] Close the remaining window memory/CPU gap (WebView2 arguments, fewer layers, 2 s visible sampling) — needs another measurement OK

## Step 4 — Home Command Center + Boost 2.0
- [x] Home layout (hero states Ready/Boosting/Active/Reverting/Dry, readiness + top findings, telemetry rail, changes grouped session vs kept). Deferred: last-session card → Step 5 (needs the recorder); Mini HUD toggle → Step 13; Wi-Fi game mode toggle → Step 11
- [x] Boost 2.0 pipeline steps 1–10 (pre-flight, power throttling opt-out, Windows 11 power mode API, pressure-aware memory, summary). Services and network steps report "skipped" with the reason until Steps 8 and 11 add them
- [x] First-run wizard: quick Checkup (read-only top findings), preset choice ("Only what works" recommended, applied in PC Boost by Step 8), privacy choices (all off; this version fetches nothing)
- [x] Tests: per-step unit tests on FakeEnv incl. access-denied and protected-app paths, dry-run path, owner app never calmed, Home + wizard Playwright tests with screenshots. Real-mode e2e on CI runners → Step 16 (CI work)

## Step 5 — Game detection 2.0 + Sessions
- [x] Detection signals (user marks, library, deny list, known games, fullscreen foreground + 3 s present-rate probe through the Core's DXGI capture; a detected game stays detected while it runs)
- [x] Session recorder (frames, CPU total/game/busiest core, GPU, RAM, commit, hard faults, disk read/write/latency, ICMP ping to the game server from the Core's per-app traffic or the first ISP hop, background timeline: CPU/disk/network/updates/Defender/starts/OTX actions). Deferred: VRAM against budget and GPU temperature/clocks, CPU limit → Step 9 (sensors); service starts are limited to watched updaters until Step 8's services list
- [x] SQLite storage (WAL, `%LOCALAPPDATA%\OTX.GNG\sessions.db`) + retention (100 sessions / 200 MB, configurable) + export JSON/CSV/HTML (self-contained, no scripts)
- [x] Sessions page (match report, frame-time chart with stutter markers, "What happened" with the Appendix B rule, compare with the required warning, delete, detection marks, recording settings) + Home last-session card. Bottleneck verdict → Step 6
- [x] Test game `tools/testgame` (D3D11 WARP, flip model, cap/hitch/duration flags) + CI test (elevated runner) for the cap ±3 % and hitches = stutters; synthetic disk-load correlation is a unit test. The full recorder end-to-end run joins the Step 16 harness

## Step 6 — Bottleneck Analyzer
- [x] Verdict rules (Capped, GPU, CPU, RAM, VRAM, Throttling, Storage, Network, No clear limit, Unknown) + confidence + "How we decided"
- [x] Replaces "Why is my game slow?"; synthetic-trace unit tests

## Step 7 — PC Checkup
- [x] Scanner framework (quick ~4 s / deep +60 s), statuses (OK/Info/Can improve/Problem/Unknown), Fix all safe items (Safe + Documented only, refresh rate excluded) — `otx-checkup` crate; Core gathers machine facts, app gathers user facts
- [x] A Power · B Display · C Memory · D Storage · E Drivers/software · F FPS-pack leftovers · G Security/anti-cheat readiness (read-only + Appendix D links) · H Network · I DPC/ISR latency (Experimental, kernel ETW). Deferred: games on the integrated GPU and throttling under load → Step 9 (sensors); bufferbloat uses the last Network Analyzer grade once it is stored (Step 11); temp cleanup is guided steps, not a preview list
- [x] Repairs round-trip (journaled `repair` scope, CI scan + VM manual checks); feeds Health Score as one factor without double counting power plan and startup apps

## Step 8 — PC Boost 2.0
- [x] 8.1 Tweak Cards UI (Part 5 fields, labels, "Test this on my PC" → Benchmark Lab with the card's test plan until Step 12's per-tweak A/B) + presets Default / Only what works / High performance / Custom (preview before apply; the wizard's choice is offered once) + new Appendix A tweaks: windowed-game optimizations (new `DxPref` op: one entry of the DirectX string, undone on its own), Delivery Optimization no peer upload and background limit, update active hours 8 AM–2 AM; Boost-session cards (power mode, services pause, close apps) and Wi-Fi game mode (Step 11) shown greyed with where they live. held-back cards for MSI mode, HPET/dynamic tick and MPO (Appendix A reasons)
- [x] 8.2 Pressure-aware RAM Cleaner — Healthy / Under pressure / Critical (Core `Memory::level` + `lib/ramPolicy.ts`, same thresholds), Smart mode never acts on healthy memory, standby purge only when Critical (low-priority list first, full list only if still Critical), manual Clean explains first on healthy memory, timed cleanups warn, hard faults shown, before → after in history; palette "Clean RAM" opens the cleaner
- [x] 8.3 DNS honest label
- [x] 8.4 Startup tab (StartupApproved, Task Scheduler): new crate `otx-startup` lists Run/RunOnce keys, Startup folders, third-party sign-in tasks, automatic third-party services and Store startup tasks. On/off writes the same `StartupApproved` flag Task Manager writes (per-user items through the app ledger, machine items through the Core journal, both `user_choice`); tasks are disabled through Task Scheduler; services can only be delayed. Round trip and refusals tested on the fake; real writes and the Task Manager match are VM checks S1–S3. Impact stays "unknown" until measured.
- [x] 8.5 Background apps & services tab: per-app Calm / Close during play (graceful WM_CLOSE from the app in the user session, Force only through the Core, optional reopen) / Keep untouched / Leave running; protected apps shown as such. Keep untouched is stored by the Core (`keep_untouched.json`) and refused in every process action, the calm step and the RAM cleaner. Pause during play: curated `services_pausable.json` (name + signer, versioned Google Updater names by prefix), stopped with a session journal entry and started again at session end; the journal can only start/stop listed services. Verified on this PC (read-only): WSearch, edgeupdate(m), AdobeARMservice, MozillaMaintenance. Real stop/start and window close are VM checks G1–G3.
- [x] Step 8 independent review (2.10) — 3 blockers + 6 should-fix + 5 nits; all fixed or decided, see log

## Step 9 — Sensors without drivers
- [x] GPU via D3DKMT perf data (temp, fan, power, clocks); "Not reported by your GPU driver" — `otx-monitor::sensors` (structures from the `windows` crate's d3dkmthk metadata, KMTQAITYPE 61/62/63), parser unit tests incl. zero-RPM fans and garbage values. Read on this PC: RTX 5050 Laptop 48.6 °C (max 89), memory 9001/12001 MHz; Radeon 740M 49 °C, 800/2799 MHz — plausible
- [x] CPU clocks + throttling via PDH Processor Information (`Processor Frequency`, `% Processor Performance`, per-core instances, `% Performance Limit`, `Performance Limit Flags`; checked with typeperf: base 3201 MHz, ~136 % → ~4.35 GHz)
- [x] Optional Sensor bridge, off by default: LibreHardwareMonitor's local web server (127.0.0.1 only, no credentials) with the PawnIO/FACEIT warning. HWiNFO held back (proprietary shared-memory headers, paid feature; D-v3-17). Usage Monitor shows the Sensors panel when Hardware data monitoring is on; manual check H1 compares with Task Manager

## Step 10 — Library 2.0
- [x] Launchers (read-only, each isolated: a failing reader returns nothing for its launcher only): GOG Galaxy, EA app, Ubisoft Connect, Battle.net, Xbox / Microsoft Store (`MicrosoftGame.config` + `PackageFamilyNameFromId`; Roblox on this PC matches `Get-AppxPackage`), Rockstar, Amazon Games (SQLite, read-only), itch.io (butler.db, Experimental), "Add a game" by program path. Every parser has synthetic fixtures in `crates/otx-games/tests/fixtures`; Steam/Epic/Riot tests moved to fixtures too
- [x] Game art: Steam's own cache (named files only) and the Xbox package logo, else a gradient + initials placeholder. Online download not offered (D-v3-18)
- [x] Anti-cheat badge: games.json by exe, then the anti-cheat's own folder in the game folder; "Strict policy" badge
- [x] Profiles 2.0: Clean RAM "when memory is low" (default) or "always" (gentle methods only, Core `clean_memory_always`), Boost policy auto/strict (no CPU core changes; Mini HUD only after a notice), Mini HUD allowed, session recording, apps to close, services to pause, Focus template, Wi-Fi game mode, power mode, notes; templates Competitive / Story / Laptop on battery; JSON import/export validated against the profile schema and re-checked against Part 3 (`profile_vet`)
- [x] Play through each launcher's own URI or command (docs/LAUNCHERS.md, with sources); the program directly only for games added by hand; `game_launch` re-checks every command against an allow-list. The profile applies when the game's process is detected (automatic Game Mode now also closes the profile's apps and follows its recording choice; Focus template turns Focus mode on and off with the game)
- Deferred, labelled "Applies from …" in the editor: CPU cores and I/O priority (Step 12; now Held back, D-v3-20), Mini HUD (Step 13; now applies) (network profile and Wi-Fi game mode now apply: Step 11). Launch commands marked Community need manual checks L1–L3

## Step 11 — Network 2.0
- [x] Honest labels: Traffic Shaper (Focus text, templates now apply real rules, download limits and DSCP priority Not available, rule lifetime), Live Traffic adapter stat from the WLAN API (was hard-coded), Settings (no driver modules, relay routing has no effect yet, WinDivert option removed), Route Lab relay text
- [x] Bufferbloat Wizard: connection type, idle/download/upload latency, grades A+…F on the spec scale shown in the UI, measured speeds, router guide (SQM/fq_codel/CAKE at ~90%), re-test and compare, top uploaders with Traffic Shaper offer (`lib/bufferbloat.ts`, vitest)
- [x] Wi-Fi Doctor (`otx-net/wlan.rs`, read-only: band, channel, dBm, link speed, PHY, same-channel networks, advice; location-permission note); Wi-Fi game mode (Experimental, session; journaled `WlanSetting`, restored at session end and in crash recovery; fake-platform tests). Behaviour on real Wi-Fi: MANUAL_CHECKS N2
- [x] Background: background apps using the connection, Delivery Optimization switches with the "managed by your organization" warning, "pause during play" list (Session-scope firewall blocks in the Boost network step; safeguards tested)
- [x] Game-server monitor: active game card and session reports since Step 5 (Mini HUD: Step 13); Traffic Shaper safeguards (`shape_verdict` in Core and UI, suspended rules re-applied when the game closes; tests)
- [x] Route Lab "Would a relay help?" estimate with caveats (`lib/relayEstimate.ts`, vitest); DB-IP Lite network names: download on request (WinHTTP, allow-listed), MMDB validation, local lookups in Connections and traceroute, attribution there, in Settings and About; tests use a synthetic MMDB written by the test (D-v3-19)
- Multi Internet and the network reset are unchanged
- [x] Step 11 independent review (2.10)

## Step 12 — Benchmark Lab 2.0
- [x] Modes: Baseline vs Boosted, per-tweak A/B (from a Tweak Card's "Test this on my PC"), session compare (several sessions per side, from Sessions). Guided protocol: game + repeatable scene, checklist gating Start, one warm-up run that doesn't count, 5 runs per side (4–10), 60 s (30–180), interleaved A B B A … for live toggles, blocked with restart instructions otherwise (progress survives an app or PC restart), 3 s countdown, global start/stop hotkey registered only while a test runs (no window is shown or focused)
- [x] Metrics (Appendix B) computed in Rust from captured frames (`otx_sessions::ab::RunMetrics`) + ping/jitter/loss (1 echo/s to the game server or first ISP hop); exact two-sided Mann–Whitney U (DP over doubled mid-ranks, exact with ties) up to 20 per side, normal approximation above; verdict rules with noise band, practical thresholds and guard metrics; 3 runs per side explained as never significant. Run quality flags: CPU throttling, background CPU spike, GPU at throttle temperature, power source change → "Repeat this run" / "Keep it"
- [x] Reference-value fixtures from SciPy 1.16.3 (`tools/benchstats/make_fixtures.py` → `data/bench_fixtures.json`, schema) shared by Rust and TS tests; no-effect simulation ≥95% "No measurable difference", clear effect "Better"/mirror "Worse"; CI end-to-end with the test game (`testgame_benchmark_lab_ab`, gated by `OTX_ALLOW_SYSTEM_CHANGES`)
- [x] Results feed Tweak Cards (personal result with headline and date, re-test asked after a Windows build or GPU driver change; Worse turns the tweak off); export HTML (self-contained, escaped), JSON, CSV with system facts and no personal data
- Profile fields CPU cores and I/O priority are now labelled Held back (D-v3-20)
- [x] Step 12 independent review (2.10) — 2 blockers + 9 should-fix + 6 nits; all fixed or decided, see log and D-v3-21

## Step 13 — Mini HUD
- [x] Native click-through no-activate window: new crate `otx-hud` (Win32 + GDI, own thread and message loop; `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`, `MA_NOACTIVATE`, `HTTRANSPARENT`, `SWP_NOACTIVATE`; only its own window is ever moved). FPS, 1% low, frame time (Core `PeekCapture`: live frames without taking a session's or Benchmark Lab's capture), CPU %, GPU % and temperature (system-wide counters, driver sensors), ping (1 echo/s to the game server or first hop); at most twice a second; corner and Minimal/Neon style in Settings with a preview. Driven from the app's Rust side, so it works with the window closed to the tray; shows only while the allowed game is in front
- [x] Per-game allow (profile "Allow the Mini HUD", now live; strict anti-cheat games only after the notice; an imported profile can't turn it on); hotkey (default Shift+Ctrl+Alt+H, handled in Rust); exclusive fullscreen explained
- [x] Foreground-unchanged test (`otx-hud` `never_takes_focus_and_stays_light`: 120 updates in both styles, foreground window compared after each, extended styles checked); ≤10 MB, ≤0.5% core — measured here: 0.08–0.18% of one core at 2 updates/s, +0.4–0.7 MB private. The data sampler (CPU/GPU counters every 2 s, GPU temperature every 10 s) measured about 0.28% of one core here (`otx-monitor` example `hud_cost`, read-only); window and sampler together are re-measured with the release build in Step 19 (PERF.md)
- [x] Independent review (2.10) fixed: capture ownership lock in the Core (a peek can't take a session's capture), stale frames no longer shown, tail-only frame scan, lighter sampler, ping falls back to the first hop ("ISP ping"), HUD ends its capture and resets "hidden" when the game changes, hotkey only acts with an allowed game, hidden in exclusive fullscreen, bad corner/style values in imports dropped (D-v3-23)

## Step 14 — Game-time etiquette
- [x] Notification gating: app `etiquette.rs` asks `SHQueryUserNotificationState` (every state mapped and tested), whether the detected game owns the foreground window, and whether a game session runs (`notify_gate`); the UI polls it every 2 s and holds non-critical toasts until the gate opens (last three shown, the rest summed up; all of them stay in Recent activity). Feedback while the user is looking at OTX.GNG's own window is shown at once
- [x] Critical messages (Game Mode failed and was put back, Boost couldn't start or end): a silent Windows toast with `SuppressPopup` while the user is busy (straight to the notification centre, never takes focus) plus the tray tooltip; AUMID `io.github.otxgng.app` set for the process
- [x] No focus stealing: `show_main` only activates the window when the user asked (tray icon or menu, first launch); a second launch or anything automatic never activates it while a game or full-screen app is in front (`may_activate`, tested)
- [x] Hotkeys: each one off until turned on in Settings (Benchmark Lab's only during a test), restart default moved to Shift+Ctrl+Alt+Q (settings v3 migration), registration failures shown inline on the row and in a message; `RegisterHotKey` via the global-shortcut plugin
- [x] Tray menu: Boost now / End boost (works from the tray with the window closed; the profile of the running game, else the default), Mini HUD (check mark), Revert everything, Open, Quit (asks to end an active boost first)
- [x] Tests: every notification state and the activation rule (Rust), toast XML escaping, the UI queue (vitest), hotkey switches (e2e); fullscreen-game checks E1–E6 in MANUAL_CHECKS
- [x] Independent review (2.10) fixed: tray lock no longer held across main-thread calls (freeze), Quit always possible, tray Revert and restore hotkey run in Rust, boost state follows the Core's answers (dry run, per game, exited process), tray Boost honours Dry run and close/keep lists, settings and hotkeys saved for autostart into the tray, held messages shown when the window is seen and logged to Recent activity, no banners while a game runs, Mini HUD tray item greyed out without an allowed game, tooltip within 128 characters, XML control characters stripped, migration and queue tests (D-v3-25)

## Step 15 — Community servers + OTX Relay
- [ ] Signed lists (Ed25519, schema, valid_until, no rollback, bundled fallback) + tools/sign-list
- [ ] Relay hardening + ICMP probe endpoint; Docker + RELAY_HOSTING.md

## Step 16 — Settings, privacy, i18n, accessibility, diagnostics
- [ ] New settings sections; every network request listed with toggle
- [ ] All strings extracted; pseudo-locale; CI missing-key check; translator guide
- [ ] Diagnostics ZIP with redaction (+ tests); backups incl. profiles + evidence

## Step 17 — Installer, updater, signing, CI/CD
- [ ] Installer: upgrade keeps data, uninstall policy, non-elevated start after install
- [ ] Updater (tauri-plugin-updater, passive, channels)
- [ ] SignPath-ready pipeline + CODE_SIGNING_POLICY.md
- [ ] CI matrix windows-2025/2022, fmt/clippy/deny/audit, e2e, fuzz smoke, perf job, pinned actions, Dependabot, rust-toolchain.toml
- [ ] Release workflow: SBOMs, SHA256SUMS, provenance, latest.json, draft only
- [ ] Step 17 independent review (2.10)

## Step 18 — Documentation
- [ ] README, USER_GUIDE, ANTICHEAT_NOTES, SECURITY, PRIVACY, RELAY_HOSTING, TWEAKS.md (generated), CHANGELOG, CONTRIBUTING, CODE_OF_CONDUCT, templates, THIRD_PARTY_NOTICES
- [ ] CURRENT_FEATURES.md for v0.3.0; link check

## Step 19 — Final QA and release candidate
- [ ] Quality gate + CI green; budgets met
- [ ] Final security + anti-cheat review over the whole diff
- [ ] MANUAL_TEST.md; version 0.3.0 everywhere; CHANGELOG + release notes
- [ ] Release workflow dry run; NEEDS_YOU.md final; report

## Log
| Date | Item | Commit | Notes |
|---|---|---|---|
| 2026-12-06 | Step 0 | — | Branch created; audit started |
| 2026-12-06 | Gate | e36e4cf, 0af35d5 | fmt/clippy clean; ESLint added (1 real bug fixed in Home) |
| 2026-12-06 | 1.3 | 9600b2e | Journal v2; 300-round fault injection; v1 migration test |
| 2026-12-06 | 1.8 | ab3e128 | ProcessAccess; QUERY_INFORMATION dropped; OpenProcess scan test |
| 2026-12-06 | 1.6 | c257b97 | Privileges dropped (child-process test); data dir SY+BA only; logs rotate daily, 7 kept |
| 2026-12-06 | 1.7 | 0c158e1 | Protocol 2; deny_unknown_fields; token buckets; NeedsRepair + Restart button |
| 2026-12-06 | 1.5 | 8ffeead | Stop/PRESHUTDOWN/sign-out/resume revert session scope; decision-table tests |
| 2026-12-06 | 1.2 | 4407a8d | 20 Tweak Cards; card/manifest agreement + no-FPS-promise tests; TWEAKS.md generated |
| 2026-12-06 | 1.1, 1.10 | 73fe4f6 | Platform trait + FakePlatform; restore point ProtectionOff/TooSoon honest text |
| 2026-12-06 | Step 2 (part) | 385f144 | Shared process snapshot, sampling states, WebView2 memory target Low when hidden, bundle budget |
| 2026-12-06 | Step 1 review | b1c6d0b, 3999e37 | Blockers: publisher signers made CS2 "anti-cheat" (fixed: vendor-only signers + test); data folder takeover → HKLM writes (fixed: owner + junction refusal + undo data bound to manifest). Should-fix: sleep/sign-out wiped shaper rules (prune-only, shaper persistent), uninstall order, fail-closed ProcessAccess, restore-point wording ("requested"), dry-run recovery kept undo data, STOP_PENDING + start-up failure status, log redaction, rate-limit/pipe/log/installer tests, foreign Hello → version mismatch. Decided: name-or-signer protection (D-v3-05), app-only restart (copy already points to the installer), card power default (FakeSys default value, not a real write) |
| 2026-12-07 | Step 8 review | (this commit) | Blockers: Startup tab could delay/turn off anti-cheat and security services and items (fixed: view-only by anti-cheat service name, program and vendor signer, refused in Core and journal undo, tests); close during play could close the game or its launcher (fixed: games, launchers, the session's game, kept apps and protected signers refused); automatic RAM cleanups could trim the running game (fixed: game passed as skip). Should-fix: reopen also when the game exits, a failed service stop stays journaled until it runs again, standby purge only when Critical with Smart mode off, no UNC/device paths in SYSTEM signature checks and ListStartup in the change rate bucket, UI text. Nits: 12-service cap and idle count, Task Manager wording; N1 (re-enable writes an 'on' flag instead of restoring 'no value') decided harmless; N5 noted in D-v3-13 |
| 2026-12-06 | 1.9 | 6d67130 | data/*.json + schemas; never-touch by signer; voice/streaming/peripheral tools now protected |
| 2026-12-06 | Step 2 (metrics) | 4df297f | Core self-metrics + ETW session stats on Settings; network ETW on demand, stops after 60 s idle |
| 2026-12-06 | Step 2 (measure) | (this commit) | Measured with Thinuda's OK: idle window 169% → 3.3% of one core (static floor, idle pause, no idle springs/transitions); 518 MB still over budget → Step 3 (D-v3-07). Autostart unchanged |
| 2026-12-06 | Step 3 | (this commit) | Neon Glass 2.0: glass levels (only shell + dialogs blur), tokens + WCAG test, Inter for UI text (Rajdhani dropped), HTML splash removed when ready, grouped sidebar, status chips + Revert everything, 13 new components, dev gallery, Playwright + axe (8 tests), page switch median 30 ms. Pre-existing npm audit findings (vitest/tinypool, i18next) left for Step 17 |
| 2026-12-06 | Step 3 (measure) | (this commit) | Measured with Thinuda's OK: window idle 384–425 MB (was 518), CPU 2.7–3.4% of one core, GPU-process CPU 1.0% → 0.36%. Autostart unchanged |
| 2026-12-06 | Step 4 | (this commit) | Boost 2.0 pipeline (BoostEnv + FakeEnv, 10 steps, Win11 power mode, throttling opt-out, memory only under pressure), Home command center, wizard Quick check / Preset / Privacy. Found and fixed: the session calmed the app that started it when its exe was listed; bell label axe finding |
| 2026-12-06 | Step 5 | (this commit) | otx-sessions crate (Appendix B stats, correlation, detection rules, SQLite store, export), app recorder + detection 2.0, test game, Sessions page, Home last-session card. Found and fixed: NaN frame times shifted every later frame; LiveChart threw on hex colour tokens (StatTile sparklines since Step 3); scrollable timeline not keyboard-reachable. Test game on this PC: every present occluded by other windows, so cap numbers are only meaningful on CI (MANUAL_CHECKS G1) |
| 2026-12-06 | Step 6 | f600b2d | Bottleneck Analyzer: shared Rust/TS rules checked against 18 fixtures, confidence, "How we decided", missing data; live in Usage Monitor and the active game card, saved in match reports and HTML export. Old analyzer removed. VRAM/thermal/CPU-limit inputs wait for Step 9 (D-v3-11) |
| 2026-12-07 | Step 7 | 6448047 | PC Checkup: otx-checkup rules (9 categories, wording ban test), Core facts (registry, one CIM script, bcdedit, hosts, DNS answer test, DPC/ISR trace), app user facts (displays, Wi-Fi band, DirectX prefs, overlays, games on HDD), 10 repairs incl. refresh rate with 15 s keep/revert, page + Home card + Health Score factor. Read-only real scan on this PC (elevated, with OK for measurements): 4 s quick. Found and fixed: PowerShell unrolls one-item arrays (memory/chassis came back empty), stdin scripts break multi-line blocks, a single DNS timeout gave a false Problem; mock checkup data moved out of the entry bundle |
| 2026-12-07 | 8.2, 8.3 | 06f5cb5 | RAM Cleaner pressure levels and Smart-mode rules in the Core and the app; Boost's memory step uses them; DNS label. The old 25% / 85% rule would clean a healthy 16 GB PC at 20% available — gone |
| 2026-12-07 | 8.1 (UI, presets) | 7606857 | Tweak Cards everywhere in System Tweaks, presets via one pure rule (`lib/presets.ts`) for mock and real backends; presets only add, Default undoes. First-run wizard moved out of the entry bundle (budget) |
| 2026-12-07 | 8.1 (new tweaks) | cb486a0 | 8 new cards (4 switchable), DxPref op with injection-safe values and journal check, TWEAKS.md regenerated; Tweak Cards JSON moved out of the entry bundle (581 KB). Mechanisms checked against Microsoft docs: only the policy keys are documented for Delivery Optimization and active hours (D-v3-13) |
| 2026-12-07 | Step 10 | (this commit) | Library 2.0: 8 more launchers + manual add with fixture tests, local art and placeholder, folder anti-cheat detection, Profiles 2.0 with templates and checked import/export, Play by launcher command (docs/LAUNCHERS.md), automatic Game Mode closes the profile's apps. Rust + vitest + e2e |
| 2026-12-07 | Step 11 | 4417f50 | Network 2.0: shared shaping safeguards (Core + UI) with suspend/re-apply, Boost network step (pause during play, Wi-Fi game mode with journaled WLAN undo), Bufferbloat Wizard, Wi-Fi Doctor, Background tab, relay estimate, DB-IP names via WinHTTP + maxminddb (download on request), honest Traffic Shaper/Settings labels. Rust (fake platform, synthetic MMDB) + vitest + e2e. Nothing changed on this PC: Wi-Fi Doctor's read-only test ran; Wi-Fi set, firewall and DB-IP download are manual checks N1–N5 |
| 2026-12-07 | Step 11 review | (this commit) | Blockers: a Focus rule could hit a running game with no Boost session, after a Core restart, or while a session restarted (fixed: Core holds back every running game — session, app-reported, `processes.json` games — saves the rules in its data folder, no re-apply between sessions; tests). Should-fix: pause list missing from the watcher's deps; no signer check (fixed: protected and anti-cheat signers refused in Block, Limit and pause, test); DB-IP kept ~17 MB loaded (now loaded on first lookup, dropped after 10 min idle); grade B text said "barely" (now states the ms and that SQM could help); unaligned WLAN struct read (`read_unaligned`). Nits: firewall group and QoS name checked before undo, shaper changes serialised and re-applied when keep-untouched changes, Wi-Fi journal errors reported per setting, no band guess from the channel number, unused `release()` removed, redirects refused, async `geo_lookup` |
| 2026-12-07 | Step 12 | (this commit) | Benchmark Lab 2.0: three modes, guided protocol with warm-up, ABBA/blocked order, countdown and hotkey; Rust run metrics + quality flags from the Core capture; exact Mann–Whitney (Rust + TS port) checked against SciPy fixtures; verdicts with noise band, thresholds and guards; results on Tweak Cards with re-test triggers (GPU driver version via DXGI); HTML/JSON/CSV export. Rust + vitest + e2e; CI test-game A/B. Nothing changed on this PC (the system-changing test skips locally) |
| 2026-12-07 | Step 12 review | (this commit) | Blockers: a run could be measured on the wrong side after an affected run, a failed switch or an app restart (fixed: the side is checked and set right before every run, errors block the run, the game must match); a blocked test of a tweak that was on compared on vs on (fixed: any switch of a restart-bound tweak pauses for the restart, remembered across restarts, also before the warm-up; restoring it says a restart is needed). Should-fix: capture ownership (busy flag set before any await; recorder, FPS probe and capture_start leave a bench capture alone; cancel/stop only stop their own capture), fair-run sampling baselines and same-interval game CPU, one ping target per test, Nagle / NIC power / foreground boost not testable by game runs, run length enforced by the Core (only the run's own seconds count; UI uses a deadline), "not measured" headline and 0.1% low not offered as main metric, preview results labelled on cards and CSV, CI test fails if the test game is never captured, Boost mode blocked order and honest session end. Nits: doc comment placement + Microsoft Learn URL, capture_taken after StartCapture, HTML "—", stop during start, fixtures LF + a 15v25 case |
| 2026-12-07 | Step 13 | 45683ce | Mini HUD: `otx-hud` crate (GDI window, pure layout/placement/pacing logic shared in wording with the TS preview), Core `PeekCapture`/`EndPeek` (live-only capture trimmed to 30 s, never takes another owner's capture), app driver with its own monitor and pinger, per-game allow + import guard, Settings panel with preview, hotkey in Rust. Rust (focus/cost test, pacing, layout, peek window, live stats) + vitest + e2e. The HUD was shown on this PC for a few seconds to check its look (a click-through window; nothing changed) |
| 2026-12-07 | Step 13 review | d041b71 | Independent review fixes: Core capture control lock (peek can't take over a session's capture; elevated CI test), stale-frame cutoff and tail scan, sampler every 2 s / 10 s (≈0.28 % core measured), ping fallback labelled "ISP ping", EndPeek and hidden reset on game change, hotkey only with an allowed game, hidden in exclusive fullscreen, `serde(other)` and import validation for HUD look, HUD moves only when its place changes, stronger focus test (DPI aware, stand-in game window in CI). D-v3-23 |
| 2026-12-07 | Step 14 | abced94 | Game-time etiquette: `etiquette.rs` (SHQueryUserNotificationState gate + session state, `notify_gate`, quiet critical toasts with SuppressPopup + tray tooltip, `may_activate` guard on `show_main`), `tray.rs` (Boost/End boost in Rust, Mini HUD check, Revert everything, Open, Quit asks during a boost), UI toast queue, hotkeys off until turned on with inline refusal, restart default Shift+Ctrl+Alt+Q (settings v3). Rust + vitest + e2e; manual E1–E5. D-v3-24 |
| 2026-12-07 | Step 14 review | (this commit) | Independent review fixes: tray freeze (lock across main-thread calls), Quit fallback, Revert everything and restore hotkey in Rust, accurate boost state, tray Boost honours Dry run and close/keep lists, automation settings and hotkeys saved for autostart, held messages shown when seen and logged, critical toasts silent while a game runs, Mini HUD tray item state, tooltip limit, XML control characters, migration/queue tests. D-v3-25 |
