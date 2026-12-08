# OTX.GNG v0.3.0 — decisions

Format: date · decision · why · alternatives considered.

## 2026-12-06 — D-v3-01: Keep v0.2 window/tray memory numbers as the "Before" baseline
- **Why:** launching the installed app on the development PC could trigger automatic actions (auto Game Mode,
  RAM routine), which rule 2.6 forbids. The v0.2 numbers were taken on the same PC with the same method.
- **Alternatives:** launch with automation disabled (would require changing the user's settings); measure in CI
  only (no WebView2 GPU process on a headless runner, so numbers would not be comparable).

## 2026-12-06 — D-v3-02: rustfmt with `max_width = 140`
- **Why:** the codebase was written with long single lines and never formatted. A 140-column limit keeps diffs
  readable while fixing F1 with far less churn than the default 100.
- **Alternatives:** default 100 (≈2× more reformatted lines, harder review of the first commit).

## 2026-12-06 — D-v3-03: Which v0.2.0 changes count as "session" scope
- **Decision:** every v0.2.0 entry with `temporary: true` migrates to `session` (Game Mode steps, Usage Monitor
  priority and efficiency changes, RAM Cleaner memory priorities, Traffic Shaper rules); `temporary: false`
  migrates to `persistent` (tweaks, DNS, Multi Internet metrics). Session changes are now also undone at sign-out,
  shutdown, service stop and resume-without-a-session (Step 1.5), not only at the next Core start.
- **Why:** v0.2.0 already undid them at every reboot; the spec's lifecycle rules make that explicit and cover Fast
  Startup, where the Core never restarts. One visible difference: a Traffic Shaper rule set by hand is removed
  after the PC sleeps when no game session is active. The Network page should say so (Step 11).
- **Alternatives:** a separate "manual" scope for shaper rules (not in the spec's four scopes; revisit in Step 11
  if it proves annoying).

## 2026-12-06 — D-v3-04: Privileges the Core keeps
- **Decision:** keep SeChangeNotify, SeProfileSingleProcess (memory lists), SeIncreaseQuota (file cache trim) and
  SeSystemProfile (kernel ETW); remove everything else at start-up.
- **Why:** these are the only privileges the code enables or needs. Restore points, firewall, QoS, registry,
  services and DNS rely on SYSTEM's group memberships and ACLs, not on token privileges. If a CI or manual test
  shows a feature failing after the drop, add that privilege back here with its reason.

## 2026-12-06 — D-v3-05: Step 1 review fixes that change behaviour
- **Shaper rules are `persistent`, sleep and sign-out revert nothing that is still in effect.** Supersedes the
  "removed after sleep" part of D-v3-03. Stop and shutdown revert session changes; sign-out and resume only drop
  session process changes whose processes have exited (`Journal::prune_exited`). A Traffic Shaper rule stays until
  the user removes it, uses Revert everything, or uninstalls. **Why:** the review showed a laptop silently losing
  Block rules on wake while the UI still listed them. **Alternatives:** filter SessionLogoff by session id and
  re-apply rules after resume (more moving parts, same result).
- **Anti-cheat signers are vendor-only.** Game publishers (Valve, Riot, Epic, EA, Activision, Tencent, Roblox) sign
  their games too, so their certificates are `publisherSigners` and identify an anti-cheat only together with its
  process name. **Why:** v0.2.0 regression — CS2 could not be prioritised.
- **Never-touch matching is name OR signer (union).** 3.3 asks for path plus signer instead of name alone, because a
  name alone can be faked. For a never-touch list a fake name only makes OTX protect more, so name matching stays as
  a safety net and the signer check (in `ProcessAccess::open`) catches renamed files. `pathPrefix` documents where
  the genuine file lives; it never narrows protection. **Alternatives:** require path and signer (a renamed or
  moved protected process would lose protection).
- **The user's "keep untouched" list** (3.3) is implemented with the Background apps tab (Step 8.5), where the user
  manages it; until then Game Mode only touches the apps the user picked.
- **The data folder must be owned by SYSTEM or Administrators.** A folder someone else created is moved aside unread;
  a junction is refused. Journal tweak undo data must match the tweak's manifest before the Core writes it.

## 2026-12-06 — D-v3-06: Idle game detection polls instead of using ETW process events
- **Decision:** with no window and no game, the app checks for game starts every 5 s with one
  `NtQuerySystemInformation` snapshot (≈1 ms CPU), shared with every other consumer.
- **Why:** Step 2 suggests ETW kernel process start/stop events, but a real-time session on the kernel-process
  provider needs elevation, and game detection runs in the unprivileged app so it keeps working without the
  Core. v0.2.0 measured 0.000% Core CPU idle and the app's 5 s poll is far below the 0.5% budget.
- **Alternatives:** move detection into the Core with an ETW session (revisit if Part 8 budgets are missed).

## 2026-12-06 — D-v3-07: The glass look must get cheaper in Step 3
- **Finding:** measured on this PC, the v0.3 window idles at 518 MB private (GPU process 385 MB) and 3.3% of one
  core after the idle-redraw fixes; glass Off gives 397 MB and 2.15%. Budgets are 150 MB and 2%.
- **Decision:** Neon Glass 2.0 (Step 3) uses at most a few blurred layers (app shell and modal), smaller blur radii
  and no SVG lens filter on lists and cards (solid translucent fills instead), and the idle pause stays. The
  first-run wizard's full-screen backdrop blur is also replaced. Step 3 re-measures with the PERF.md method.
- **Alternatives:** drop glass entirely (loses the look Thinuda asked for); accept the miss (breaks Part 8).

## 2026-12-06 — D-v3-08: Neon Glass 2.0 choices
- **Glass levels:** level 1 (panels, cards, controls) is a translucent fill with the edge light and sheen but no
  `backdrop-filter`; level 2 (sidebar, top bar) and level 3 (dialogs, popovers, palette) blur. Full-window scrims are
  dark, not blurred. The SVG lens stays only on the one hero element (the Boost orb). **Why:** D-v3-07.
- **Fonts:** Inter for all UI text including headings; Orbitron for display headings and HUD numbers; JetBrains Mono
  for numbers in tables. Rajdhani and Orbitron 900 are no longer bundled.
- **Splash:** plain HTML in `index.html`, painted before any script and removed when the first system snapshot
  arrives (1.5 s cap). The old React splash waited a fixed 1.9 s. Branding text unchanged.
- **Mocked IPC:** Playwright runs the app against the existing browser mock backend (`src/backend/mock.ts`) instead
  of `@tauri-apps/api/mocks`; it already implements every command with realistic data and is what the preview uses.
- **Snapshots:** screenshots are saved as CI artifacts and reviewed, not pixel-compared: live mock data and font
  rendering differ per run and runner, so pixel baselines would fail without a real regression. Tests assert no
  horizontal overflow, axe (no serious/critical), keyboard behaviour and the page-switch budget.
- **Sidebar groups** contain only pages that exist; Sessions and PC Checkup are added by Steps 5 and 7.

## 2026-12-06 — D-v3-09: Boost 2.0 design
- **Pipeline:** each Boost step is a method on `pipeline::Run` over a `BoostEnv` trait. `CoreEnv` is the real one
  (actions + journal); `FakeEnv` records calls so every step, the dry-run path and the access-denied path are unit
  tested without touching this PC (2.6). A step that fails undoes its own changes and the run continues.
- **Power mode:** the Windows 11 "Best performance" mode is set with the documented
  `PowerSetUserConfiguredAC/DCPowerMode`, looked up at run time in System32 `powrprof.dll` so the Core still starts on
  Windows 10 (which falls back to the performance power plan). Only the three documented GUIDs are ever written,
  including from journal undo data. On battery it is skipped unless the profile allows it (off by default).
- **Memory:** cleaned only under pressure (available < 25 % or commit > 85 %); otherwise the step says why it was
  skipped. Emptying a healthy standby list costs more than it gives.
- **Access denied** (anti-cheat-protected games) is a normal "skipped", not a failure.
- **Owner:** the app that started a session is never calmed, even if its exe is on the background list.
- **Other boosters** (a fixed list) are reported in pre-flight, never closed.
- **Findings** on Home and in the wizard come from the Health Score until PC Checkup (Step 7) replaces them.
- **Preset** chosen in the wizard is stored only; PC Boost (Step 8) offers it and asks before applying anything.

## 2026-12-06 — D-v3-10: Sessions and detection design
- **Where:** the recorder and detection run in the app's Rust side (they work with the window closed to the tray),
  using the app's unprivileged monitor. Frame times come from the Core's existing DXGI capture; the ping target from
  the Core's per-app traffic (the game's top remote address). Storage is per user, so it lives with the app.
- **One capture at a time:** the Core captures one process. A session owns it; Benchmark Lab can still take it, and
  the session report then says its frame data is missing. The detection probe runs only when no session records.
- **Probe:** an unknown fullscreen foreground app is probed once per process for 3 s; ≥ 30 presents/s counts as a
  game. The deny list and non-game categories run first, so fullscreen video players and browsers are never probed.
- **Stickiness:** once detected, a game stays detected until its process exits (alt-tab must not end a session),
  unless the user marks it "Not a game".
- **Thresholds** for the timeline: background CPU ≥ 10 % of the PC, I/O ≥ 20 MB/s, network ≥ 1 MB/s; updaters at
  ≥ 1 % / 1 MB/s; Defender at ≥ 5 % / 5 MB/s. Per-process I/O counts all I/O (files and devices), so the report says
  "disk/file I/O".
- **Runs shorter than 30 s are not saved** (launcher splash screens, crashes on start).
- **Frame times are stored as raw f32** (about 2 MB per hour at 144 FPS); the UI gets a 1,200-point chart, exports
  include every frame.
- **Test game window is topmost:** Windows throttles covered flip-model windows, which would make the cap test fail
  for reasons unrelated to OTX; the test game reports occluded presents and the test treats such runs as manual.

## D-v3-11 — Bottleneck Analyzer rules (Step 6)
- **One rule set in two languages:** the Rust rules (`otx-sessions::bottleneck`, used for saved reports and exports)
  and the TypeScript port (`src/lib/bottleneck.ts`, used live) must give the same answer. Both run the 18 cases in
  `data/bottleneck_fixtures.json` through identical synthetic-trace generators; a change to one side fails the other's
  tests until it is ported.
- **Priority order:** Capped → VRAM full → Throttling → RAM pressure → Storage hitches → GPU-limited → CPU-limited →
  Network → No clear limit / Unknown. The first match is the verdict; later matches are shown as "Also:".
- **Capped needs a known cap** (the user's cap or a common refresh rate within 3 %). A steady FPS that matches no
  known cap is "No clear limit", not a guess.
- **Confidence** counts three things: ≥ 100 frames, GPU data present, ≥ 30 samples. Three = High, two = Medium,
  fewer = Low. Unknown is always Low. Every verdict lists the data that was missing.
- **Live analysis has no frame times**, so the live verdict (Usage Monitor, active game card) never says Capped and
  uses the last 30 s at one sample per second. The saved report uses frames and stutters.
- **VRAM, GPU temperature and CPU-limit data** come from Step 9. Until then those rules only fire in tests, and the
  report shows them as "Not available".
- **"Why is my game slow?" is gone;** `lib/analyzer.ts` was removed and its tests replaced by the fixtures.

## D-v3-12 — PC Checkup (Step 7)
- **Who reads what:** the Core (LocalSystem) reads machine facts — registry through `otx_tweaks::Sys`, one
  PowerShell CIM script (absolute System32 path, script as a single argument), `bcdedit /enum {current}`, the hosts
  file, and a DNS answer test (two rounds of three queries; any reply counts). The app reads per-user facts — display
  modes, Wi-Fi band, DirectX user preferences, running overlays and optimizers, game install drives. `Facts::merge`
  only fills empty fields, so neither side can overwrite the other.
- **Rules are pure:** `otx_checkup::evaluate(&Facts)` turns facts into findings. Missing facts are "Unknown", never a
  guess. A test bans FPS promises and "wasted" memory wording in every finding.
- **Repairs only put back Windows defaults:** TRIM, page file (system managed), Windows Update start type, TCP
  auto-tuning, power saver → Balanced, automatic DNS, Game Mode, windowed optimizations, refresh rate, and deleting
  `useplatformclock`. Each is journaled with `ChangeScope::Repair` and can be undone. Security settings (Secure Boot,
  TPM, VBS/Memory Integrity, DMA protection) are read-only with links.
- **BCD guard:** the only BCD repair deletes `useplatformclock`. It is Moderate (so never in "Fix all"), refuses when
  BitLocker protects the OS drive (guidance instead), makes a restore point first and says a restart is needed. The
  reverter only accepts `true`/`false`/absent values from the journal.
- **Refresh rate** is not in "Fix all": the user must confirm the picture within 15 s or the old mode comes back
  (`ChangeDisplaySettingsEx` with `CDS_TEST` first). It is a user setting, so it is not journaled; Windows Settings
  shows how to change it back.
- **Driver latency** is a 60 s kernel PerfInfo DPC/ISR trace (ferrisetw, session "OTX.GNG Latency"), marked
  Experimental. Times are relative to the first event and the clock offset is removed; LatencyMon is linked for a
  longer test.
- **Health Score:** one "checkup" factor (weight 10) = 100 − 25·problems − 8·can-improve, without power plan and
  startup apps, which have their own factors.
- **Deferred:** games on the integrated GPU and CPU throttling under load need sensors (Step 9); the bufferbloat
  finding uses the last Network Analyzer grade once it is stored (Step 11).

## D-v3-13 — New PC Boost tweaks (Step 8.1)
- **Documented keys only.** Microsoft documents Delivery Optimization and active hours only as policies
  (`HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization`: `DODownloadMode` 0 = HTTP only,
  `DOPercentageMaxBackgroundBandwidth`; `...\WindowsUpdate`: `SetActiveHours`, `ActiveHoursStart`, `ActiveHoursEnd`).
  The `S-1-5-20` and `WindowsUpdate\UX\Settings` values that Settings writes are undocumented, so OTX uses the
  policies and each card says Settings will show "managed by your organization" until the tweak is undone.
- **Active hours are fixed at 8 AM to 2 AM** (18 hours, the documented maximum), so update restarts can only happen
  from 2 AM to 8 AM. Picking hours from the user's session history needs a validated parameter in the Core protocol;
  it waits for Profiles 2.0 (Step 10).
- **`DxPref` op:** changes one entry of `DirectXUserGlobalSettings`, keeps the others, and undoes only that entry
  (removing it if it was absent). Entry names and values must be plain words or numbers, also when read from the
  journal, so undo data can't add entries. PC Checkup's repair uses the same op.
- **Session items stay in Boost:** power mode, services pause and close apps are greyed cards on System Tweaks that say
  where they are set; they are not persistent switches.

## D-v3-14 — Startup items (Step 8.4)

- **Same mechanism as Task Manager.** Run keys and Startup-folder items are turned off with the 12-byte `StartupApproved` value (first byte 02/06 on, 03/07 off, then a FILETIME), never by deleting or renaming the entry, so Task Manager, Settings → Apps → Startup and OTX always agree and the program keeps working when opened by hand. When the value didn't exist, undo deletes it again.
- **Who writes what.** Per-user items (HKCU, the user's Startup folder) are changed by the app in the user's session through the user ledger; the LocalSystem Core can't see the right HKCU. Machine items (HKLM, the common Startup folder, tasks, services) go through the Core and its journal. Both are scoped `user_choice`: kept on uninstall and on "Revert everything" unless the user undoes them one by one, since turning off a startup app is the user's decision, not an OTX tweak.
- **Narrow scope.** Only third-party sign-in/boot tasks (nothing under `\Microsoft\`) and third-party automatic services are listed. Services can't be turned off here, only switched to Automatic (Delayed Start). RunOnce entries and Store apps are view-only; Store startup is changed in Settings.
- **No made-up impact.** Task Manager's "Startup impact" is not public API, so OTX shows "Impact: unknown" until it has measured an item itself (later step).

## D-v3-15 — Background apps, keep untouched and paused services (Step 8.5)

- **Close during play lives in the app, not the Core.** A LocalSystem service runs in session 0 and can't enumerate or message the user's windows, so the app posts WM_CLOSE to the chosen app's visible top-level windows (what clicking X does) and waits 10 s. Only when the user ticked Force does it ask the Core to end the remaining processes, and the Core still refuses protected and kept apps. Closed apps marked "Reopen after" are started again by the app when the user ends the session. Reopening also runs when the app sees the game exit (the Core's watchdog ends the session then). The list lives in the app's memory: if OTX.GNG itself restarts mid-session, those apps are not reopened. Games, launchers, the session's game, kept apps and programs signed by security or anti-cheat vendors are never closed (Step 8 review B2, S5).
- **Keep untouched is enforced in the Core.** The app sends the list (`SetKeepUntouched`); the Core stores it in its data folder and checks it in `set_priority`, efficiency mode, `end_process`, the calm step and every RAM clean. Game Mode also carries the list in the session profile, so a stale Core copy can't miss it.
- **Pausing services never changes the start type.** A paused service is stopped (journaled first, `session` scope) and started again when the session ends; the start type stays as it was, so a crash or reboot mid-session leaves Windows' own configuration intact. A service is only stopped when its name is on the curated list and its program file is signed by the listed publisher (System32 programs signed by catalog count by location). Journal undo is limited to names on the list.
- **Evidence:** Community-reported, off by default; no FPS claim.

## D-v3-16 — Step 8 review decisions

- **Protected startup items are view-only.** Anti-cheat services (by name from `anticheat.json`), anti-cheat, security and Windows programs (by `processes.json` category) and programs signed by a security or anti-cheat vendor are listed but can't be turned off or delayed, in the app, the Core and journal undo. Voice, streaming and peripheral apps stay switchable at startup: not starting Discord with Windows is the user's call; the never-touch list (3.3) is about what OTX does to them while they run.
- **Re-enabling a per-user item** writes Task Manager's "enabled" flag rather than deleting a flag that didn't exist before. Windows treats both the same; undo from the ledger still restores the original exactly (review N1, harmless).
- **Delivery Optimization background limit (25%)** only limits background download bandwidth; updates still download and install, and the user can undo it. It doesn't weaken Windows Update in the sense of 3.1.7 (review N5).
- **The StartupApproved format** matches Task Manager's on Windows 11 (read-only check on this PC); writing it on a test VM (MANUAL_CHECKS S1) is release-gating.

## D-v3-17 — Sensors without drivers (Step 9)

- **GPU:** `D3DKMTQueryAdapterInfo` performance-data queries per hardware adapter (software renderers skipped by the adapter-type bits). Zero means "not reported" (shown as "Not reported by your GPU driver"), except a 0 RPM fan when the driver reports a maximum (zero-RPM mode). Implausible values (above 150 °C, above 200 % power, absurd RPM or clocks) are dropped. NVML is not loaded: D3DKMT reported temperature and clocks on both GPUs here; revisit only if a driver reports nothing.
- **CPU:** effective clock = `Processor Frequency` × `% Processor Performance` ÷ 100, total and per core; throttling shown from `% Performance Limit` (below 100 = held back). Values come from the counters the Usage Monitor already collects every second; nothing new runs when the panel is closed.
- **CPU temperature:** no driver (rule 3.1.3). The Sensor bridge reads LibreHardwareMonitor's own "Remote web server" `data.json` on 127.0.0.1 at a user-set port (default 8085), sends no credentials (a 401 explains how to proceed), and is off by default and labelled Experimental with its source. The panel warns that sensor tools load drivers some anti-cheats block (FACEIT blocks PawnIO) and that LHM's server is reachable from the network unless the firewall blocks it.
- **HWiNFO is held back:** its shared-memory interface headers are under a proprietary licence and the layout is only known from reverse engineering, and shared memory is a paid, time-limited feature in current versions. Can't be verified under rule 2.5.

## D-v3-18 — Library 2.0 launchers, art and profiles (Step 10)

- **Sources:** formats and launch commands are listed with sources in `docs/LAUNCHERS.md`. Only Steam and Xbox have vendor documentation. GOG, Ubisoft, Battle.net, Rockstar and Amazon follow Playnite's maintained open-source readers (read 2026-12-07) and stay Experimental until manual checks L1–L3 pass. EA documents no launch command, and itch launches through its own background service, so Play is off for both with a plain note ("Start it from the EA app"), rather than starting the game's program behind the launcher's back.
- **No program launches for launcher games:** launcher-managed games and their anti-cheat expect the launcher to start them. Only games added by hand start their program. `game_launch` re-checks each command against fixed URI prefixes and launcher program names, so a tampered library entry can't run something else.
- **Read-only databases:** Amazon's and itch's SQLite files are opened with `SQLITE_OPEN_READ_ONLY`; a test checks the file's bytes are unchanged afterwards. The bundled SQLite is the one `otx-sessions` already ships.
- **Game art:** local launcher caches only (Steam's named files; the Xbox package logo), otherwise a gradient with the game's initials. Online art download is not offered in v0.3.0: it would send the user's game list to a third party, and the spec makes it optional. Revisit with a consent screen if users ask.
- **Profiles 2.0:** "Clean RAM on launch" follows the RAM Cleaner's pressure rules by default. "Always" uses the gentle methods only and never purges the standby list while memory is healthy (that cache refills from disk). Boost policy "auto" is strict for kernel-level anti-cheats from `anticheat.json`. Fields whose engine lands in a later step are saved now and labelled "Applies from Step N", so nothing claims an effect it doesn't have yet. Import refuses unknown formats, drops values outside the schema (Realtime priority doesn't exist), and removes protected, anti-cheat, game and launcher programs from the close and calm lists, using the app's own Part 3 check.

## 2026-12-07 — D-v3-19: Network 2.0 (Step 11)
- **DB-IP Lite is downloaded on request, not bundled.** The two MMDB files are 8.0 + 9.3 MB compressed (DB-IP's
  pages, December 2026), about 40 MB on disk, and change monthly; bundling would roughly double the installer and
  ship stale data. Settings → Network names shows the size, downloads both through WinHTTP (Windows' TLS and proxy,
  host and path allow-listed), validates format version, type, build date and the full tree (`Reader::verify`),
  and never refreshes by itself: after ~35 days it shows "a newer month is probably out" and the user presses
  Update. The ASN file's field names aren't documented by DB-IP, so the reader takes the common MMDB names and shows
  nothing if they're absent (MANUAL_CHECKS N1). **Alternatives:** bundle (installer size, stale), reqwest + rustls
  (new TLS stack and ~40 crates for one download), fetch from the webview (CSP change, large IPC payload).
- **Download limits and DSCP priority are labelled Not available.** Download limits need a packet driver (rule
  3.1.3). DSCP was never applied (the QoS policy wrote `DSCP Value = -1`), and Windows only honours policy DSCP on
  some networks; per 3.6 the editor now says so instead of offering a setting that does nothing. The "Only while a
  game runs" switch and the WinDivert redirection option were removed for the same reason.
- **Traffic Shaper safeguards live in one function** (`otx_monitor::policy::shape_verdict`) used by the Core before
  every Focus rule and "pause during play" block, and by the UI (`shape_vet`) to explain. Never: Windows networking
  processes, anti-cheat, voice, streaming, system/security/peripheral/audio/accessibility tools, protected apps.
  Suspended: the session's game, and launchers while a game runs. The user's keep-untouched list also wins. The Core
  re-applies Focus rules when a session starts or ends, so a suspended rule comes back when the game closes.
  Turning Focus mode off now clears only Focus rules (`shaper_apply` with none); "Restore normal internet" clears
  everything, including a session's pause blocks.
- **"Pause during play" is one list** (Network Analyzer → Background) used by every game whose profile has "Pause
  internet for chosen apps" on (the old Network profile selector). Blocks are `Session` scope, named
  `OTX.GNG: pause …`; journal undo refuses any firewall rule name outside the OTX.GNG group.
- **Delivery Optimization uses the documented policy values** (D-v3-13: the Settings app's own storage isn't
  documented); the Background tab warns about "Some settings are managed by your organization".
- **Wi-Fi game mode** saves both values per connected interface in the journal (`WlanSetting`) before changing
  them and keeps the WLAN client handle open for the session, because Microsoft documents both settings as
  per-client votes that only apply while connected and reset on disconnect. Restore writes the saved value and
  closes the handle; a disconnected interface counts as restored. Whether the values survive the handle closing
  or a reboot isn't documented: MANUAL_CHECKS N2 records it. Jitter with and without it is for Benchmark Lab
  (Step 12).
- **Relay estimate** uses the direct ping (last traceroute hop, else live ping) and the ping to the chosen relay;
  relays can't report their own ping to a game server until Step 15, so the estimate says "Maybe: only if the relay
  reaches the server in under N ms" or "No" when the relay alone is slower. Routing stays Not available.
- **Step 11 review (2.10) changes.** A running game is held back whether or not a Boost session runs: the Core
  checks the session's game, the game the app reports with the Focus rules (`ApplyShaper.game`, re-sent whenever
  the running game changes), and any running program `processes.json` calls a game; launchers are suspended while
  any of them runs. Focus rules are saved in the Core's data folder (`shaper_rules.json`) so suspension and
  re-application survive a Core restart; "Restore normal internet" forgets them. Starting a session over another
  one doesn't re-apply Focus rules in between. Apply, re-apply and restore run one at a time, and a change to the
  keep-untouched list re-applies the rules. Programs whose file is signed by a protected or anti-cheat publisher
  are never blocked, limited or paused, whatever they are called. Journal undo removes a firewall rule only if it
  is in the OTX.GNG group and a QoS policy only for a plain program name. Downloads refuse redirects. The DB-IP
  databases load on the first lookup and are dropped after 10 minutes without one.

## 2026-12-07 — D-v3-20: Benchmark Lab 2.0 (Step 12)
- **Thresholds not in Appendix B:** P99 frame time and frame-time SD use 1 % of side A's mean, like average FPS.
  Guards: FPS tests guard 1% low and stutters; network tests guard jitter and loss. A guard blocks Better only when
  it is itself significantly worse by at least its threshold (and the mirror for Worse).
- **Statistics in two places, one truth:** the Rust module (`otx_sessions::ab`) and the TS port (`lib/benchStats.ts`)
  are both tested against the same SciPy reference file, so neither can drift. The UI computes verdicts in TS because
  runs live in the UI store across restarts; Rust computes the per-run metrics from frames.
- **Run quality flags** (offered as "Repeat this run" / "Keep it", never dropped silently): other processes above
  25 % of the CPU for ≥3 s; `% Performance Limit` below 90 % for ≥3 s (throttling); GPU at its throttle temperature;
  power source changed during the run. Stopping a run early discards it; a run with no captured frames must be
  repeated (wrong API or game not in front).
- **Session compare** uses stutters per minute, since sessions differ in length. The other metrics are as recorded.
- **Cards that can't be tested with game runs** say why (input feel, disk/boot effects, Boost-session cards that
  belong in Baseline vs Boosted, profile settings, held-back cards) instead of offering a test that can't show anything.
- **CPU cores and I/O priority in profiles are Held back** (were "Applies from Step 12"). Restricting a game's cores
  rarely helps on modern schedulers and can hurt; I/O priority has no documented per-process API for this use.
  Nothing claims an effect it doesn't have (3.6).
- **Re-test triggers:** a card result stores the Windows build and GPU driver versions. The driver version comes from
  `IDXGIAdapter::CheckInterfaceSupport(IDXGIDevice)`'s UMD version (documented to return the user-mode driver
  version); a change asks for a re-test instead of showing the old result.
- **Verdict actions:** Better leaves the tweak on, Worse turns it off, No measurable difference puts back the state
  from before the test. Results are stored locally only; exports carry CPU, GPU, RAM and Windows version, nothing else.

## 2026-12-07 — D-v3-21: Step 12 review decisions
- **The side is set right before each run,** not only between runs: the PC can be on the wrong side after an
  affected run, a failed switch or an app restart. A failed switch blocks the run. Switching a tweak that needs a
  restart pauses the test ("I've restarted: continue"), and that pause is stored with the test, so it survives the
  restart itself. This covers the A side too, when the tweak was on before the test.
- **Baseline vs Boosted uses blocked order.** Apps a Boost session closes stay closed after it ends, so an A run after
  a B run isn't a real baseline. Any Boost session is ended before the first run (stated in the setup), and the test's
  own session is ended at the end with a note.
- **Not testable with game runs:** Nagle (TCP only; the test pings with ICMP), NIC power saving (the test's own pings
  keep the adapter awake), foreground priority boost (only shows with busy background apps, which the run flags as
  unfair). Each card says so and points to its own test plan.
- **Run length is enforced by the Core side, not the UI timer:** `bench_run_start` takes the run's seconds and only
  frames, samples and pings inside them count (`ab::trim_to`); a stop before the time is refused. WebView timers in a
  hidden window can run late, so the UI counts down to a deadline instead of counting ticks.
- **One capture owner:** a `busy` flag is set before the first await of `bench_run_start`; the session recorder, the
  automatic FPS probe and `capture_start` leave the capture alone while it is set, and the session report says its
  frame data was taken. Cancel stops only a capture Benchmark Lab started.
- **One ping target per test,** picked by the first network run (game server, else first ISP hop) and stored with
  the test; a test with nothing to ping doesn't start.
- **0.1% low isn't offered as the main metric** (10,000 frames per run means over 160 FPS for 60 s); it is still
  reported when measured, and a metric missing from runs says why instead of "needs more runs".
- **Browser-preview results** are labelled as generated on the Tweak Card and in every export.

## 2026-12-07 — D-v3-22: Mini HUD (Step 13)
- **GDI, not Direct2D:** the HUD draws a few lines of text twice a second at most. GDI with a memory bitmap needs no
  device or factory, measured 0.08–0.18 % of one core and under 1 MB; Direct2D would add a device and DirectWrite for
  no visible gain. Per-window opacity (`LWA_ALPHA`, 225/255) instead of per-pixel alpha: GDI text has no alpha channel.
- **Driven from Rust, not the UI:** the web view can be closed to the tray. The app's Rust side reads the running
  game, its profile's `hud` flag (pushed with the other per-game extras) and the look; the hotkey is handled in the
  global-shortcut handler. The UI only explains when nothing appeared.
- **Live frames without taking the capture:** `PeekCapture` reads the last seconds of a running capture of that
  game, or starts a live-only one (kept to the last 30 s); a capture of another process is never touched, so sessions
  and Benchmark Lab runs are unaffected. `EndPeek` stops only a live-only capture.
- **Shows only while the game is in front** (the foreground window belongs to the game's process; window-manager
  queries only), on that window's monitor, scaled to its DPI. It re-asserts only its own topmost position.
- **Per-game allow only:** a profile import never turns it on, so the strict anti-cheat notice can't be skipped.
  Games without their own profile never show it.
- **1% low needs 1,000 frames** (Appendix B), so the HUD uses the last 20 s and shows "—" below ~50 FPS; FPS and
  frame time are from the last second.

## 2026-12-07 — D-v3-23: Step 13 review decisions
- **One lock for capture control:** `start`, `stop`, `peek` and `end_peek` in the Core's capture module run under one
  mutex, and the live-only flag is set inside it. Before, a HUD peek racing a session start could leave the session's
  capture marked live-only (trimmed to 30 s) or stopped by `EndPeek`. Elevated CI test
  `concurrent_start_and_peek_keep_the_owner`.
- **Stale frames show "—":** if the newest frame is older than 1.5 s (game paused, minimised, loading) the peek returns
  nothing instead of old numbers. The peek walks only the tail of the buffer (tolerating a little disorder), not all
  of it.
- **Sampler schedule:** CPU/GPU counters every 2 s and GPU temperature every 10 s, not every update: reading sensors
  costs about 12.5 ms here, which alone would break the 0.5 % budget at 2 Hz. FPS, frame time and ping still update
  every 0.5–1 s.
- **Ping fallback and label:** the game server is looked up again every 30 s; after 5 lost echoes in a row (servers
  that drop ICMP) the HUD pings the first internet hop and labels it "ISP ping", so it never passes off a hop's ping as
  the server's.
- **Exclusive fullscreen:** the HUD hides there (a topmost window can knock the game out of fullscreen). Over
  borderless games any overlapping window may make Windows compose instead of independently flip the game's frames;
  Settings says so and manual check M1 records the present mode with PresentMon.
- **Hotkey and game changes:** the hotkey only toggles while an allowed game runs; "hidden" resets and the live-only
  capture ends when the game changes. An unknown corner or style in a settings file falls back to the default
  (`serde(other)`) instead of failing the whole automation config, and the UI import drops such values.
- **Kept:** Rust (`{:.0}`, round-half-even on exact ties) and JS (`toFixed`) can differ on exact .5 ties in the
  preview; the preview shows sample values only, so this is left as is.

## 2026-12-07 — D-v3-24: Game-time etiquette (Step 14)
- **Who decides:** the app's Rust side answers "may I interrupt?" (`notify_gate`: Windows' notification state, the
  detected game in front, a running game session); the UI holds its own toasts while the answer is no. Rust only
  sends critical messages itself, because the UI may be closed to the tray.
- **"Until the session ends":** a running game or an active boost counts as a session, so messages wait even when
  the game is briefly in the background. Exception: when OTX.GNG's own window has focus the user is looking at it,
  and feedback for what they clicked is shown at once.
- **Critical = something was undone or couldn't be done** (Game Mode failed and was put back, Boost couldn't start
  or end). Shown as a silent toast that goes straight to the notification centre while the user is busy
  (`ToastNotification.SuppressPopup`), plus the tray tooltip until the icon is clicked. No window activation.
- **No focus stealing:** the window is only activated when the user asked: the tray icon or menu, or the first
  launch. A second launch while a game is in front is ignored (logged). The only focus call in the app is the
  window's `set_focus` in `show_main` (Tauri uses `SetForegroundWindow` for it), behind `may_activate`; there is no
  `BringWindowToTop`.
- **Hotkeys off by default:** the spec says only hotkeys the user enabled. Existing users' hotkeys are off after the
  update too (settings v3); the Settings rows say how to turn them on. The Mini HUD can always be toggled from the
  tray. Defaults use three modifiers (Shift+Ctrl+Alt+…), which games rarely bind.
- **Tray Boost runs in Rust** with the running game's profile (or the default profile) so it works with the window
  closed; the old "Restore normal internet" tray item moved to its hotkey and the command palette (the spec's tray
  menu has five items).
- **The Benchmark Lab hotkey has no switch of its own:** it is registered only while a test the user started runs,
  which counts as the user enabling it; it is unregistered when the test ends.
- **AUMID (Experimental until E3 passes):** toasts of an unpackaged app need an AppUserModelID that a Start menu
  shortcut carries. The app sets `io.github.otxgng.app` (the bundle identifier) for its process; whether the Tauri NSIS
  installer gives its shortcut the same id was not verified here (no installer source or official doc checked
  offline), so manual check E3 decides, and Step 18's installer work adds the id to the shortcut if it is missing. If
  no toast can be shown, the tray tooltip still carries the message.

## 2026-12-07 — D-v3-25: Step 14 review decisions
- **Tray lock:** menu setters wait for the main thread, so `tray::refresh` clones the items out of the lock first
  (the review found a freeze when a background thread and the HUD hotkey refreshed at once).
- **Boost state follows the Core's answers:** `report.active` (a dry run is not a boost), the session's game is
  remembered, a closing game clears the state only if the boost was for it, and a boosted process that exits
  undetected is noticed from the process list (no handles). Tray Boost and automatic Game Mode follow the Dry run
  switch, the profile's "close during play" apps and the keep-untouched list; End boost reopens what was closed. The
  Home BOOST's per-boost choices (its own close list) stay on Home.
- **Quit always possible:** if the Core can't end the boost, a second question offers to quit anyway (the Core still
  reverts when the boosted game, or for a game-less boost this app, is gone, or when the service stops). One dialog at a
  time, on top.
- **Tray actions run in Rust:** Revert everything (Core and user-scope changes) and the restore hotkey work with the
  window closed; the UI only reports what happened.
- **Settings kept on disk for the tray:** the automation settings (`automation.json`) and the enabled hotkeys
  (`hotkeys.json`) are saved in `%LOCALAPPDATA%\OTX.GNG` when the UI pushes them and loaded at start, so automatic
  Game Mode, the Mini HUD and hotkeys work after an autostart into the tray. Local files only.
- **Held messages wait to be seen:** after the session ends they show when the user next looks at the window, and
  each one is also written to Recent activity when held. With the window closed to the tray there is no UI to queue
  in; critical messages still go through Windows and the tooltip.
- **Critical toasts never pop a banner while a game runs,** even before its window is in front.
- **Mini HUD tray item** is greyed out unless the running game's profile allows the HUD.

## 2026-12-07 — D-v3-26: Signed community lists and relay hardening (Step 15)
- **Ed25519 with `ring` 0.17.14** (already in the local Cargo cache, so nothing new was downloaded): verify only in
  the app, sign only in `tools/sign-list`. The signature covers the exact file bytes; the file is never re-serialised
  before checking.
- **No key built in yet:** generating the official key is Thinuda's (2.9, secrets). Until the public key is in
  `crates/otx-lists/keys/official.pub`, the app uses the bundled list and the download button is off. Tests use
  throwaway keys generated at run time; no private key exists in the repository, and `sign-list keygen` refuses to
  write inside a git work tree.
- **What is checked, in order:** signature (any embedded key), schema (`deny_unknown_fields`, https URLs, IP syntax,
  lengths, unique ids; JSON Schema `data/schemas/community_list.schema.json` for the bundled file), `validUntil` in the
  future, `version` not below the highest accepted on this PC (stored next to the cached copy; never below the bundled
  version). A rejected download leaves the previous list in use and says why.
- **Bundled list trusted without a signature:** it ships inside the (code-signed) app. It holds three public DNS
  resolvers with their operators' privacy policies and no relays (none has gone through a reviewed pull request yet).
- **Downloads only on request,** from `raw.githubusercontent.com/Thinuda-GIT/otx-gng/main/community/` (added to the
  WinHTTP allow-list), at most 256 KB.
- **Relay: every endpoint authenticated.** The old unauthenticated "OTXP" ping is gone (it was a small reflection
  vector); ping, health/version and probe are HMAC-tagged control frames with a nonce. Unknown or forged frames get no
  reply. v0.2 apps can no longer ping a v0.3 relay (documented in RELAY_HOSTING.md).
- **Probe:** ICMP echo only, ≤ 10 per request, 1 request/s per token, relay-chosen payload, RFC 6890 special ranges
  refused. Linux uses an unprivileged ICMP datagram socket (no raw socket, no capabilities); Windows uses
  `IcmpSendEcho`. The Linux path is compiled on Windows too (it only fails at run time there), so it is type-checked
  here; it runs in the Docker image and in the `relay-linux` CI job (its ignored loopback test runs there). It stays
  **Experimental** until that job has passed on GitHub (it can't run on this PC).
- **App:** relays need a client ID and token (as the relay's `clients.txt` already did); the Route Lab estimate uses
  the probe's median and says "unavailable" when the server ignores ICMP.

## 2026-12-07 — D-v3-27: Step 15 review fixes
- **Replay protection for control frames.** Requests carry a signed `time_us`; the relay drops anything more than 60 s
  from its clock or not newer than the last accepted request for that token (silent, counted as `dropped_replay`). The
  app sends strictly increasing times. Cost: a PC whose clock is more than a minute off gets no answer; the app's
  "no reply" text says to check the clock. A nonce cache was the alternative; time + monotonic counter needs no memory.
- **Signed replies.** Replies end with the same 16-byte HMAC tag, so a forged reply can't fake a ping or probe result.
  The request nonce now comes from std's OS-seeded `RandomState` (it only has to tell our own requests apart).
- **Reflection:** "rate limited" is sent at most once a second per token; replays and forged frames get nothing.
- **Probes:** one in flight per token, 32 at once per relay (semaphore); `Status::Unavailable` when the relay can't open
  a ping socket, so the app no longer blames the game server. A malformed result body is "badRequest", not "ok".
- **Route Lab probes the traced target** (the resolved server the user analysed, "auto" resolved the same way), not
  the last hop that answered; errors show a note instead of an unhandled rejection.
- **Community lists:** relay and DNS addresses must be public (RFC 6890 table shared in wording with the relay);
  names need a dot and a non-numeric top-level label, and `localhost`/`.local`/`.internal`/`.lan`/`.home`/`.arpa` are
  refused; bidi and invisible characters refused in names; stricter contact; `version` ≥ 1; strict hex. A cached
  download below the bundled version (the app was updated) is dropped quietly instead of warning about a rollback.
  A bad signature is retried once after 5 s (GitHub's cache can serve list and signature from different commits) and
  then explained as "maybe mid-update, or tampered". Cache files are written through a temp file and rename.
- **Signing:** `.gitattributes` marks the list and signature `-text`; `sign-list sign` refuses CRLF files and warns
  when the key isn't one of the built-in keys; keygen writes 0600 on Unix.
- **Community Servers wording:** badges say "Signature OK" only for a downloaded, verified list, otherwise "Bundled
  with the app" or "Added by you"; Test is disabled with a reason for relays without a client ID and token.
- **Left as is (noted):** the rollback floor is a plain file a local user can delete (a local attacker can already
  replace the app); 192.88.99.0/24 (deprecated 6to4 relay anycast) is not refused, it is public unicast space today.

## 2026-12-07 — D-v3-28: Translations, diagnostics and privacy (Step 16)
- **Every UI string in resource files.** `tools/i18n/extract.mjs` (TypeScript AST) moved 1,256 strings from pages, shell,
  components and the design system into `src/i18n/ui/en-US/<file>.json`, replacing them with `tr("ui.<file>.<key>")`.
  `tr` is the module-level i18next `t`, so constants and helpers translate too. `--check` fails CI when new hard-coded
  text appears.
- **Strings travel with their code.** Each file imports a generated `i18n/ui/<file>.ts` that registers its strings, so a
  lazy page's text loads with that page. One en.json would have put 72 KB into the startup chunk (672 KB > 620 KB).
- **Budgets:** startup chunk gzip 200 → 204 KB (keys in Home and the shell), all JS 950 → 1,100 KB (each string now
  also has a key; lazy chunks only). Raw startup chunk stays under 620 KB.
- **Pseudo-locale** `pseudo`: accented, +30% `~`, wrapped in `[ ]`; chosen in Settings → Language; the page reloads so
  module-level text is rebuilt.
- **Scope of translation in v0.3.** All app UI text (pages, shell, components, design system, lib and store messages)
  is in resource files. Catalog data (Tweak Cards, `data/*.json`, the community list), messages written by the Core
  and session reports built in Rust stay English in v0.3; the pseudo-locale test treats them as data. Its sweep checks
  the first view of every page, not every tab or dialog. See `docs/TRANSLATING.md`.
- **Telemetry switch removed.** v0.2 showed "share anonymous usage statistics" that did nothing; there is no server,
  so 0.3 removes it and says so (Settings → Privacy, First run, PRIVACY.md) instead of keeping a switch with no effect.
- **Privacy list from one source.** `src/lib/privacy.ts` lists every network request; Settings → Privacy renders it,
  a test checks PRIVACY.md names each one, and every optional automatic request is off by default. The idle ping to
  1.1.1.1 (Home without a game) became optional (`idlePing`, off): it is automatic traffic the user didn't start.
- **Crash reports stay local.** A panic hook writes a redacted text file to `%LOCALAPPDATA%\OTX.GNG\crash` (newest 5)
  only when "Save crash reports" is on (off by default). Nothing is uploaded; the diagnostics export includes the last
  one.
- **Diagnostics export is previewed.** Built in the UI from data the app already shows plus the Core log tail
  (read-only `GetLogTail`, ≤ 500 lines, redacted by the Core); every file is visible before saving; user/PC names,
  profile paths and secrets are always removed, public IPs by default. Stored (uncompressed) ZIP: no new dependency.
- **Backups never contain relay tokens**, and a restore runs every profile and result through the same checks as an
  import (no Realtime priority, no HUD turned on, no protected processes, known result fields only).
- **Budget follow-up:** after moving lib/store strings, the startup chunk is 625 KB raw / 206 KB gzip; budgets 632 KB /
  208 KB, all JS 1,150 KB.

## 2026-12-08 — D-v3-29: Step 16 independent review (2.10)
No blockers; 9 should-fix findings and 3 nits, all fixed:
- **Crash-report switch holds from the start:** stored as a marker file read before the panic hook is installed; the
  UI also sends it at start (App.tsx). The last crash goes into an export only while the switch is on. File names
  carry nanoseconds; Rust-side redaction covers `/`, the doubled `\` of Debug output, UNC paths and the user name.
- **Privacy list completed:** session-recording ping (with the window hidden too), the provider-router search
  (short-TTL echoes toward 1.1.1.1 that stop at routers on the way), the Startup tab's Bing search, and an honest
  "Update check: nothing is sent in this build". PRIVACY.md matches.
- **Diagnostics:** "saved to your Downloads folder" (no picker in 0.3), never over an older export, 32 MB checked
  before sending; redaction adds SIDs, UNC/driveless profile paths, spaced names at the end of a text and addresses
  followed by a full stop. The Core's `GetLogTail` reads at most the last 512 KB, caps lines at 2,000 characters and
  the reply at 256 KB, so a huge log can't drop the pipe connection.
- **Translations:** the extractor now scans `backend/` (mock data excluded as data), `value=` sentences, `heldBack`,
  `logActivity(…)`, sentence constants, `new Error` in pages and arrays returned from helpers; plurals use i18next
  `_one`/`_other`; English fragments inside placeholders became whole sentences; the cited `{{v}}` placeholders got
  names. Remaining `{{v}}`-style names are noted for translators in TRANSLATING.md.
- **Restore checks:** fixed words for every choice setting, ranges matching the controls (UI scale 1–2, sessions
  5–1,000, …), game marks and close rules checked field by field, prototype-free maps, notes for relays that can't
  come back and for privacy switches a backup turns on.
- **Modal focus** no longer jumps when state changes inside a dialog (`onClose` kept in a ref).
- **Pseudo-locale** offered only in development builds; the diagnostics `<pre>` is labelled by its file button.
- Budgets unchanged: startup chunk 630.7 KB raw / 207.7 KB gzip (limits 632 / 208).

## 2026-12-08 — D-v3-30: Installer, CI and release pipeline (Step 17)
- **Uninstall policy in NSIS.** Tauri's hooks can't add a checkbox page, so the uninstaller asks one Yes/No
  question listing the kept repairs and startup choices (`otx-core kept`, at most 8 lines (D-v3-31); default **No** =
  keep them); tweaks and session changes are always undone (`revert-all`). Then `otx-core cleanup` removes every
  OTX.GNG firewall rule and QoS policy even without a journal entry, the service is removed, and data follows
  Tauri's "Delete the application data" checkbox (D-v3-31; first a second question). A silent uninstall keeps repairs,
  choices and data. OTX.GNG creates no scheduled tasks, so there are none to remove; the CI job checks that.
- **Upgrade detection**: superseded by D-v3-31 (the `/UPDATE` assumption was wrong).
- **Core idle CPU** is measured inside the installer job (the real installed service, 60 s after 20 s of
  settling, budget 0.5 % of one core) rather than in a separate job that would install the service twice.
- **Pinned toolchain 1.99.0** (`rust-toolchain.toml`). On a PC with only `stable` installed, set
  `RUSTUP_TOOLCHAIN=stable` for local work instead of downloading the pinned one.
- **Every action pinned to a commit SHA** (looked up 2026-12-07/08; Dependabot keeps them current); the old
  `dtolnay/rust-toolchain` action is replaced by `rustup toolchain install` reading the toolchain file.
- **Supply chain:** cargo-deny (advisories, GPL-compatible licences, bans incl. packet-interception crates,
  crates.io only), cargo-audit, `npm audit --omit=dev --audit-level=high`, licence reports for Rust and npm
  as an artifact.
- **Fuzz smoke** without nightly Rust: deterministic random and mutated inputs (200,000 per decoder in CI)
  against the pipe frame decoder, the relay's control frames and the community-list parser/verifier.
- **Release:** build → SignPath (app + Core) → bundle → SignPath (installer) → updater signature → SBOMs
  (cargo-cyclonedx, cyclonedx-npm 7.0.1) → SHA256SUMS → provenance → **draft** release. Unsigned builds get a
  warning, and a draft of an unsigned build needs the maintainer's `allow_unsigned` input. A dry run keeps
  every artifact on the run and creates nothing else.
- **In-app updater not wired yet:** `tauri-plugin-updater` isn't in the offline cache, and downloads need
  Thinuda's OK (NEEDS_YOU #11); it also needs the public key (#3). The pipeline already makes `latest.json`.
  Until then the update button honestly says nothing is sent.
- **Version info on otx-core.exe** through `tauri-winres` (already a Tauri dependency): product name
  "OTX.GNG", the workspace version, "OTX.GNG Core service".
- **Windows Sandbox** file `tools/sandbox/otx-installer.wsb` maps the built installer read-only.

## 2026-12-08 — D-v3-31: Step 17 review fixes
- **Firewall sweep.** The rule enumerator returns VT_DISPATCH items and windows-rs only converts VT_UNKNOWN to
  `IUnknown`, so the sweep found nothing. It now goes through `IDispatch` (IUnknown kept as a fallback), names are
  de-duplicated, and a read-only test checks that the enumerator returns this PC's rules.
- **Upgrade detection** (read from Tauri 2.12's NSIS template): the updater's `/UPDATE` never runs the old
  uninstaller, a silent install over an old version never runs it either, and an interactive upgrade runs it *in
  place* (`uninstall.exe _?=<dir>`), while a normal uninstall copies itself to %TEMP%. So "in place"
  (`$EXEDIR == $INSTDIR`) or `/UPDATE` means upgrade: only stop the Core. The CI round trip now runs that exact
  in-place call and checks that the service registration, an active firewall rule and the data survive, then
  reinstalls. Upgrading from the unreleased v0.2.0 still runs v0.2's own uninstaller (manual check I2 notes it).
- **Order against the app check.** Tauri checks that the app is closed after PREUNINSTALL, and a cancel aborts
  there. PREUNINSTALL now only stops the Core and copies `otx-core.exe` to `$PLUGINSDIR`; questions, `revert-all`,
  `cleanup` and the service removal run in POSTUNINSTALL from that copy. A cancel leaves every change in place.
- **One data control.** The separate keep-data question is gone: OTX.GNG's data follows Tauri's "Delete the
  application data" checkbox (unticked by default and in silent mode), so users aren't asked twice. Folders are
  resolved for the signed-in user (`SetShellVarContext current`).
- **`otx-core kept`** is read-only (no data folder created or re-secured) and lists at most 8 lines of 60
  characters, below NSIS's 1024-character string limit.
- **Release workflow.** The build job has a read-only token, `persist-credentials: false` and no caches; a
  separate `draft` job (the only one with `contents: write`) downloads the artifacts and runs
  `gh release create --draft --target <built commit>`. Non-dry-run releases must come from a tag; ref names reach
  scripts only through `env`. (`gh run download` of the same run's artifact is unverified until the dry run.)
- **npm licence scripts** read each package's own copy (`npm ls --long` `path`) and tolerate `npm ls` exit codes.
- Not changed: two rules with the same name are listed once; LOCALAPPDATA under over-the-shoulder elevation is the
  admin's profile, same as Tauri's own data removal (accepted). SignPath's wording for the policy page is to be
  confirmed when the application is made (NEEDS_YOU #2).

## 2026-12-08 — D-v3-32: Step 18 review and final security / anti-cheat review (Step 19)
- **Process actions are limited to what the client could do itself.** The Core (SYSTEM) used to open any
  non-protected, non-session-0 process for the app. Now every request runs with a client scope (session, user
  SID, integrity level, all from the kernel), and `process::open` — the single place the Core opens a process —
  refuses another session, another user or a higher integrity level (fails closed if the token can't be read).
  The Core's own reverts run outside a scope. Unit test plus a real-token test.
- **Residual risk reworded** in SECURITY.md: any program running as the user can drive the allow-list (by
  starting and scripting the genuine app); the limits are the allow-list itself and the rule above. Release
  builds drop `WEBVIEW2_*` environment variables before the webview starts.
- **Data folder created already protected** (`CreateDirectoryW` with the protected DACL, no inherit window),
  and links, junctions and items with a (readable) untrusted owner inside it are removed before logs or the
  journal are opened. An unreadable owner never deletes anything. Junction test without elevation.
- **Release provenance in its own job** (the only job with `id-token: write`, nothing from npm runs there);
  the npm SBOM comes from `npm sbom` (nothing downloaded at release time).
- **Relay learns a return path only from a fresh, in-budget packet**; duplicates only refresh known paths, so a
  replayed frame from a spoofed source can't redirect replies. (Dual-path, which needed duplicates to teach a
  second path, is Not available.)
- **Undo never disables Windows Update**: a `wuauserv` undo to Disabled becomes Manual.
- **PC Checkup's DNS test** is in Settings → Privacy and PRIVACY.md.
- **Sensor bridge** chunked replies are parsed as bytes (no panic on a split character).
- **Docs (Step 18 review):** launcher statuses split into detection and Play (Steam and Xbox Works, community
  commands Experimental, EA app and itch.io Not available); repairs "nine Safe, one Moderate"; probe limit 10
  per request; Safe Mode needs a Windows restart; WebView2 bootstrapper listed in PRIVACY.md; tweak-proposal
  template mirrors the Tweak Card enums; bug template uses the real button name; CC BY 4.0 licence linked in
  the app and README; CoC names a reporting route.
- **THIRD_PARTY_NOTICES.md now carries the licence texts** (deduplicated, 187 texts; packages without a file
  listed by SPDX id), skips proc-macro crates, and is installed with the app together with LICENSE
  (`bundle.resources`). Generators fail on a broken `node_modules` and handle paths with spaces.
- **Accepted:** the uninstaller runs its copy of `otx-core.exe` from `$PLUGINSDIR` (the elevated user's temp),
  the same exposure NSIS's own plugin DLLs have; `GetCheckupFacts { deep }` is bounded by one request at a time
  per connection and 8 connections; link anchors aren't checked.

## 2026-12-08 — D-v3-33: in-app updater

Thinuda OK'd the download (NEEDS_YOU #11). Choices:

- **Rust only.** The app calls `tauri-plugin-updater` from three commands of its own (`update_status`,
  `update_check`, `update_install`); the webview gets no updater permission, so the UI can't change the
  endpoint or install something it wasn't offered. The npm package was not needed and is not installed.
- **Channels fixed in code.** Stable reads `latest.json` from GitHub's newest non-pre release; beta reads
  `updates/beta.json` on `main`, which the maintainer points at the newest release (avoids another HTTP
  client to query the releases API). Manifests aren't trusted: the minisign signature covers the installer
  and, with `requireSignedVersion` and `signer sign --app-version`, the version, so an older signed release
  can't be announced as a newer one.
- **No key, no contact.** A build with an empty `plugins.updater.pubkey` reports Not available and makes no
  request. The key is never created by Claude Code: Thinuda generated the pair on 2026-12-08 (NEEDS_YOU #3)
  and the public half is built in; the private key and password are GitHub secrets only.
- **User in control.** Checks only on request or, with automatic checks on (off by default, listed in
  Settings → Privacy and PRIVACY.md), at most once a day a minute after the window opens (the timer lives in
  the webview, which is closed while in the tray); nothing installs without a click, and only the version
  shown; installing is refused while a game runs or a boost is active, checked again after the download; passive installer mode with `/UPDATE` keeps every change
  and all data (hooks.nsh, D-v3-31).
- **Review fixes (2.10, no blockers):** session re-checked after the download (`download` + `install`
  instead of `download_and_install`); 10-minute download timeout (the plugin sets none); a failed install
  keeps the update pending; the install names the version shown, and the channel switch is locked while a
  check runs; privacy entry is `auto` with the redirect host `release-assets.githubusercontent.com`; tray icon
  removed before the plugin exits the process; unused `date` dropped; the panel shows a pending update found
  by the automatic check. Accepted: updater error text is English, like Core messages (CURRENT_FEATURES gap
  6). Manual check U1 added: the app restarted by an in-app update isn't elevated.

