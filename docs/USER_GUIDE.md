# OTX.GNG user guide

**OTX.GNG — Built and performed by Thinuda.** A free, honest game booster for Windows 10 and 11.

OTX.GNG can't add speed your hardware doesn't have. It removes waste (background load, wrong
settings, leftovers from "FPS packs"), finds what is actually limiting your game, and tells you
plainly when something makes no difference. Every change is explained first, written down with
its undo, and can be reverted.

## Install

1. Download `OTX.GNG_<version>_x64-setup.exe` from the project's GitHub Releases page and check its
   SHA-256 against `SHA256SUMS` from the same release (`Get-FileHash .\OTX.GNG_*_x64-setup.exe`).
2. Until the project's SignPath application is approved, the installer is not code-signed, so
   Windows SmartScreen shows "Windows protected your PC". Select **More info → Run anyway** only
   if the checksum matches. Even signed builds can show this warning for a while: SmartScreen
   trusts new files gradually.
3. The installer adds the **OTX.GNG Core** service (it applies and reverts every change) and the
   WebView2 runtime if your PC lacks it (the installer then downloads it from Microsoft; this is
   the only download the installer makes). The app itself runs as you, not as an administrator.

**Updating:** Settings → Updates → **Check for updates**, then **Install** (or turn on
**Check automatically**: at most once a day, a minute after the window opens). The app installs only installers signed by OTX.GNG,
never while a game runs, and restarts afterwards; Windows asks for administrator approval. If
Updates says **Not available**, install the new version over the old one by hand. Either way your
settings, game profiles, sessions and the change journal are kept; your current tweaks stay as they
are. The **Beta** channel also offers test releases.

**Uninstalling** (Settings → Apps → OTX.GNG):

- Every OTX.GNG tweak and temporary change is undone, and every OTX.GNG firewall rule and QoS
  policy is removed.
- **Repairs** (Windows defaults restored by PC Checkup) and **your own choices** (startup apps you
  turned off) are kept unless you answer **Yes** to "Undo these too?".
- Your sessions, settings and logs are kept for a later reinstall unless you tick **Delete the
  application data** on the uninstaller's first page.
- Close OTX.GNG first, or let the uninstaller close it; nothing is undone if you cancel there.
- Upgrading (running a newer installer) keeps every change and all your data.
- A silent uninstall (`uninstall.exe /S`) undoes tweaks and keeps repairs, choices and data.

## First run

A short setup shows your hardware, what OTX.GNG may change and what it never touches, runs a
quick read-only check, and asks a few questions: start with Windows (off), which preset PC Boost
should offer (nothing is applied by choosing), and whether Home may ping 1.1.1.1 when no game
runs (off). There is no telemetry switch because there is no telemetry.

## Pages

### Play

- **Home** — the command center. **Boost** runs Game Mode for the game that's running (or a
  general tune-up), step by step, with what each step did. Below it: PC Health Score from measured
  values, the active game card with live numbers and the current bottleneck, your last session,
  PC Checkup findings, and **What OTX.GNG changed** with Revert and **Revert everything**.
- **Library** — games from Steam, Epic Games, Riot, GOG Galaxy, EA app, Ubisoft Connect,
  Battle.net, Xbox / Microsoft Store, Rockstar and Amazon Games, plus games you add by hand.
  Art comes from your launchers' own files (nothing is downloaded). Each game has a **profile**
  (CPU priority up to High, I/O priority, GPU preference, fullscreen optimizations, apps to close
  during play, Mini HUD, network profile), created from templates and exportable. **Play** starts
  the game through its launcher; Game Mode follows the profile and reverts when the game closes,
  even with OTX.GNG's window closed. See [LAUNCHERS.md](LAUNCHERS.md).
- **Sessions** — a match report for every game you play (when recording is on): FPS, 1% and 0.1%
  lows, frame-time chart, stutters with what happened around each one (disk reads, memory, CPU,
  network), the bottleneck, and export to HTML, JSON or CSV. Sessions stay on your PC.

### Optimize

- **PC Checkup** — finds real problems: wrong refresh rate, a monitor plugged into the
  motherboard instead of the graphics card, RAM below its rated speed, a game on the integrated
  GPU, harmful leftovers from "FPS packs", DNS problems, high interrupt latency, and anti-cheat
  readiness. Each finding says how sure it is; safe repairs are one click and undoable (a refresh
  rate change asks you to keep it within 15 seconds).
- **PC Boost** — five tabs:
  - **System tweaks** as **Tweak Cards**: what it changes, the risk, the evidence (Documented,
    Community, Experimental), when not to use it, and your own Benchmark Lab result. Presets,
    including **Only what works** (tweaks that helped on *this* PC). Dry run shows exact values.
  - **RAM** — cleans memory only under real pressure (Smart mode), never the running game.
  - **DNS** — benchmarks resolvers from your PC and switches only if you choose.
  - **Startup** — turn apps off at startup like Task Manager (anti-cheat and security items are
    view-only).
  - **Background** — apps to close during play, apps never to touch, Windows services to pause
    while you play (a short, curated list; off by default).
- **Benchmark Lab** — A/B tests on your PC with a warm-up, interleaved runs (A B B A), FPS,
  1% and 0.1% lows and stutters. The verdict is **Helped on this PC**, **No measurable difference**
  or **Worse on this PC**, with the statistics behind it. Results appear on the Tweak Card and
  are re-tested after a GPU driver or Windows update.

### Monitor

- **Usage Monitor** — CPU, GPU, memory, disk and network per app; per-core load; GPU temperature,
  clocks, fan and power where your driver reports them; CPU clocks and throttling; CPU temperature
  only through an optional sensor bridge (Settings). "What is this process?" with the file's
  signature, "Look up online", lower priority, efficiency mode or end task (protected processes
  are never touched). The bottleneck analyzer runs live while a game is in front.
- **Network Analyzer** — per-app traffic, connections with network names (after you download
  the free DB-IP database in Settings), the Quality Test, the **Bufferbloat Wizard** (how to turn
  on SQM in your router), **Wi-Fi Doctor** (band, signal, channel congestion from Windows' own
  list; no scan) and background downloads you can pause during play.

### Network tools

- **Traffic Shaper** — Focus mode blocks or limits listed apps with Windows Firewall and
  Policy-based QoS (upload limits are Experimental; download limits are Not available without a
  driver). Games, launchers, voice chat and system apps are refused. **Restore normal internet**
  removes every rule (also from the tray and its hotkey).
- **Connections** — Route Lab: route analysis to a game server with plain-language "where the
  delay is", live ping, and "Would a relay help?" using a relay you added. Routing a game through
  a relay is Not available (it needs a driver).
- **Multi Internet** — the health of each connection, prefer one, automatic failover.
- **Community Servers** — the signed community server list bundled with the app (and newer
  signed versions if you allow it in Settings → Privacy), relays you add, and a guide to hosting
  one ([RELAY_HOSTING.md](RELAY_HOSTING.md)).

### System

- **General Settings** — app behaviour, notifications and **Hold messages while I play**,
  hotkeys (off until you turn each on), appearance, Mini HUD look and corner, the sensor bridge,
  **Privacy** (every network request OTX.GNG can make, with switches for the optional ones),
  **Diagnostics** (a ZIP for bug reports, previewed and redacted before saving), backups (settings,
  profiles and Benchmark Lab results; relay tokens are never included), the Core service status,
  Dry run and Revert everything.

## Mini HUD

An optional small window over the game showing FPS, 1% low, frame time, CPU/GPU and ping. It is a
separate, click-through window, never drawn inside the game, and only shown for games whose
profile allows it. It is hidden in exclusive fullscreen. Turn it on per game in Library.

## While you play

OTX.GNG doesn't pop up over your game: messages wait until you switch back (critical ones go
quietly to the notification center and the tray tooltip). Hotkeys are off until you turn them on.

## Safety

- Every change is journaled before it happens and can be undone. Temporary changes (Boost, Focus
  mode, paused services) revert at the end of the session, after a crash and at reboot.
- A System Restore point is requested before the first tweak of the day (if System Protection is on).
- **Dry run** (Settings) shows what would change without changing anything.
- Safe Mode: set the system environment variable `OTX_SAFE_MODE=1` and restart Windows (services
  only see new system variables after a restart); the Core then makes no changes at all.
- See [ANTICHEAT_NOTES.md](ANTICHEAT_NOTES.md) for what OTX.GNG does around games and anti-cheat,
  and [PRIVACY.md](PRIVACY.md) for every network request.

## Getting help

Settings → Diagnostics → **Create diagnostics…** shows every file before you save the ZIP to
Downloads. Attach it to a bug report on GitHub (Issues → Bug report). Nothing is sent by the app.
