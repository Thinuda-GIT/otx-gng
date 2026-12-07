# OTX.GNG and anti-cheat

**No tool can guarantee how an anti-cheat will behave, and OTX.GNG never claims to be "ban-safe".**
This page lists exactly what OTX.GNG does and does not do, so you (and anti-cheat vendors) can judge.

## What OTX.GNG never does

- Read or write another process's memory. It never opens **any** process with
  `PROCESS_VM_READ`, `PROCESS_VM_WRITE`, `PROCESS_VM_OPERATION`, `PROCESS_CREATE_THREAD`,
  `PROCESS_DUP_HANDLE` or `PROCESS_ALL_ACCESS` (a test scans the code for these).
- Inject DLLs, hook APIs, attach a debugger or load anything into another process.
- Modify game files or game config files. (The Unreal Engine config tuner is held back.)
- Draw inside games. The optional Mini HUD is a separate window on top (see below).
- Load kernel drivers, its own or anyone else's. Download limits, relay routing and CPU
  temperature without the optional bridge, which would need one, are Not available.
- Touch anti-cheat processes or services (Vanguard, Easy Anti-Cheat, BattlEye, FACEIT, ESEA,
  PunkBuster, nProtect, XIGNCODE and others): the Core refuses any action on them, Startup shows
  their entries view-only, and "Close during play", RAM cleaning and the Traffic Shaper skip them.
- Turn off Windows security (Defender, firewall, UAC, Memory Integrity / HVCI, VBS, Secure Boot,
  TPM, Windows Update). PC Checkup reports these as anti-cheat readiness and never weakens them.

## What it does (all documented Windows interfaces)

| Feature | Interface | Touches the game? |
|---|---|---|
| Usage Monitor | `NtQuerySystemInformation` (one system-wide call), PDH counters | No handle to any process |
| Game detection | Process list by exe name, launcher files (read-only) | No handle to the game |
| Play | The launcher's own command or URI (`steam://`, `com.epicgames.launcher://`, …) | Starts the game the way its launcher does |
| Boost: game priority | `SetPriorityClass` (High at most, never Realtime) | `PROCESS_SET_INFORMATION`, like Task Manager. If an anti-cheat denies it, the step is reported and nothing else changes |
| Boost: power throttling | `SetProcessInformation(ProcessPowerThrottling)` to opt the game *out* of throttling | Same limited right; documented API |
| Boost: background apps | Priority, EcoQoS, memory priority, working-set trim | Never the game, its launcher or protected apps |
| Close during play | `WM_CLOSE` to the app's windows; "end it" only for apps you chose and never for protected ones | Never the game or its launcher |
| Frame capture (Sessions, Benchmark Lab, Mini HUD) | DXGI and DxgKrnl ETW events (Windows' own tracing) | No handle; only present timestamps |
| Mini HUD | A separate layered, click-through, no-activate window (GDI) | No handle, no injection; can change a borderless game's present mode (composed flip); hidden in exclusive fullscreen |
| Network traffic | Kernel-Network ETW events | No handle; byte counts only |
| Traffic Shaper | Windows Firewall rules, Policy-based QoS | Never applied to games, launchers or voice chat |
| GPU preference / fullscreen flag | Per-user registry values Windows reads at launch | Registry only |
| Sensors | D3DKMT adapter queries, PDH; CPU temperature from an optional local LibreHardwareMonitor web server | No driver of OTX.GNG's own |

## Detected anti-cheats

PC Checkup and Library list anti-cheat services and folders found on your PC (read-only queries)
and whether they are running. Strict kernel anti-cheats may still dislike *any* overlay or tool:
the Mini HUD asks you to confirm before you allow it for such a game.

## Reports

If an anti-cheat ever warns about OTX.GNG, please open an issue with the game, the anti-cheat and
what you were doing (no account names). Results from manual tests are recorded here.

| Game | Anti-cheat | Feature | Result | Date |
|---|---|---|---|---|
| — | — | — | No manual results yet (see MANUAL_TEST.md) | — |
