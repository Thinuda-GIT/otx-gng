# OTX.GNG

**OTX.GNG — Built and performed by Thinuda**

A free, open-source game booster for Windows 10 and 11 that tells the truth. It removes waste,
finds what is really limiting your game, and proves on **your** PC whether a tweak helps — or says
plainly that it doesn't. No paywall, no account, no ads, no telemetry.

![OTX.GNG Home in dry run with demo data](docs/images/home.png)

> **Version 0.3.0 (release candidate).** Docs: [User guide](docs/USER_GUIDE.md) ·
> [What's in 0.3](docs/CURRENT_FEATURES.md) · [Tweaks](docs/TWEAKS.md) · [Anti-cheat notes](docs/ANTICHEAT_NOTES.md) ·
> [Privacy](docs/PRIVACY.md) · [Security](docs/SECURITY.md) · [Relay hosting](docs/RELAY_HOSTING.md) ·
> [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## What OTX.GNG is — and isn't

- **It is** a toolbox that explains every change before making it, journals it with its exact
  undo, and measures the result with proper statistics. "No measurable difference on this PC" is
  a normal, honest result.
- **It isn't** a magic FPS or ping button. No software can add speed your hardware doesn't have,
  and no tool can promise how an anti-cheat will react. OTX.GNG never says "ban-safe".

## Features

Status labels: **Works** · **Experimental** (built; the effect varies by PC) · **Not available**
(shown with the reason; needs something not built).

| Area | What it does | Status |
|---|---|---|
| Home | One-click Boost with live steps, PC Health Score, active game card with bottleneck, last session, Revert everything | Works |
| PC Checkup | Wrong refresh rate, monitor on the motherboard, RAM below rated speed, game on the iGPU, "FPS pack" leftovers, DNS, interrupt latency, anti-cheat readiness; safe one-click repairs | Works |
| PC Boost | Tweak Cards with risk and evidence, "Only what works" preset, RAM (only under pressure), DNS benchmark, Startup, Background (close during play, pause services) | Works (some tweaks Experimental) |
| Benchmark Lab | Guided A/B tests with warm-up and interleaved runs, FPS, 1% / 0.1% lows, stutters, Mann–Whitney statistics, verdicts on the Tweak Cards | Works |
| Sessions | A match report after every game: frame times, stutter forensics, bottleneck, export | Works |
| Library | 10 launchers + itch.io + games added by hand, launcher art, Profiles 2.0, Play through the launcher | Detection Works (Battle.net, itch.io Experimental); Play Works for Steam and Xbox, Experimental for the others, Not available for EA app and itch.io ([details](docs/LAUNCHERS.md)) |
| Usage Monitor | Per-app CPU/GPU/memory/I/O, GPU sensors and CPU clocks/throttling without drivers, live bottleneck | Works; CPU temperature through an optional bridge |
| Mini HUD | Optional external, click-through overlay (never injected), per game | Works |
| Network Analyzer | Per-app traffic, connections with network names (DB-IP, on request), Bufferbloat Wizard, Wi-Fi Doctor | Works |
| Traffic Shaper | Focus mode with Windows Firewall and Policy-based QoS, safeguards for games and voice chat | Works; upload limits Experimental; download limits Not available (driver) |
| Connections | Route Lab, live ping, "Would a relay help?" | Works; routing through a relay Not available (driver) |
| Multi Internet | Connection health, prefer an adapter, automatic failover | Works |
| Community Servers | Signed community list, your own relays, relay hosting | Works |
| Settings | Privacy list of every request, diagnostics export with preview, backups, translations-ready | Works |
| Auto-update | Signed updates from GitHub Releases | Works (check on request; daily check off by default) |

## Safety and anti-cheat

- Never reads or writes another process's memory, never injects or hooks, never loads a kernel
  driver, never touches game files or anti-cheat software.
- Never sets Realtime priority; never turns off Defender, the firewall, UAC, Memory Integrity,
  Secure Boot, TPM or Windows Update.
- Every change is journaled before it happens; temporary changes revert after the game, after a
  crash and at reboot. **Dry run** shows exact changes without making them.
- Details: [ANTICHEAT_NOTES.md](docs/ANTICHEAT_NOTES.md) and [SECURITY.md](docs/SECURITY.md).

## Install

1. Download `OTX.GNG_<version>_x64-setup.exe` and `SHA256SUMS` from
   [Releases](https://github.com/Thinuda-GIT/otx-gng/releases) and compare the checksum: `Get-FileHash .\OTX.GNG_*_x64-setup.exe`.
2. **SmartScreen:** until code signing is approved, Windows shows "Windows protected your PC";
   choose **More info → Run anyway** only if the checksum matches. New signed releases can show
   it for a while too, until they build reputation.
3. The installer adds the OTX.GNG Core service, which makes and undoes changes; the app runs as you.

**Uninstall** from Settings → Apps. Every tweak is undone and every OTX.GNG firewall rule and QoS
policy removed; you choose whether repairs, startup choices and your data stay. See the
[user guide](docs/USER_GUIDE.md#install).

## FAQ

**Will it raise my FPS?** Sometimes, when something was wasting resources or misconfigured
(PC Checkup finds those). Often a tweak makes no measurable difference, and Benchmark Lab will say so.

**Will it lower my ping?** It can reduce bufferbloat and background traffic during play, and show
where delay comes from. It can't shorten the distance to the server.

**Can I get banned?** OTX.GNG never touches games or anti-cheat and uses only documented Windows
interfaces, but no tool can guarantee an anti-cheat's behaviour. See the anti-cheat notes.

**Does it send data anywhere?** No telemetry. Every request it can make is in [PRIVACY.md](docs/PRIVACY.md)
and in Settings → Privacy.

**How do I report a bug?** Settings → Diagnostics creates a ZIP you can check first; attach it
to a [bug report](https://github.com/Thinuda-GIT/otx-gng/issues/new/choose).

## Build from source

Prerequisites: Windows 10/11, Git, Node.js 22, Rust (MSVC, version in `rust-toolchain.toml`) and
the Visual Studio C++ Build Tools.

```powershell
cd apps\desktop
npm ci
npm run dev          # browser preview with demo data at http://localhost:1420
npm run tauri dev    # the real window (first run compiles Rust)
npm test             # UI unit tests
cd ..\..
cargo test --workspace   # from the repository root
```

Running the app from source installs nothing, but the Core needs elevation to change Windows
settings; use a VM or Windows Sandbox (`tools/sandbox/otx-installer.wsb`) for that.

## Code signing

See the [code signing policy](docs/CODE_SIGNING_POLICY.md). The release pipeline is ready for
SignPath Foundation's free open-source signing; until the project is approved, releases are
unsigned and say so.

## Licence and credits

GPL-3.0-or-later — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Built and performed by **Thinuda**.

[IP Geolocation by DB-IP](https://db-ip.com): network names use DB-IP's free Lite databases
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), downloaded only when you ask in Settings → Network names.
