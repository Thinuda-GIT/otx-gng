# OTX.GNG v0.3.0 — manual checks

Checks that need a real installed system, so they cannot run as unit tests on the development PC
(rule 2.6). Run them in **Windows Sandbox or a disposable VM**, never on Thinuda's gaming PC. The
release workflow (Step 17) runs the ones marked **CI** on the GitHub Actions runner with
`OTX_ALLOW_SYSTEM_CHANGES=1`.

Record each run in `PROGRESS.md` with date, Windows build and result.

## Core security (MASTER_PROMPT 3.5)

| # | Check | How | Expected |
|---|---|---|---|
| S1 | Service path is quoted | `sc qc OTXGNGCore` after install | `BINARY_PATH_NAME` starts with `"C:\Program Files\OTX.GNG\otx-core.exe"` (quoted) |
| S2 | Install folder not writable by users | `icacls "C:\Program Files\OTX.GNG"` | `BUILTIN\Users` has `(RX)` only |
| S3 | Data folder owner and ACL (**CI**: `security::tests::secure_directory_end_to_end`) | `icacls C:\ProgramData\OTX.GNG` and `(Get-Acl C:\ProgramData\OTX.GNG).Owner` | Owner `NT AUTHORITY\SYSTEM`; only SYSTEM and Administrators listed; `(OI)(CI)(F)` |
| S4 | Pre-created data folder | As a standard user, create `C:\ProgramData\OTX.GNG` before installing, then install | Core starts; the folder was moved to `OTX.GNG.untrusted-<time>`; a new SYSTEM-owned folder exists |
| S5 | Junction as data folder | Before install, `mklink /J C:\ProgramData\OTX.GNG C:\Temp\x` (admin) | Core refuses to start and logs "is a junction or link"; `C:\Temp\x` ACL unchanged |
| S6 | Privileges after the drop (**CI** child-process test) | Process Explorer → otx-core.exe → Security | Only SeChangeNotify, SeProfileSingleProcess, SeIncreaseQuota, SeSystemProfile |
| S7 | Restore point after the privilege drop | Turn on System Protection, apply one PC Boost tweak | Message says "System Restore point requested"; `Get-ComputerRestorePoint` lists "OTX.GNG: before changes". If it fails, add the missing privilege to `KEPT_PRIVILEGES` with its reason (D-v3-04) |
| S8 | Remote pipe clients refused | From a second VM: `[System.IO.Pipes.NamedPipeClientStream]::new("<vm>", "otx-gng-core-v1")`.Connect(2000) | Access denied / connection refused |
| S9 | Logs | Open `C:\ProgramData\OTX.GNG\logs\core.<date>.log` | No user names in paths (`C:\Users\<user>\...`); at most 7 files |

## Lifecycle (Step 1.5)

| # | Check | Expected |
|---|---|---|
| L1 | Start Game Mode with a test game, then shut down | After the next start, `C:\ProgramData\OTX.GNG\journal.json` has no entry with `"scope": "session"` |
| L2 | Add a Traffic Shaper Block rule, sleep the VM, resume | The rule is still listed and still in `wf.msc` (persistent scope, D-v3-05) |
| L3 | Uninstall with a tweak applied | Tweak reverted; `C:\ProgramData\OTX.GNG\journal.json` has no reverted entries left |

## Sessions and detection (Step 5)

| # | Check | How | Expected |
|---|---|---|---|
| G1 | Test game cap (when CI prints "manual: the test window was covered") | On a desktop with no always-on-top windows, elevated: `cargo build -p otx-testgame`, then `$env:OTX_ALLOW_SYSTEM_CHANGES=1; cargo test -p otx-core testgame_cap_and_hitches -- --nocapture` | Passes; the test game's JSON shows `"occluded":0`. A covered flip-model window is throttled by Windows (Present returns DXGI_STATUS_OCCLUDED), so a covered run says nothing about OTX |
| G2 | Unknown fullscreen game | Run `otx-testgame --fullscreen --duration 60` with OTX.GNG running and the Core installed | Within ~10 s Home shows it as running, "Detected: fullscreen and drawing frames like a game"; Sessions has a report after it exits |
| G3 | Fullscreen video is not a game | Play a video fullscreen in VLC or a browser | Not detected as a game |
| G4 | Session report with a real game | Play a game for 5+ minutes with OTX.GNG in the tray | A report with average FPS, 1% low, stutters and ping ("game server" or "ISP hop") |
| G5 | Benchmark Lab during a session | Run a Benchmark Lab capture while a game session records | The session report says frame data is missing because Benchmark Lab used the capture |


## PC Checkup (Step 7)

| # | Check | How | Expected |
|---|---|---|---|
| C1 | Refresh-rate keep/revert | On a monitor set below its highest rate, Checkup → Refresh rate → Switch and confirm; once press Keep, once do nothing | Keep: stays at the new rate. Nothing: back to the old rate after 15 s, toast "Back to N Hz" |
| C2 | Deep scan | Run OTX.GNG with the Core installed, Deep scan | After ~60 s the Driver latency finding lists driver names and µs values; "Experimental" badge shown |
| C3 | Repairs on a VM | In Windows Sandbox or a VM: `fsutil behavior set DisableDeleteNotify 1`, `netsh int tcp set global autotuninglevel=disabled`, Windows Update service Disabled, `bcdedit /set useplatformclock true`; scan, Fix all safe items, fix the platform clock on its own, then undo each from Home → What OTX.GNG changed | Each item turns OK after the fix and back to the broken value after undo; the platform-clock fix asks for a restart and made a restore point |
| C4 | BitLocker guard | On a VM with BitLocker on the OS drive and `useplatformclock` set | The fix is refused with guidance; BCD unchanged |

## PC Boost tweaks (Step 8.1)

| # | Check | How | Expected |
|---|---|---|---|
| B1 | Windowed optimizations | Windows 11 VM: turn the tweak on, open Settings → Display → Graphics → Default graphics settings; then undo | The switch shows On and other options are unchanged; after undo it is back to its old state |
| B2 | Delivery Optimization and active hours | VM: turn on the three tweaks, open Settings → Windows Update | "Managed by your organization" notes; active hours 8:00–2:00; after undo the notes are gone and the old values are back |

## Startup (Step 8.4)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| S1 | Run key and Startup-folder items | VM: turn off one HKCU Run item, one HKLM Run item and one Startup-folder shortcut in OTX, open Task Manager → Startup apps | All three show "Disabled"; after sign-out/in they don't start; turning them on in Task Manager shows "on" in OTX after refresh; undo in OTX restores the original state |
| S2 | Sign-in task | VM: install an app with a logon task (e.g. Google Updater), turn it off in OTX | Task Scheduler shows the task Disabled; undo enables it again |
| S3 | Delayed start | VM: delay a third-party automatic service | services.msc shows "Automatic (Delayed Start)"; undo shows "Automatic" |

## Background apps & services (Step 8.5)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| G1 | Close during play | VM: Notepad with unsaved text and Spotify set to Close; start Game Mode | Spotify closes; Notepad shows its save prompt and is left running (Force off); with Force on, Notepad is ended after 10 s; "Reopen after" starts Spotify when the session ends |
| G2 | Pause services | VM: turn on Windows Search and Adobe Acrobat Update, start and end Game Mode | Both stopped during the session (services.msc), running again after; start type unchanged |
| G3 | Keep untouched | VM: keep obs64.exe untouched, try End task on it in Usage Monitor and run a RAM clean | End task is refused with the keep-untouched message; the cleaner skips it |

## Sensors (Step 9)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| H1 | Sensors next to Task Manager (read-only, may run on the dev PC) | Turn on Hardware data monitoring, open Usage Monitor and Task Manager → Performance | GPU temperature within ±2 °C of Task Manager's GPU temperature; CPU "Speed" close to the effective clock; idle GPU shows "Not reported" for engine clock rather than 0 |
| H2 | Sensor bridge | Run LibreHardwareMonitor with Remote web server on port 8085, turn on the bridge | CPU temperature matches LHM's "Core (Tctl/Tdie)" or "CPU Package"; with LHM closed the panel explains how to start it; with authentication on it explains the 401 |

## Library launchers (Step 10)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| L1 | Community launch commands | On a PC or VM with GOG Galaxy, Ubisoft Connect, Battle.net, Rockstar and Amazon Games and one free game each: Library → Play | Each game starts through its launcher (the launcher window or overlay appears; no "run the launcher first" error). Record launcher versions; mark any that fail Held back in docs/LAUNCHERS.md |
| L2 | Parsers on real installs | Same PC: open the Library | Every installed game appears once with the right launcher; uninstalled ones don't; launcher files' modified times are unchanged |
| L3 | Profile applies on detection | Automatic Game Mode on; give a game the Competitive template plus one app to close; start it from its launcher | Game Mode starts when the game appears, the app closes, Focus mode turns on; all reverts when the game closes |

## Network 2.0 (Step 11)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| N1 | DB-IP download and names | On a VM or test PC: Settings → Network names → Download; then Connections and Route Lab | Both files install (badge shows this month), Connections shows countries and "AS… name" for public addresses and "Private" for LAN ones; if the ASN column stays "-", record the ASN file's field names and fix `geo.rs` |
| N2 | Wi-Fi game mode | Laptop or VM with Wi-Fi: profile with Wi-Fi game mode on, start a session; `netsh wlan show interfaces` before, during, after; then repeat and kill the Core during the session, restart it | During: the session's Network step says what was turned; after the session (and after the Core restarts) the journal is empty and nothing stays changed. Record whether Windows kept the values after the handle closed and after a reboot (DECISIONS D-v3-19) |
| N3 | Pause during play | VM: add an app that downloads (e.g. OneDrive) to Background → Pause during play, turn the toggle on in a game profile, start the game | `Get-NetFirewallRule -Group OTX.GNG` shows `OTX.GNG: pause …` rules while the game runs; they're gone when it closes; the game, Steam and Discord are never in the list |
| N4 | Focus rule for the game | VM: Focus mode with a Block rule for the test game, then start it | The rule says "Paused while you play" and no firewall rule exists for the game while it runs; it's back after the game closes |
| N5 | Delivery Optimization | VM: turn both switches on in Network Analyzer → Background; open Settings → Windows Update → Delivery Optimization; turn them off again | Settings shows "Some settings are managed by your organization" while on; the policy values are gone after turning off |

## Benchmark Lab 2.0 (Step 12)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| B1 | Real-game A/B | Test PC: Benchmark Lab → Tweak A/B on Game Mode with a DirectX 11/12 game and a repeatable scene, 4 runs per side | Every run reports frames; the verdict and headline appear on the Game Mode card; the card's state after the test matches the verdict rule |
| B2 | Hotkey without focus steal | Same test, start and stop runs with the Benchmark hotkey while the game is fullscreen | The game stays in front and keeps input; OTX never shows a window during the run; the hotkey is free again after the test |
| B3 | Run quality flags | During a run, start a heavy background task (e.g. a file compression), and on a laptop unplug the charger | The run is flagged "Other apps…" / "Power source changed" and offers Repeat or Keep |
| B4 | Run length with OTX hidden | Same test with OTX minimised to the tray during every run | Every run's seconds in the CSV export equal the setting; the countdown may finish late, but no run is longer |
| B5 | Restart-bound tweak | Test PC with HAGS on: Benchmark Lab → One tweak → Hardware-accelerated GPU scheduling, 4 runs | The test asks for a PC restart before the warm-up and again before the B runs, continues after each restart, and HAGS is back on at the end (with a restart note) unless the verdict was Worse |

## Mini HUD (Step 13)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| M1 | Over a real game | Test PC: allow the Mini HUD in a DirectX 11/12 game's profile, play borderless, then windowed | Values update about twice a second and match the Usage Monitor; clicks reach the game through the HUD; the game keeps focus; the HUD hides when you Alt+Tab away. Also run PresentMon with and without the HUD and record the game's present mode in each case (a window over a borderless game can move it from independent flip to composed flip) |
| M2 | Exclusive fullscreen | Same game in exclusive fullscreen | The HUD isn't visible (expected); nothing flickers or minimises |
| M3 | Strict anti-cheat | A game with a kernel-level anti-cheat: allow the HUD after the notice, play a match | No anti-cheat warning or kick; record the game and anti-cheat in ANTICHEAT_NOTES.md either way |
| M4 | Hotkey with the window in the tray | Turn the Mini HUD hotkey on in General Settings, close OTX to the tray, start an allowed game, press Shift+Ctrl+Alt+H twice | The HUD hides and comes back; the game keeps focus |

## Game-time etiquette (Step 14)

| ID | What | How | Pass when |
|----|------|-----|-----------|
| E1 | Fullscreen game, nothing interrupts | Test PC: OTX window open but behind the game (not closed to the tray). Start a game in exclusive fullscreen, then borderless, with automatic Game Mode and session recording on. While playing, launch OTX.GNG a second time from the Start menu | No OTX window, toast banner or sound appears over the game; the game keeps focus and stays in fullscreen. After quitting the game, switch to OTX: the held messages appear (the last three, plus "N messages while you played" when there were more) and all of them are in Recent activity |
| E2 | Critical message while playing | Same game; make Game Mode fail (for example stop the Core service while the game starts) | A Windows notification goes straight to the notification centre (no banner over the game), the tray tooltip shows the message, the game keeps focus |
| E3 | Toast attribution | Installed build (not dev): trigger E2 on the desktop | The notification shows "OTX.GNG" as its app (the Start menu shortcut's AppUserModelID matches `io.github.otxgng.app`) |
| E4 | Tray menu | Close OTX to the tray. Right-click the tray icon with no game: Boost now, then End boost; Revert everything; Quit with a boost active (Cancel, then OK). Stop the Core service, Boost now is refused; start it, boost, stop it, Quit | Boost starts and ends without opening the window; the item text follows; Mini HUD is greyed out without an allowed game; Revert works with the window closed; Quit asks first, and offers "Quit anyway" when the Core can't be reached |
| E6 | Autostart into the tray | Sign out and in (autostart with --minimized), turn nothing on in the UI, start an allowed game | Automatic Game Mode, the Mini HUD and enabled hotkeys work without opening the window |
| E5 | Hotkey clash | Turn on a hotkey another running app already holds | The Settings row says Windows refused it, and a message names it |

## Installer, upgrade and uninstall (Step 17)

Run in Windows Sandbox (`tools/sandbox/otx-installer.wsb`) or a VM, never on a gaming PC you care about.
The CI job `installer-e2e` covers the silent paths; these cover what only a person can see.

| ID | What | How | Pass when |
|---|---|---|---|
| I1 | Not elevated after install | Run the installer with "Run OTX.GNG" ticked on the last page | Task Manager → Details → right-click a column → add "Elevated": `otx-gng.exe` shows **No** (an older Tauri started the app elevated) |
| I2 | Interactive upgrade | Install a 0.3 build, make a few changes (a tweak, a game profile, a session), then run an installer with a higher version and keep its default "uninstall before installing" | Settings, profiles, sessions, the journal and the tweak are still there; no uninstall questions appeared; the Core is running and reports the new version. (From the unreleased v0.2.0 the *old* uninstaller runs and reverts tweaks; that build's hooks can't be changed) |
| I3 | Uninstall questions | With a tweak, a PC Checkup repair and a turned-off startup app, uninstall from Settings → Apps | The question lists the repair and the startup app (default **No**: they stay); every tweak is undone either way; data stays unless "Delete the application data" was ticked; afterwards no `OTX.GNG` firewall rules (`wf.msc`), no `OTXGNGCore` service, nothing in `C:\Program Files\OTX.GNG` |
| I4 | Silent uninstall | `"C:\Program Files\OTX.GNG\uninstall.exe" /S` | Tweaks undone, repairs and choices kept, data kept, no prompts |
| I6 | Cancel while the app is open | Open OTX.GNG, make a tweak, start the uninstaller and press Cancel on "close the app" | Nothing was undone; OTX.GNG is still installed; the Core starts again (Restart in the app, or at the next sign-in) |
| I5 | Failed update | Start the 0.3 installer while the app is open and the Core is busy (Benchmark Lab run), cancel half-way | The installed version still starts and works; the installer explains how to reinstall |
| U1 | In-app update | Needs the update key (NEEDS_YOU #3) and two signed releases: install the older one, make a tweak, then Settings → Updates → Check for updates → Install | The installer runs passively, the tweak and data are kept, OTX.GNG restarts **not elevated** (Task Manager "Elevated": No), and the tray icon doesn't linger; while a game runs, Install is refused |
