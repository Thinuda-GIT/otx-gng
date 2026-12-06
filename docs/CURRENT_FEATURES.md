# OTX.GNG v0.2.0: what the app already does

**OTX.GNG — Built and performed by Thinuda.** A free Windows 10/11 game booster. This is the
baseline for the next version: everything below exists today (commit `459e7f0`).

Status labels: **Works** = built and tested on a real PC · **Experimental** = built, but the effect
is not guaranteed on every PC · **Not available** = shown in the app but needs something not built yet.

---

## 1. How the app is put together

| Part | What it is |
|---|---|
| **Desktop app** | Tauri 2 window (React + TypeScript), frameless glass UI, about 2.5 MB installer |
| **OTX.GNG Core** | A Windows background service (runs as SYSTEM) that makes every system change. Starts with Windows, restarts itself after a crash |
| **Secure connection** | The app talks to the Core over a private pipe. The Core only accepts the installed OTX.GNG app, checked by Windows itself (even an administrator PowerShell is refused) |
| **Change journal** | Every change is written down *before* it is made, with how to undo it. If the PC crashes, temporary changes are undone at the next start |
| **Installer** | NSIS installer: installs the app + Core service; upgrade keeps your changes; uninstall undoes every change and removes the service |
| **OTX Relay** | A separate small server program (with Docker file) that anyone can host for others |
| **Tray mode** | Closing the window keeps OTX.GNG in the tray using about 5 MB; game detection and auto Game Mode keep running |

**Safety rules built in:** never touches game files or game memory, never uses Realtime priority,
never turns off Defender, firewall, UAC, Memory Integrity, Secure Boot or Windows Update. Creates a
Windows restore point before the first change. **Dry run** mode shows what would change without changing anything.

---

## 2. Look and feel

- **Liquid Glass** design: blurred glass panels, light edges, pointer-following shine.
- **Gaming style:** Orbitron esports font, neon gradient titles, `OTX.GNG // SYS://PAGE // THINUDA`
  page headers, HUD corner brackets, neon grid floor with scanlines and a scan sweep, HUD rings around the Boost button.
- **Branding:** "Thinuda presents" splash, "Built by Thinuda" under the logo, a *Thinuda · Creator*
  player card in the sidebar, branding in installer, About and tray tooltip.
- **Collapsible sidebar**, floating top bar, **command palette** (Ctrl+K), notifications bell with recent activity.
- **Glass quality:** Auto / Full / Lite / Off. Auto lowers effects on weak GPUs, on battery saver and
  while a game runs. All animation pauses during a game.
- **Accessibility:** Reduce motion, Reduce transparency, accent colour choice (green, cyan, violet, red, amber).
- **First-run setup wizard:** welcome, your PC (detected hardware), safety (what it may and never changes), your choices.
- **Language:** English only (the shell and Settings are ready for translation; page text is not yet).

---

## 3. Pages

### Home — **Works**
- **One-click BOOST** with a game picker (or "No game: general tune-up"). Steps shown live:
  snapshot → free memory → prioritise the game → calm background apps → high-performance power plan → watchdog.
  Shows MB freed (measured). Says **DRY RUN** when Dry run is on.
- **Auto-revert:** a game boost reverts when the game closes; a no-game boost reverts when you end it or close OTX.GNG.
- **PC Health Score (0–100)** from measured factors: memory pressure, background CPU, background GPU,
  disk activity, network quality, power plan, startup load, each with an explanation.
- **Active game** card with a live HUD (FPS, 1% low, CPU, GPU, RAM, ping, jitter, loss) when a game runs.
- **Quick toggles:** Focus mode (network), Automatic RAM cleanups.
- **What OTX.GNG changed:** full list of current changes, undo one or **Revert everything**.
- **Recent activity** log.

### PC Boost — **Works**
Three tabs:

**System Tweaks**: 20 tweaks, each with risk (Safe / Moderate / Advanced), evidence
(Documented / Community-reported / Experimental), an explanation, and verified undo.
Presets: Default (undo only what OTX.GNG changed), High performance, Custom. **Dry run** switch.

| Can be switched on | Risk | Evidence |
|---|---|---|
| Windows Game Mode | Safe | Documented |
| Background game capture off (Game DVR) | Safe | Documented |
| Foreground priority boost | Safe | Community |
| Skip file last-access updates | Safe | Documented |
| Network adapter power saving off | Safe | Documented |
| Mouse acceleration off | Safe | Documented |
| Faster key repeat | Safe | Documented |
| Hardware-accelerated GPU scheduling | Moderate | Community |
| Keep all CPU cores awake (core unpark) | Moderate | Community |
| SysMain (prefetch) off | Moderate | Community |
| Search indexing off | Moderate | Documented |
| Ultimate Performance power plan | Moderate | Documented |
| Network throttling index off | Moderate | Community |
| Faster TCP acknowledgements (Nagle) | Moderate | **Experimental** |
| Multimedia scheduler Games profile | Moderate | **Experimental** |

| Not a global switch (shown greyed, with the reason) | Where it lives instead |
|---|---|
| High-performance GPU for games | Per game, in Library profiles |
| Unreal Engine config tuner | Per game, after first launch (held back) |
| Lower priority for background apps | Part of Game Mode |
| Timer resolution | Held back until a benchmark proves a gain |
| Turn off third-party performance counters | Held back for safety |

**RAM Cleaner**: live memory gauge (used / free / total, status like "Needs cleaning"), **Clean** button.
Cleaning methods with **Smart mode** (gentle by default, stronger only under real pressure): lower memory
priority of background apps, trim working sets, purge standby list, flush modified list, system file cache.
**Routine:** clean when a game starts or is detected, when status turns "Needs cleaning", or every N hours.
**Keep your essential apps untouched** allow-list (e.g. Discord, OBS). Cleaning **history**.

**DNS Optimizer**: benchmarks DNS servers from your PC (uncached test names), shows the fastest,
switches your adapter's DNS and can go back to automatic. Add your own DNS servers.

### Usage Monitor — **Works**
- Live charts for CPU, GPU, RAM, Disk, Network; **per-core load** bars.
- **Apps grouped by executable** with CPU, GPU (3D / compute / video decode), memory, I/O, priority, category.
  Reads data without opening any process.
- **What is this process?** — built-in knowledge of about 100 common processes, signer check, startup status.
- **Why is my game slow?** — plain-language diagnosis.
- **Resource hog** flags. Actions per app: Below Normal priority, Efficiency mode, End task
  (protected system processes are refused). All undoable.
- Temperatures / clocks / fans: **Not available** (needs a sensor driver).

### Library — **Works**
- Finds installed games (read-only) from **Steam, Epic Games, Riot** and installed programs.
- Shows anti-cheat for known games.
- **Per-game profile:** CPU priority, CPU cores, I/O priority, GPU preference, clean RAM on launch,
  background apps to calm, disable fullscreen optimizations, network profile, tweak preset.
- **Play** launches the game with its profile (and cleans RAM first).

### Network Analyzer — **Works**
- **Per-app traffic** (download/upload per app, measured with Windows ETW) and **top talkers**.
- What each app's traffic is for (purpose labels).
- **Connections** table (every TCP/UDP connection, filterable).
- **Quality test:** ping, jitter, loss, plus **bufferbloat** (latency idle vs while downloading vs while uploading).
- **Diagnosis / Tune-up** suggestions from real checks.
- Country / network-owner names: show "-" (**Not available**, needs the free DB-IP database bundled).

### Traffic Shaper — **Works / Experimental**
- **Rules per app:** Block (Windows Firewall) — **Works**; Priority — **Works**;
  Upload limit (Windows Policy-based QoS) — **Experimental**; Download limit — **Not available** (needs a driver).
- **Focus mode** with templates; "only while a game runs" option. All rules tagged and removable.

### Connections (Route Lab) — **Works**
- Pick a game / region / server, measure **live quality** (ping, jitter, loss).
- **Route analysis:** traceroute, path MTU, plain-language "where is the delay" diagnosis.
- Routing a game *through* a relay: **Not available** (see Tier 2 below).

### Multi Internet — **Works**
- Every connection (Ethernet, Wi-Fi, mobile, VPN detected) measured separately.
- **Prefer an adapter** (changes Windows interface metric, undoable) and **automatic failover** when the main one fails.
- Dual-path (send over two connections at once): **Not available** (needs a relay + driver).

### Community Servers — **Partly works**
- **Add your own relay** (address + access token) and ping it — **Works**.
- **Host a relay** guide (the OTX Relay server works; Docker file included).
- Signed community DNS/relay lists: **Not available** yet (no list or signing key published).

### Benchmark Lab — **Works**
- A/B tests: baseline vs boosted, several runs per side, set seconds per run.
- Real **frame-time capture** (DXGI Present events, no injection): average FPS, 1% low, spread.
- "Within noise" is reported honestly when there is no real difference. Exportable report.

### General Settings — **Works**
- **App behaviour:** launch on startup, minimise to tray, start Game Mode automatically, alert on start,
  notifications, global restart and **restore-everything** keyboard shortcuts.
- **Optimization:** measurement accuracy (Low / Medium / High), Realtime priority explained (never used).
- **Appearance:** glass quality, accent, reduce motion / transparency, language.
- **Advanced:** hardware monitoring switch, redirection method (only Automatic and Firewall + QoS work),
  **Reset Windows network settings**.
- **Core service** status (connected, Safe Mode, Dry run, version).
- **Privacy:** no telemetry; crash reports off unless you opt in.
- **Backups:** export / import settings. **Revert everything.**
- **About:** version, licence (GPL-3.0), "Free forever".
- Updates: channel and "check for updates" shown, but **auto-update is not configured**.

---

## 4. Not built yet (known gaps)

1. Routing game traffic through a relay (needs a signed network driver such as WireGuard-NT / WinDivert).
2. Download speed limits (needs a driver).
3. Temperatures, clocks and fans (needs a sensor driver).
4. Country / network names (needs the DB-IP Lite database bundled).
5. Signed community server lists.
6. Auto-updater (needs an update-signing key).
7. Code signing (installer is unsigned, so SmartScreen warns; SignPath Foundation is free for open source).
8. Windows 10 testing (only tested on Windows 11).
9. Translations beyond English.
10. Window memory while open is ~164 MB (target 150 MB).

## 5. Tests and quality

- 123 Rust tests + 51 UI tests, type check clean, GitHub Actions CI and a release workflow.
- Tested live on Windows 11: install / upgrade / uninstall, real Boost and auto-revert, firewall rules,
  per-app traffic, frame capture, ping / traceroute / MTU, DNS.

Docs: [README](../README.md) · [Progress](../PROGRESS.md) · [User guide](USER_GUIDE.md) ·
[Security](SECURITY.md) · [Anti-cheat notes](ANTICHEAT_NOTES.md) · [Privacy](PRIVACY.md) · [Relay hosting](RELAY_HOSTING.md)
