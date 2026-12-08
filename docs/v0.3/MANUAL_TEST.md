# OTX.GNG 0.3.0 — manual test script for Thinuda

What CI can't check: real games, real anti-cheats, real hardware and how it feels. Detailed
single checks (S1–S9, L1–L3, G1–G5, …) are in [MANUAL_CHECKS.md](MANUAL_CHECKS.md); this script
walks through them in a sensible order. Tick each box, write the date and anything odd in the
Notes column, and record anti-cheat results in [ANTICHEAT_NOTES.md](../ANTICHEAT_NOTES.md) as
"tested on <date>, no issues observed" — never "safe".

**Where to test.** Everything that changes Windows runs on a **test PC, Windows Sandbox or a VM**,
not on your gaming PC, unless you decide otherwise. The installer is from the release workflow's
artifacts (Actions → Release → run → `release-0.3.0`); check its SHA-256 against `SHA256SUMS`.
Unsigned builds make SmartScreen warn: More info → Run anyway.

Before you start: a restore point or VM snapshot, and note your current power plan, DNS and
refresh rate so you can compare.

## 1. Clean install — Windows 11 25H2 or 26H2

| # | Do | Expect | ✓ / Notes |
|---|---|---|---|
| 1.1 | Run the installer, keep "Run OTX.GNG" ticked | Installs without errors; the app opens **not elevated** (I1); the splash leaves within a few seconds | |
| 1.2 | First-run wizard: Quick check, preset, privacy | Nothing is changed until you press apply; optional network requests are off | |
| 1.3 | Settings → General → Core status | Core running, version 0.3.0, protocol 2 | |
| 1.4 | `sc qc OTXGNGCore`, `icacls "C:\ProgramData\OTX.GNG"` | Quoted path; data folder only SYSTEM and Administrators (S1–S3) | |
| 1.5 | Leave the window open 5 minutes, then minimise to the tray | Task Manager: OTX.GNG near 0–3 % of one core when idle; otx-core near 0 % | |
| 1.6 | Every page once, Ctrl+K, Reduce motion, UI scale 125 % | No clipped text, no errors, no blank pages | |
| 1.7 | PC Checkup → Quick scan, then Deep scan | Findings make sense for this PC; each has a confidence; nothing is changed by scanning | |
| 1.8 | PC Boost → Only what works / Balanced preset, then Revert everything | Each tweak shows its Tweak Card; Revert everything restores every value (compare with your notes) | |
| 1.9 | Settings → Diagnostics → preview → save | Every file can be previewed; no user name, PC name, SID or token; file saved in Downloads | |
| 1.10 | Settings → Privacy | Every request listed; the ones you didn't turn on haven't happened (Resource Monitor → Network) | |

## 2. Games and anti-cheat (your own games)

For each game you own with **Easy Anti-Cheat, BattlEye, Vanguard or FACEIT**: play one match with
Boost **off**, one with Boost **on**; Mini HUD **off** in both. Watch for any anti-cheat warning,
kick or crash. Afterwards, check the session report.

| Game | Anti-cheat | Boost off | Boost on | Session report OK? | Notes |
|---|---|---|---|---|---|
| | Easy Anti-Cheat | | | | |
| | BattlEye | | | | |
| | Vanguard | | | | |
| | FACEIT | | | | |

Then, only if you want to: the Mini HUD in one game *without* a kernel anti-cheat (M1, M2), and
M3 for a strict one after reading its notice. Also G4 (a 5-minute session), E1–E4 (nothing pops up
over the game; tray menu) and B1 (a Benchmark Lab A/B with a tweak you care about).

## 3. Upgrade and uninstall (test PC or VM)

| # | Do | Expect | ✓ / Notes |
|---|---|---|---|
| 3.1 | I2 — upgrade a 0.3 install with a newer build (default "uninstall before installing") | Changes, profiles, sessions and the journal stay; no uninstall questions | |
| 3.2 | I6 — start the uninstaller with the app open, cancel at "close the app" | Nothing undone; app still installed | |
| 3.3 | I3 — uninstall with a tweak, a Checkup repair and a turned-off startup app | Question lists the repair and the startup app (default keep); tweak undone; no `OTX.GNG` firewall rules; no service; nothing in Program Files | |
| 3.4 | I4 — silent uninstall `uninstall.exe /S` after reinstalling | Tweaks undone; repairs, choices and data kept; no prompts | |
| 3.5 | Upgrade from v0.2.0 (only if you still have it installed) | v0.2's own uninstaller runs and reverts tweaks (expected for that unreleased build); 0.3 then installs and starts | |

## 4. Windows 10 22H2 virtual machine

| # | Do | Expect | ✓ / Notes |
|---|---|---|---|
| 4.1 | Install, open every page | Works; anything Windows 11-only says so instead of failing | |
| 4.2 | PC Boost → Balanced, Revert everything | Applies and reverts cleanly | |
| 4.3 | Uninstall | Nothing left (as 3.3) | |

## 5. Laptop on battery and Wi-Fi (if you have one)

| # | Do | Expect | ✓ / Notes |
|---|---|---|---|
| 5.1 | On battery: Home, Boost a game | Each Boost step says what it did or why it was skipped; End boost restores the power mode or plan | |
| 5.2 | Network Analyzer → Wi-Fi Doctor | Band, signal and advice match Windows' own Wi-Fi details | |
| 5.3 | N2 — Wi-Fi game mode in a profile, start and end a session | Background scanning off during play, restored after | |
| 5.4 | Hybrid CPU (P/E cores) — first-run cores text and Usage Monitor | Cores and threads shown correctly | |

## 6. Network tools (test PC)

N1 (DB-IP download and names; check the "IP Geolocation by DB-IP" credit), N3–N5, a Bufferbloat
Wizard run, Route Lab with your own relay if you host one (RELAY_HOSTING.md), Multi Internet with
two connections if you have them.

## Results

When done, tell Claude which rows failed (with the diagnostics ZIP if useful). Passing anti-cheat
rows go into ANTICHEAT_NOTES.md → Reports.
