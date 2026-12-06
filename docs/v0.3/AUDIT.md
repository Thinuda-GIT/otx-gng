# OTX.GNG v0.2.0 audit (Step 0)

Baseline commit `459e7f0` (branch `release/v0.3` starts at `2500128`). Audited 2026-12-06 on the
development PC (Windows 11 Home 26300, Ryzen 5 220, 12 logical cores, 16 GB), read-only.

## 1. Baseline quality gate

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --all -- --check` | **Fails**: 45 files differ (rustfmt never enforced; code uses long single lines) |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | **Fails**: `large_enum_variant` ×2 in `otx-protocol`; compilation stops, so other crates were not linted yet |
| Rust tests | `cargo test --workspace` | **Pass**: 123 passed, 0 failed, 5 ignored (live system tests) |
| UI type check | `npm run typecheck` (apps/desktop) | Pass |
| UI tests | `npm test` | Pass: 51 (logic 33, phase2 18) |
| UI build | `npm run build` | Pass |
| UI lint | — | **Missing**: no ESLint configured |

Rust tests per crate: protocol 54, core 25 (+3 ignored), monitor 12, net 9 (+2 ignored), sysinfo 7,
tweaks 6, relay 6, games 4. Ignored live tests: `capture_live`, `firewall_rule_round_trip`,
`traffic_live`, `live_benchmark`, `live_probes`.

## 2. Architecture map

**Processes**
- `otx-gng.exe` — Tauri 2 app (user level). WebView2 UI + Rust commands. Tray mode destroys the web view; game watcher and auto Game Mode run in Rust (`automation.rs`).
- `otx-core.exe` — Windows service `OTXGNGCore`, LocalSystem, auto start, restart on failure (5 s, 30 s). Commands: `service | console [--dev] [--safe-mode] [--dry-run] | install | uninstall | start | stop | status | revert-all`.
- `otx-relay` — standalone relay server (Linux/Windows, Dockerfile).

**Crates**

| Crate | Role |
|---|---|
| `otx-protocol` | IPC types (ts-rs → `apps/desktop/src/backend/generated`), framing (u32 LE length + JSON, ≤ 1 MiB), `PROTOCOL_VERSION = 1` |
| `otx-sysinfo` | Hardware/OS detection, power plans, adapters, anti-cheat name list |
| `otx-monitor` | `NtQuerySystemInformation` process snapshot (no handles), PDH (GPU engines, disk, standby), signer/startup details, protected policy, `process-knowledge.json` (~100) |
| `otx-tweaks` | Manifest-driven tweak engine (`manifests.json`, 20 tweaks), `Sys` trait with `WinSys` + `FakeSys` |
| `otx-net` | DNS benchmark, TCP/UDP tables, ICMP probes (ping, traceroute, path MTU), adapters, VPN detection |
| `otx-games` | Steam / Epic / Riot / installed-programs scanners, exe resolution, anti-cheat mapping |
| `otx-core` | Service: server (pipe), security, journal, process actions, boost/tweaks, RAM, DNS, session + watchdog, traffic (ETW), shaper (firewall + QoS), netif, capture (DXGI ETW), install |
| `otx-relay` | Relay protocol (HMAC tags, CIDR allow-list, token bucket, dedup) and server |
| `apps/desktop/src-tauri` | App shell: core client, boost (user-scope tweaks + ledger), games, net, quality, automation, tray, shortcuts |

**IPC** (pipe `\\.\pipe\otx-gng-core-v1`, SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12008b;;;IU)`,
`first_pipe_instance`, `reject_remote_clients(true)`, client identity from the kernel: PID → image path in the
Core's own directory, session ≠ 0).
Requests: Hello, Ping, GetStatus, GetSystemInfo, SetProcessPriority, SetEfficiencyMode, EndProcess, ListChanges,
RevertChange, RevertAll, ListTweaks, SetTweak, CleanMemory, SetDns, StartSession, EndSession, GetTraffic,
ApplyShaper, RestoreInternet, PreferAdapter, ClearAdapterPreference, StartCapture, StopCapture.
Responses: Welcome, Pong, Status, SystemInfo, Action, Changes, Tweaks, RamClean, Session, Traffic, Capture (+ Ok/Err frame).

**Tauri commands (44):** get_system_info, core_connection, set_close_to_tray, set_shortcuts, monitor_system,
monitor_processes, process_details, core_set_priority, core_set_efficiency, core_end_process, core_list_changes,
core_revert, boost::{tweaks_status, tweak_set, user_changes, user_revert, ram_clean, dns_benchmark, dns_current,
dns_set}, games::{games_scan, game_launch, games_running, game_settings, session_start, session_end, capture_start,
capture_stop}, net::{net_traffic, net_connections, shaper_apply, net_restore}, quality::{net_probe, net_traceroute,
net_mtu, net_adapters, net_vpn, net_prefer, relay_ping}, automation::{set_automation, running_game}.

**Data files:** `crates/otx-tweaks/data/manifests.json`, `crates/otx-monitor/data/process-knowledge.json`.
Anti-cheat names are a Rust constant (`otx-sysinfo::logic::ANTI_CHEATS`). No JSON Schemas.

**Journal:** `%ProgramData%\OTX.GNG\journal.json`, a JSON array of `{id, createdUnix, title, detail, temporary,
revert}`; `revert` is `RevertOp` (Marker, ProcessPriority, ProcessEfficiency, MemoryPriority, Tweak, Dns,
FirewallRule, QosPolicy, InterfaceMetric). Atomic replace (temp + rename). **No schema version, no checksum.**
`temporary` entries are reverted by `recover()` at Core start. User-scope tweaks use a separate ledger at
`%LOCALAPPDATA%\OTX.GNG\user-tweaks.json` (app side).

**Installer:** Tauri NSIS, per-machine, `externalBin` Core sidecar, hooks (`windows/hooks.nsh`):
pre-install `stop`; post-install `uninstall` + `install` (service re-registered, started); pre-uninstall
`revert-all` + `uninstall` (or only `stop` with `/UPDATE`). Verified on this PC on 2026-11-17: upgrade, uninstall
(registry restored), fresh install. `%ProgramData%\OTX.GNG` (logs) remains after uninstall.

**CI:** `ci.yml` (windows-latest: Rust tests, generated-types drift, sysinfo example; UI typecheck/test/build/npm
audit; shell compile) and `release.yml` (tag `v*`: build, SHA256SUMS, draft release). Actions pinned by tag, not SHA.
No fmt/clippy/deny/audit/fuzz/e2e jobs; single runner image.

## 3. Feature map (CURRENT_FEATURES.md → code → tests)

| Feature (v0.2.0) | Code | Tests |
|---|---|---|
| Desktop app, frameless glass window | `apps/desktop/src-tauri/src/lib.rs`, `tauri.conf.json`, `src/App.tsx` | UI build; manual |
| Core service, restart on crash | `otx-core/src/main.rs` (service), `install.rs` | Manual (installed 2026-11-17) |
| Secure connection (only the installed app) | `otx-core/src/security.rs` (`client_allowed`, `identify_process`), `server.rs`; app `core_client.rs` (server image check) | `security::client_policy`, `sddl_strings_parse`, `identifies_own_process`; server pipe tests (handshake, allow-list, version, non-dev rejection, oversized frames) |
| Change journal + crash recovery | `otx-core/src/journal.rs`, `state.rs` | journal tests (3, incl. `failed_reverts_are_kept_for_retry`) |
| Installer (install / upgrade / uninstall reverts) | `windows/hooks.nsh`, `install.rs`, `main.rs revert-all` | Manual only |
| OTX Relay | `crates/otx-relay` | relay tests (6) |
| Tray mode, ~5 MB | `src-tauri/src/lib.rs` (`show_main`, close handler), `automation.rs` | Manual measurement (PROGRESS.md v0.2) |
| Safety rules (no game files/memory, no Realtime, no security changes) | `PriorityLevel` has no Realtime (`otx-protocol`); `otx-monitor/src/policy.rs` protected list; tweaks catalogue | protocol tests; policy tests (3) |
| Restore point before first change | `otx-core/src/boost.rs` (`last-restore-point`) | None (manual) |
| Dry run | `dry_run` field on every mutating request; `CoreState.dry_run`; UI `settings.dryRun` | `dry_run_session_changes_nothing`; ram/process tests |
| Liquid Glass + gaming style + branding | `src/styles/*.css`, `design-system/*`, `shell/*` | None (visual, manual) |
| Collapsible sidebar, top bar, command palette, notifications | `shell/Sidebar.tsx`, `TopBar.tsx`, `CommandPalette.tsx`, `store/ui.ts` | logic tests (palette search) |
| Glass quality Auto/Full/Lite/Off, auto-degrade | `lib/glassQuality.ts`, `App.tsx` | logic tests (`effectiveGlass`) |
| Reduce motion/transparency, accent | `store/settings.ts`, `App.tsx`, `tokens.css` | logic tests (settings sanitize) |
| First-run wizard | `shell/FirstRun.tsx` | None |
| English only (partial i18n) | `i18n/en.json` | None |
| Home: BOOST with steps + DRY RUN | `pages/Home.tsx`, `backend/gameMode.ts`, `otx-core/src/session.rs` | session tests (3) |
| Auto-revert (game exit; app exit for no-game) | `session.rs` `spawn_watchdog` | `session_on_a_throwaway_game_reverts_when_it_exits`, `no_game_session_reverts_when_the_owner_app_exits` |
| PC Health Score | `lib/healthScore.ts` | logic tests |
| Active game card + HUD | `pages/Home.tsx`, `hooks/useGameWatcher` | None |
| Quick toggles (Focus, auto RAM) | `pages/Home.tsx`, `store/shaper.ts`, `lib/useRamRoutine` | None |
| What OTX changed / Revert everything | `Home.tsx`, `actions.rs` (`list_changes`, `revert`), `boost.rs` app ledger | journal tests |
| Recent activity | `store/ui.ts` | None |
| System Tweaks (20, risk/evidence, presets, Dry run) | `otx-tweaks` (engine, win, manifests), `otx-core/src/boost.rs`, app `boost.rs`, `pages/PcBoost.tsx`, `backend/mockData.ts` (labels) | tweaks tests (6, FakeSys round trips) |
| Greyed tweaks with reasons | `manifests.json` `unsupported` | tweaks tests |
| RAM Cleaner (gauge, methods, Smart, routine, allow-list, history) | `otx-core/src/ram.rs`, `boost::clean_memory`, `PcBoost.tsx`, `useRamRoutine` | ram tests (3) |
| DNS Optimizer | `otx-net/src/dns.rs`, `otx-core/src/dns.rs`, `boost::set_dns` | dns tests (net 3, core 2) |
| Usage Monitor (charts, per-core, apps by exe, GPU types) | `otx-monitor` (nt, pdh, gpu), `pages/UsageMonitor.tsx` | monitor tests (12) |
| What is this process? / signer / startup | `otx-monitor/src/details.rs`, `process-knowledge.json` | details test |
| Why is my game slow? | `lib/analyzer.ts` | logic tests (analyzer: GPU/CPU-bound, memory, network, thermals, min samples) |
| Resource hog flags; per-app actions | `UsageMonitor.tsx`, `actions.rs`, `process.rs` | process tests (3) |
| Library: Steam/Epic/Riot/installed | `otx-games` | games tests (4) |
| Anti-cheat per game | `otx-games::anti_cheat_for` | games tests |
| Per-game profiles; Play | `pages/Library.tsx`, `store/profiles.ts`, app `games.rs` | logic tests (profile → session profile) |
| Per-app traffic (ETW), top talkers, purpose | `otx-core/src/traffic.rs`, `backend/netPurpose.ts` | traffic tests (2, 1 live ignored), phase2 |
| Connections table | `otx-net/src/conn.rs` | conn tests (2) |
| Quality test + bufferbloat | app `quality.rs`, `NetworkAnalyzer.tsx` (Cloudflare speed endpoints) | probe tests (4) |
| Diagnosis / Tune-up | `backend/tauri.ts` (`networkFindings`) | phase2 tests |
| Traffic Shaper (Block / Priority / Upload limit / Focus) | `otx-core/src/shaper.rs`, `TrafficShaper.tsx`, `store/shaper.ts` | shaper tests (2, 1 live ignored) |
| Download limit — Not available | UI label | — |
| Route Lab (live quality, traceroute, MTU, diagnosis) | `otx-net/src/probe.rs`, `Connections.tsx` | probe tests |
| Multi Internet (per adapter, prefer, failover) | `otx-core/src/netif.rs`, `hooks/useFailover`, `MultiInternet.tsx` | netif test |
| Community Servers (own relay + ping, host guide) | `CommunityServers.tsx`, `quality::relay_ping`, `docs/RELAY_HOSTING.md` | relay tests |
| Benchmark Lab (A/B, DXGI frame capture, within noise) | `otx-core/src/capture.rs`, `BenchmarkLab.tsx`, `lib/stats` in `logic` | capture tests (2, 1 live ignored), logic tests |
| General Settings (all sections) | `pages/Settings.tsx`, `store/settings.ts`, `useDesktopIntegration` | logic tests (sanitize/import) |
| Export / import settings | `Settings.tsx` | logic tests |
| No telemetry; opt-in crash reports | `docs/PRIVACY.md`; no network client besides listed features | Manual |

Coverage: every bullet of `CURRENT_FEATURES.md` maps to code above. Gaps in automated tests are listed as findings.

## 4. Findings

| # | Area | Severity | Finding | Fixed in |
|---|---|---|---|---|
| F1 | Quality | High | Repo fails `cargo fmt --check` (45 files) and `clippy -D warnings` | Step 1 (first commit) |
| F2 | Security | High | Core keeps all LocalSystem privileges (incl. `SeDebugPrivilege`); no privilege drop | Step 1.6 |
| F3 | Security | Medium | IPC messages lack `deny_unknown_fields`; no rate limits; handshake has no capability negotiation | Step 1.7 |
| F4 | Anti-cheat | Medium | No single `ProcessAccess` wrapper: `OpenProcess` in `process.rs`, `security.rs`, app `core_client.rs`; `RIGHTS_SET` requests `PROCESS_QUERY_INFORMATION` (limited query suffices). No forbidden rights are used anywhere | Step 1.8 |
| F5 | Anti-cheat | Medium | Protected/anti-cheat matching is by process name only, not image path + signer; anti-cheat list is a code constant | Step 1.9 |
| F6 | Reliability | Medium | Journal has no schema version or checksum; no scopes beyond `temporary` | Step 1.3 |
| F7 | Reliability | Medium | Session changes are not reverted on sign-out, PRESHUTDOWN or resume (only on Core start) | Step 1.5 |
| F8 | Security | Low | App launches `explorer.exe` by bare name (search-path) for launcher URIs | Step 10 (absolute System32 path) |
| F9 | Security | Low | `%ProgramData%\OTX.GNG` grants Users read (`0x1200a9;;;BU`); UI does not read it directly → can be tightened | Step 1.6 |
| F10 | Honesty | Medium | DNS card lacks "does not change in-game ping"; Nagle and network-throttling labels need "TCP only / multimedia" wording; RAM routine "every N hours" is on-able without warning | Steps 8, 11 |
| F11 | Honesty | Medium | RAM Smart mode can clean when memory is healthy (status from a 25% threshold, not commit charge) | Step 8.2 |
| F12 | UX | Medium | "Redirection method" offers WireGuard and Packet redirect choices that do nothing | Step 16 (label Not available) |
| F13 | UX | Low | Updates channel / "check for updates" shown but updater not configured | Step 17 |
| F14 | Perf | Low | Window-open memory 164 MB (budget 150 MB) | Step 2 |
| F15 | i18n | Low | Page copy is inline English | Step 16 |
| F16 | Accessibility | Medium | No automated accessibility checks; charts have no text summaries | Step 3 |
| F17 | Tests | Medium | No UI component/page tests, no Playwright, no e2e of installer in CI, no fuzzing | Steps 3, 17 |
| F18 | CI | Medium | Actions pinned by tag, single runner, no fmt/clippy/deny/audit, no `rust-toolchain.toml` | Step 17 |
| F19 | Docs | Low | `PROGRESS.md` (v0.2) and README "Run the Phase 1 preview" section out of date | Step 18 |
| F20 | Data | Low | `%ProgramData%\OTX.GNG` logs left after uninstall | Step 17 |
| F21 | Reliability | Low | Standalone RAM clean journals "low memory priority" as temporary; it stays until Core restart or manual revert, and entries pile up with routine cleans | Step 8.2 |
| F22 | Security | Low | Riot launch splits stored args on whitespace from launcher data (validated exe path, but args unchecked) | Step 10 |

## 5. Dependency and licence inventory

- Rust: 547 crates in `Cargo.lock`. Licences checked in v0.2 as GPL-compatible (MIT, Apache-2.0, BSD, ISC,
  Unicode, Zlib, MPL-2.0). Step 17 adds `cargo-deny` with an explicit allow-list.
- npm: 14 runtime dependencies (React 19, Motion, Zustand, TanStack Virtual, i18next, lucide-react, Tauri API and
  plugins, @fontsource Inter / Rajdhani / Orbitron / JetBrains Mono — fonts OFL-1.1), 10 dev dependencies.
- Bundled data: none from third parties yet (DB-IP Lite arrives in Step 11, CC BY 4.0, attribution required).
- See `THIRD_PARTY_LICENSES.md`; Step 18 generates `THIRD_PARTY_NOTICES`.
