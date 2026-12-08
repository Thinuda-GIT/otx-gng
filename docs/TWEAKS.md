# OTX.GNG tweaks

Generated from `crates/otx-tweaks/data/cards.json` — do not edit by hand. Regenerate with `OTX_BLESS=1 cargo test -p otx-tweaks`.

OTX.GNG never promises FPS gains. Each tweak explains what it changes and how to test it on your PC with Benchmark Lab; results are labelled *Helped on this PC*, *No measurable difference on this PC* or *Worse on this PC*.

| Tweak | Category | Risk | Evidence | Status | Restart |
|---|---|---|---|---|---|
| [Unreal Engine config tuner](#ue-config) | Game | Advanced | Experimental | Held back | None |
| [High-performance GPU for games](#gpu-pref) | Game | Safe | Documented | Works | None |
| [Hardware-accelerated GPU scheduling](#hags) | Input | Moderate | Community-reported | Works | Reboot |
| [Faster key repeat](#key-repeat) | Input | Safe | Documented | Works | None |
| [Turn off third-party performance counters](#perf-counters) | System | Advanced | Experimental | Held back | None |
| [Foreground priority boost](#fg-boost) | System | Safe | Community-reported | Works | None |
| [Lower priority for background apps](#bg-priority) | System | Safe | Documented | Works | None |
| [Network adapter power saving off](#nic-power) | Network | Safe | Documented | Works | Reboot |
| [Background game capture off](#game-dvr) | Game | Safe | Documented | Works | None |
| [Keep all CPU cores awake](#core-unpark) | Power | Moderate | Community-reported | Works | None |
| [Skip file last-access updates](#ntfs-lastaccess) | System | Safe | Documented | Works | Reboot |
| [SysMain (prefetch service) off](#sysmain) | System | Moderate | Community-reported | Works | None |
| [Search indexing off](#search-index) | System | Moderate | Documented | Works | None |
| [Ultimate Performance power plan](#ultimate-plan) | Power | Moderate | Documented | Works | None |
| [Windows Game Mode](#game-mode) | Game | Safe | Documented | Works | None |
| [Mouse acceleration off](#mouse-accel) | Input | Safe | Documented | Works | None |
| [Network throttling index off](#net-throttle) | Network | Moderate | Community-reported | Works | Reboot |
| [Faster TCP acknowledgements](#nagle) | Network | Moderate | Experimental | Works | Reboot |
| [Multimedia scheduler Games profile](#mmcss-games) | Game | Moderate | Experimental | Works | None |
| [Timer resolution](#timer-res) | System | Advanced | Experimental | Held back | None |
| [Optimizations for windowed games](#windowed-optimizations) | Game | Safe | Documented | Works | Game |
| [Don't upload updates to other PCs](#do-no-peer-upload) | Network | Safe | Documented | Works | None |
| [Limit background update downloads](#do-bandwidth-limit) | Network | Safe | Documented | Works | None |
| [Update active hours: 8 AM to 2 AM](#wu-active-hours) | System | Safe | Documented | Works | None |
| [Power mode: Best performance](#power-mode-best) | Power | Safe | Documented | Works | None |
| [Pause selected services during play](#services-pause) | System | Moderate | Community-reported | Works | None |
| [Close chosen apps during play](#close-on-boost) | System | Moderate | Community-reported | Works | None |
| [Wi-Fi game mode](#wifi-game-mode) | Network | Safe | Experimental | Experimental | None |
| [MSI mode for the graphics card](#msi-mode) | System | Advanced | Experimental | Held back | Reboot |
| [HPET and dynamic tick boot settings](#hpet-dynamic-tick) | System | Advanced | Experimental | Held back | Reboot |
| [Turn off multiplane overlay (MPO)](#mpo-off) | System | Moderate | Experimental | Held back | Reboot |

## Unreal Engine config tuner <a id="ue-config"></a>

Would edit a game's Engine.ini. Held back: OTX.GNG never modifies game files.

- **Problem it solves:** Unreal Engine games ship conservative streaming settings.
- **Mechanism:** Would edit the game's Engine.ini in the user profile. ([documentation](https://dev.epicgames.com/documentation/en-us/unreal-engine/configuration-files-in-unreal-engine))
  - `%LOCALAPPDATA%\<Game>\Saved\Config\Windows\Engine.ini`
- **Helps when:** Unreal Engine games with streaming stutter
- **Does not help when:** Games whose rules forbid config edits; most anti-cheat games
- **Risk:** Advanced — side effects: Can break a game or violate its rules
- **Evidence:** Experimental — sources: https://dev.epicgames.com/documentation/en-us/unreal-engine/configuration-files-in-unreal-engine
- **Success metric:** FPS and smoothness — 1% low FPS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** Game profile
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Held back: OTX.GNG never modifies game files or game config files (safety rule 3.1.2).

## High-performance GPU for games <a id="gpu-pref"></a>

Runs a game on the discrete GPU on laptops with two GPUs.

- **Problem it solves:** A game runs on the integrated GPU.
- **Mechanism:** Sets the per-app GPU preference Windows uses for that game. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_6/ne-dxgi1_6-dxgi_gpu_preference))
  - `HKCU\Software\Microsoft\DirectX\UserGpuPreferences\<game exe> = GpuPreference=2;`
- **Helps when:** Laptops with an integrated and a discrete GPU
- **Does not help when:** PCs with one GPU
- **Risk:** Safe — side effects: More power use on laptops
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_6/ne-dxgi1_6-dxgi_gpu_preference
- **Success metric:** FPS and smoothness — Average FPS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** Game profile
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works — Applied per game: set it in each game's profile in the Library.

## Hardware-accelerated GPU scheduling <a id="hags"></a>

Lets the GPU manage its own memory queue. Can lower latency slightly with recent drivers.

- **Problem it solves:** Input feels slightly delayed in GPU-heavy games.
- **Mechanism:** Moves GPU work scheduling from the CPU-side driver queue to a scheduler on the GPU. ([documentation](https://devblogs.microsoft.com/directx/hardware-accelerated-gpu-scheduling/))
  - `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\HwSchMode = 2 (DWORD)`
- **Helps when:** GPU and driver support it (WDDM 2.7+, NVIDIA 10-series / AMD RX 5000 or newer); GPU-limited games
- **Does not help when:** The GPU or driver does not support it (Windows ignores the value); CPU-limited games
- **Risk:** Moderate — side effects: Some older games or capture tools have shown stutter with it on; DLSS Frame Generation needs it on
- **Evidence:** Community-reported — sources: https://devblogs.microsoft.com/directx/hardware-accelerated-gpu-scheduling/
- **Success metric:** FPS and smoothness — 1% low FPS and frame-time variance. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 2004 or newer; A GPU and driver with WDDM 2.7 or newer
- **Status:** Works

## Faster key repeat <a id="key-repeat"></a>

Shortest repeat delay and fastest repeat rate for held keys. Changes how typing feels, not FPS.

- **Problem it solves:** Held keys take long to start repeating.
- **Mechanism:** Sets the keyboard repeat delay and rate for your user account. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow))
  - `SystemParametersInfo SPI_SETKEYBOARDDELAY = 0`
  - `SystemParametersInfo SPI_SETKEYBOARDSPEED = 31`
- **Helps when:** You hold keys to repeat actions
- **Does not help when:** Games that read raw keyboard input ignore this setting
- **Risk:** Safe — side effects: Typing may feel too fast at first
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow
- **Success metric:** Input — The setting reads back as delay 0, speed 31. Test plan: Verify the setting reads back; the feel is personal, so there is no A/B FPS test.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Turn off third-party performance counters <a id="perf-counters"></a>

Disables extensible counter providers from other apps. Windows and OTX.GNG counters stay on. Gains are rarely measurable.

- **Problem it solves:** Stutter every few seconds caused by a misbehaving monitoring provider.
- **Mechanism:** Marks third-party Perflib providers as disabled so performance-counter queries skip them. ([documentation](https://learn.microsoft.com/en-us/windows/win32/perfctrs/disabling-performance-counters))
  - `HKLM\SYSTEM\CurrentControlSet\Services\<provider>\Performance\Disable Performance Counters = 1`
- **Helps when:** A specific third-party counter provider is known to stall
- **Does not help when:** Almost every PC: providers are idle unless something queries them
- **Risk:** Advanced — side effects: Monitoring tools from other vendors may stop showing data
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows/win32/perfctrs/disabling-performance-counters
- **Success metric:** FPS and smoothness — Frame-time spikes at a regular interval. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Held back in this version: each counter provider must be reviewed individually so Task Manager and the Usage Monitor keep working. Gains are rarely measurable.
- **Note:** Built-in CPU, memory, disk and GPU counters would be excluded so Task Manager and the Usage Monitor keep working.

## Foreground priority boost <a id="fg-boost"></a>

Gives the app in focus (your game) longer CPU time slices than background apps.

- **Problem it solves:** Background apps take CPU time from the game you are playing.
- **Mechanism:** Sets the quantum length and foreground boost used by the Windows scheduler. ([documentation](https://learn.microsoft.com/en-us/windows/win32/procthread/priority-boosts))
  - `HKLM\SYSTEM\CurrentControlSet\Control\PriorityControl\Win32PrioritySeparation = 0x26 (DWORD)`
- **Helps when:** CPU-limited games with busy background apps
- **Does not help when:** GPU-limited games; PCs with many idle cores
- **Risk:** Safe — side effects: Background apps get slightly less CPU time while you play
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows/win32/procthread/priority-boosts
- **Success metric:** FPS and smoothness — 1% low FPS while background apps are busy. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Lower priority for background apps <a id="bg-priority"></a>

During game sessions, background apps run at Below Normal priority in efficiency mode. Undone when the game closes.

- **Problem it solves:** Background apps compete with the game for CPU time.
- **Mechanism:** Sets Below Normal priority and EcoQoS on background apps for the length of a game session. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setpriorityclass))
  - `SetPriorityClass(BELOW_NORMAL) and EcoQoS power throttling on non-protected background apps (session only)`
- **Helps when:** CPU-limited games with busy background apps
- **Does not help when:** GPU-limited games
- **Risk:** Safe — side effects: Background downloads and encodes run slower during play
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setpriorityclass
- **Success metric:** FPS and smoothness — 1% low FPS while background apps are busy. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Session · **Restart:** None · **Applied from:** Game session
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works — Part of Game Mode: applied while a game runs and undone when it closes. Turn it on in a game's profile.

## Network adapter power saving off <a id="nic-power"></a>

Stops Windows from putting the network adapter to sleep, which can cause brief lag spikes.

- **Problem it solves:** Brief lag spikes after the connection has been idle.
- **Mechanism:** Turns off the adapter's power-management keywords so Windows does not power it down. ([documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/network/standardized-inf-keywords-for-power-management))
  - `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-...}\<adapter>\PnPCapabilities = 24 (DWORD)`
- **Helps when:** Laptops and Wi-Fi adapters that sleep aggressively
- **Does not help when:** Desktop Ethernet adapters that never sleep
- **Risk:** Safe — side effects: Slightly higher power use on laptops
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/network/standardized-inf-keywords-for-power-management
- **Success metric:** Network — Ping spikes after idle periods. Test plan: Network quality test before and after, 3 runs each, after 2 minutes idle; compare ping spikes and jitter.
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Background game capture off <a id="game-dvr"></a>

Turns off Game Bar background recording, which encodes video while you play.

- **Problem it solves:** The GPU spends time encoding a background recording you never use.
- **Mechanism:** Turns off Game DVR background capture for your user account. ([documentation](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-applicationmanagement))
  - `HKCU\System\GameConfigStore\GameDVR_Enabled = 0`
  - `HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled = 0`
- **Helps when:** Background recording is on and you never save clips
- **Does not help when:** Background recording is already off
- **Risk:** Safe — side effects: Game Bar can no longer save the last minutes of gameplay
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-applicationmanagement
- **Success metric:** FPS and smoothness — Average and 1% low FPS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Keep all CPU cores awake <a id="core-unpark"></a>

Stops the power plan from parking cores, so they respond instantly. Uses more power.

- **Problem it solves:** Short stutters when parked cores have to wake up.
- **Mechanism:** Sets the active power plan's minimum unparked cores (on AC power) to 100%. ([documentation](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configure-processor-power-management-options))
  - `Active power plan > Processor power management > Core parking min cores (AC) = 100%`
- **Helps when:** CPU-limited games on power plans that park cores
- **Does not help when:** Plans that already keep cores unparked (High and Ultimate Performance)
- **Risk:** Moderate — side effects: More heat and power use; Laptop battery life drops
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configure-processor-power-management-options
- **Success metric:** FPS and smoothness — 1% low FPS and frame-time variance. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Skip file last-access updates <a id="ntfs-lastaccess"></a>

Stops NTFS writing a timestamp every time a file is read. Many systems already have this off.

- **Problem it solves:** Extra disk writes when games read many files.
- **Mechanism:** Turns off NTFS last-access time updates. ([documentation](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-behavior))
  - `HKLM\SYSTEM\CurrentControlSet\Control\FileSystem\NtfsDisableLastAccessUpdate = 0x80000001 (DWORD)`
- **Helps when:** Hard disks and older SSDs
- **Does not help when:** Systems where Windows already manages this (the default on most large volumes)
- **Risk:** Safe — side effects: Backup or cleanup tools that rely on last-access times lose that information
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-behavior
- **Success metric:** Storage — Disk writes per second while loading. Test plan: Benchmark Lab load-time test, 5 runs each; compare load time and disk writes.
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## SysMain (prefetch service) off <a id="sysmain"></a>

Stops Windows preloading apps into memory. Can reduce background disk use on fast SSDs.

- **Problem it solves:** Background disk activity from preloading apps.
- **Mechanism:** Sets the SysMain service start type to Disabled. ([documentation](https://learn.microsoft.com/en-us/windows/win32/services/services))
  - `Service SysMain: start type Disabled`
- **Helps when:** Fast NVMe SSDs with background disk activity
- **Does not help when:** Hard disks (preloading helps them); PCs with little RAM
- **Risk:** Moderate — side effects: Apps may start a little slower
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows/win32/services/services
- **Success metric:** Storage — Background disk activity and app start time. Test plan: Measure app start time and idle disk activity, 5 runs each, before and after a restart.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Search indexing off <a id="search-index"></a>

Stops background file indexing. Start menu and file search become slower.

- **Problem it solves:** Background disk and CPU use from the search indexer.
- **Mechanism:** Sets the Windows Search service start type to Disabled. ([documentation](https://learn.microsoft.com/en-us/windows/win32/search/-search-indexing-process-overview))
  - `Service WSearch: start type Disabled`
- **Helps when:** Indexer activity during play
- **Does not help when:** You rely on Start menu, Outlook or file search
- **Risk:** Moderate — side effects: Start menu, Outlook and file search become slower
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/search/-search-indexing-process-overview
- **Success metric:** Storage — Background disk and CPU activity. Test plan: Measure idle disk and CPU activity over 10 minutes before and after.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Ultimate Performance power plan <a id="ultimate-plan"></a>

Adds and activates the Ultimate Performance plan, or High performance where it is unavailable.

- **Problem it solves:** Clock speeds drop between bursts of work.
- **Mechanism:** Activates a high-performance power scheme (Ultimate Performance if it can be created). ([documentation](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options))
  - `powercfg: duplicate and activate e9a42b02-d5df-448d-aa00-03f14749eb61 (or High performance)`
- **Helps when:** Desktops on the Balanced plan
- **Does not help when:** Laptops on battery; Plans already tuned by the PC maker
- **Risk:** Moderate — side effects: More heat and power use; Laptop battery life drops
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options
- **Success metric:** FPS and smoothness — 1% low FPS and frame-time variance. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Windows Game Mode <a id="game-mode"></a>

Windows' own game prioritisation. On by default in Windows; keep it on unless a specific game misbehaves.

- **Problem it solves:** Windows Update and background work interrupt play.
- **Mechanism:** Turns on Windows Game Mode for your user account. ([documentation](https://support.microsoft.com/windows/use-game-mode-while-gaming-on-your-windows-device))
  - `HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled = 1`
- **Helps when:** Game Mode was turned off
- **Does not help when:** Game Mode is already on (the Windows default)
- **Risk:** Safe — side effects: Rarely, a specific game misbehaves with it on
- **Evidence:** Documented — sources: https://support.microsoft.com/windows/use-game-mode-while-gaming-on-your-windows-device
- **Success metric:** FPS and smoothness — 1% low FPS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Mouse acceleration off <a id="mouse-accel"></a>

Turns off Enhance pointer precision, so the same hand movement always moves the cursor the same distance.

- **Problem it solves:** Aim is inconsistent because cursor distance depends on hand speed.
- **Mechanism:** Turns off pointer acceleration for your user account. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow))
  - `SystemParametersInfo SPI_SETMOUSE = [0, 0, 0]`
- **Helps when:** Games and menus that use the Windows cursor
- **Does not help when:** Games that read raw mouse input (most shooters already do)
- **Risk:** Safe — side effects: The desktop cursor may feel slower until you adjust sensitivity
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow
- **Success metric:** Input — The setting reads back as [0, 0, 0]. Test plan: Verify the setting reads back; the feel is personal, so there is no A/B FPS test.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Network throttling index off <a id="net-throttle"></a>

Stops Windows limiting non-multimedia network processing while media plays.

- **Problem it solves:** Network processing is limited while audio or video plays.
- **Mechanism:** Turns off the multimedia scheduler's network throttling. ([documentation](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service))
  - `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\NetworkThrottlingIndex = 0xFFFFFFFF`
- **Helps when:** Fast connections while media plays
- **Does not help when:** Most games: their traffic is far below the throttle limit
- **Risk:** Moderate — side effects: Slightly higher CPU use for network processing
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service
- **Success metric:** Network — Throughput and ping while media plays. Test plan: Network quality test with music playing, 3 runs each; compare throughput and ping.
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Faster TCP acknowledgements <a id="nagle"></a>

Turns off Nagle batching and delayed ACKs on the active adapter. Only helps TCP games; most shooters use UDP.

- **Problem it solves:** Small TCP messages wait to be batched.
- **Mechanism:** Sets TCP acknowledgement options on the active adapter's interface. ([documentation](https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-tcp-socket-options))
  - `HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\<adapter>\TcpAckFrequency = 1`
  - `...\TCPNoDelay = 1`
- **Helps when:** Games that use TCP for gameplay (some MMOs)
- **Does not help when:** Games that use UDP, which most online games do
- **Risk:** Moderate — side effects: Slightly more network packets
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-tcp-socket-options
- **Success metric:** Latency — Round-trip time of TCP game traffic. Test plan: Network quality test with a TCP target, 5 runs each; compare round-trip time.
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works
- **Note:** Nagle's algorithm only affects TCP. Most online games use UDP, so this usually changes nothing.

## Multimedia scheduler Games profile <a id="mmcss-games"></a>

Raises the Games profile in the multimedia scheduler. Only affects games that register with it, and few do.

- **Problem it solves:** Games registered with the multimedia scheduler get the default priority.
- **Mechanism:** Raises the GPU priority, priority and scheduling category of the MMCSS Games task. ([documentation](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service))
  - `...\Multimedia\SystemProfile\Tasks\Games: GPU Priority = 8, Priority = 6, Scheduling Category = High`
- **Helps when:** Games that register with MMCSS
- **Does not help when:** The many games that never register with MMCSS
- **Risk:** Moderate — side effects: None known for games that do not register
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service
- **Success metric:** FPS and smoothness — 1% low FPS in a game that registers with MMCSS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Timer resolution <a id="timer-res"></a>

Requests a finer system timer. Windows 10 2004+ and Windows 11 changed how this works.

- **Problem it solves:** Frame pacing is uneven in games that sleep between frames.
- **Mechanism:** Requests a 0.5-1 ms timer through timeBeginPeriod. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod))
  - `timeBeginPeriod(1) while a game runs`
- **Helps when:** Games with a frame limiter that uses Sleep
- **Does not help when:** Windows 11: a request from another process does not change the game's timer
- **Risk:** Advanced — side effects: Higher power use
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- **Success metric:** FPS and smoothness — Frame-time variance with a frame limiter. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Session · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Hidden until a Benchmark Lab run on this PC shows a measurable gain. On Windows 11 the request has no effect on other apps unless an extra system setting is changed.

## Optimizations for windowed games <a id="windowed-optimizations"></a>

DirectX 10 and 11 games in windowed or borderless mode use the flip model, like fullscreen games do.

- **Problem it solves:** Older DirectX games in a window or borderless mode use a slower presentation path with extra latency.
- **Mechanism:** Sets SwapEffectUpgradeEnable=1 inside your DirectX graphics preferences string and keeps its other entries (Settings → Display → Graphics → Default graphics settings). ([documentation](https://support.microsoft.com/en-us/article/3f006843-2c7e-4ed0-9a5e-f9389e535952))
  - `HKCU\Software\Microsoft\DirectX\UserGpuPreferences\DirectXUserGlobalSettings: entry SwapEffectUpgradeEnable=1`
- **Helps when:** DirectX 10 or 11 games played windowed or borderless; You want Auto HDR or variable refresh rate in windowed games
- **Does not help when:** Exclusive fullscreen games; DirectX 12 and Vulkan games (they already use the flip model)
- **Risk:** Safe — side effects: A few older games show overlays or capture tools incorrectly; turn it off for those
- **Evidence:** Documented — sources: https://support.microsoft.com/en-us/article/3f006843-2c7e-4ed0-9a5e-f9389e535952
- **Success metric:** Latency — Frame time and input latency in windowed mode. Test plan: Benchmark Lab A/B in borderless mode: 5 runs off vs 5 runs on, same scene; compare P99 frame time and stutters. Restart the game between sides.
- **Scope:** Persistent · **Restart:** Game · **Applied from:** PC Boost
- **Preconditions:** Windows 11
- **Status:** Works

## Don't upload updates to other PCs <a id="do-no-peer-upload"></a>

Windows Update stops sharing downloaded updates with other PCs, so your upload stays free for games.

- **Problem it solves:** Delivery Optimization can upload update files to other PCs, using your upload bandwidth in the background.
- **Mechanism:** Sets the Delivery Optimization download mode policy to HTTP only (0): updates still download from Microsoft, without peer-to-peer sharing. ([documentation](https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference))
  - `HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization\DODownloadMode = 0 (DWORD)`
- **Helps when:** Your upload speed is low and other PCs on the internet download updates from you
- **Does not help when:** Peer sharing is already off (Settings → Windows Update → Advanced options → Delivery Optimization); Your organization manages updates
- **Risk:** Safe — side effects: Settings shows "Some settings are managed by your organization" for Delivery Optimization until you undo it; Several PCs at home each download updates from the internet
- **Evidence:** Documented — sources: https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference
- **Success metric:** Network — Upload used by Delivery Optimization. Test plan: Check Settings → Delivery Optimization → Activity monitor before and after a week; upload to internet PCs should be 0.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Limit background update downloads <a id="do-bandwidth-limit"></a>

Background Windows Update downloads use at most a quarter of your bandwidth.

- **Problem it solves:** A large background update download can fill the line and raise ping while you play.
- **Mechanism:** Sets the Delivery Optimization policy for background downloads to at most 25% of the measured bandwidth (default 0 = adjusts by itself). ([documentation](https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference))
  - `HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization\DOPercentageMaxBackgroundBandwidth = 25 (DWORD)`
- **Helps when:** Slow or shared connections where update downloads cause lag spikes
- **Does not help when:** Fast connections with plenty of headroom; Lag caused by other apps or devices on the network
- **Risk:** Safe — side effects: Background updates take longer to download; Settings shows "Some settings are managed by your organization" for Delivery Optimization until you undo it
- **Evidence:** Documented — sources: https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference
- **Success metric:** Network — Ping and jitter while an update downloads. Test plan: Network Analyzer quality test during a large update download, off vs on; compare ping, jitter and loss.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Update active hours: 8 AM to 2 AM <a id="wu-active-hours"></a>

Windows doesn't restart for updates from 8 AM to 2 AM, the longest window it allows. Updates still install.

- **Problem it solves:** An update restart at the wrong moment ends a game or a match.
- **Mechanism:** Turns on the active hours policy with 8:00 to 2:00 (18 hours, the maximum). Restarts for updates happen outside these hours. ([documentation](https://learn.microsoft.com/windows/deployment/update/waas-restart))
  - `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\SetActiveHours = 1 (DWORD)`
  - `…\ActiveHoursStart = 8 (DWORD)`
  - `…\ActiveHoursEnd = 2 (DWORD)`
- **Helps when:** You play in the evening or at night and updates have restarted the PC
- **Does not help when:** You already set active hours that cover your gaming time; Your organization manages updates
- **Risk:** Safe — side effects: You can't change active hours in Settings while this is on (Settings says it's managed); undo it to change them; Updates that need a restart wait for the hours from 2 AM to 8 AM, or for you to restart
- **Evidence:** Documented — sources: https://learn.microsoft.com/windows/deployment/update/waas-restart
- **Success metric:** Input — Update restarts during play. Test plan: Not a performance tweak: check the update history in Settings for restarts during play over a month.
- **Scope:** Persistent · **Restart:** None · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works

## Power mode: Best performance <a id="power-mode-best"></a>

Boost switches the Windows 11 power mode to Best performance for the game session and puts it back afterwards.

- **Problem it solves:** Balanced power mode can hold back CPU clocks while a game runs.
- **Mechanism:** Calls PowerSetUserConfiguredACPowerMode during a Boost session; the previous mode is restored when the session ends. ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/powrprof/nf-powrprof-powersetuserconfiguredacpowermode))
  - `Windows 11 power mode (plugged in): your mode → Best performance, then back`
- **Helps when:** CPU-limited games on Windows 11 PCs in Balanced mode
- **Does not help when:** GPU-limited games; Windows 10 (no power mode API; Boost uses the power plan there)
- **Risk:** Safe — side effects: More power use and heat while the session runs
- **Evidence:** Documented — sources: https://learn.microsoft.com/en-us/windows/win32/api/powrprof/nf-powrprof-powersetuserconfiguredacpowermode, https://support.microsoft.com/windows/change-the-power-mode-for-your-windows-pc-c2aff038-22c9-f46d-5ca0-78696fdf2de8
- **Success metric:** FPS and smoothness — 1% low FPS. Test plan: Benchmark Lab Baseline vs Boosted, 5 runs each, same scene.
- **Scope:** Session · **Restart:** None · **Applied from:** Game session
- **Preconditions:** Windows 11
- **Status:** Works — Part of Boost: applied while a game session runs and put back afterwards (Home → Boost).

## Pause selected services during play <a id="services-pause"></a>

Boost pauses services you picked from a curated list (search indexer, known updaters) and restores them after the session.

- **Problem it solves:** Indexing and updater services can use disk and CPU in the middle of a match.
- **Mechanism:** Stops only the services you chose from services_pausable.json during a session, then restores their exact state and start type. ([documentation](https://learn.microsoft.com/en-us/windows/win32/services/services))
  - `The chosen services: Running → Stopped during the session, then back`
- **Helps when:** Disk or CPU spikes from indexing or updaters during play
- **Does not help when:** Those services are idle anyway; Games limited by the GPU
- **Risk:** Moderate — side effects: Search results and app updates wait until the session ends
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows/win32/services/services
- **Success metric:** FPS and smoothness — Stutter count. Test plan: Sessions: compare stutters and background disk activity with and without the pause.
- **Scope:** Session · **Restart:** None · **Applied from:** Game session
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works — Set up in PC Boost → Background apps & services. Off by default; only a curated list.

## Close chosen apps during play <a id="close-on-boost"></a>

Boost asks the apps you chose to close when a game starts, and can start them again afterwards.

- **Problem it solves:** Some heavy apps keep using CPU, memory or network while you play.
- **Mechanism:** Sends a normal close request to the app's windows and waits; it is never killed unless you chose "force" for that app. ([documentation](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close))
  - `The chosen apps: closed during the session; optionally started again afterwards`
- **Helps when:** A known heavy app runs in the background while you play
- **Does not help when:** Apps you need during play (voice chat, streaming)
- **Risk:** Moderate — side effects: Unsaved work in a closed app may prompt or be lost if you chose force
- **Evidence:** Community-reported — sources: https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close
- **Success metric:** FPS and smoothness — Background CPU during play. Test plan: Sessions: compare background CPU and stutters with and without closing the app.
- **Scope:** Session · **Restart:** None · **Applied from:** Game session
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Works — Set up per app in PC Boost → Background apps & services. Off by default.

## Wi-Fi game mode <a id="wifi-game-mode"></a>

Asks Windows to pause background Wi-Fi scans and use media streaming mode while a game runs.

- **Problem it solves:** Background Wi-Fi scans can cause ping spikes every minute or so.
- **Mechanism:** Saves the current values, then sets them for the session with WlanSetInterface and restores them afterwards (also after a crash). ([documentation](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/nf-wlanapi-wlansetinterface))
  - `wlan_intf_opcode_background_scan_enabled: on → off during the session`
  - `wlan_intf_opcode_media_streaming_mode: off → on during the session`
- **Helps when:** Regular ping spikes on Wi-Fi
- **Does not help when:** Wired connections
- **Risk:** Safe — side effects: Wi-Fi doesn't look for better networks during the session
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows/win32/nativewifi/portal
- **Success metric:** Network — Ping spikes on Wi-Fi. Test plan: Network Analyzer 10-minute test, off vs on.
- **Scope:** Session · **Restart:** None · **Applied from:** Game session
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Experimental — Set up per game in Library → the game → Profile → Network. Applied while a game session runs and put back afterwards.

## MSI mode for the graphics card <a id="msi-mode"></a>

Would switch a device's interrupts to message-signaled (MSI). Held back: device-level, needs a restart, and can stop a device from working.

- **Problem it solves:** Some guides claim line-based interrupts add input latency.
- **Mechanism:** Would set MSISupported under the device's Interrupt Management key in the registry, then restart. ([documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/enabling-message-signaled-interrupts-in-the-registry))
  - `HKLM\SYSTEM\CurrentControlSet\Enum\<device>\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties: MSISupported = 1`
- **Helps when:** A specific device whose driver supports MSI but ships with it off
- **Does not help when:** Most modern GPUs and NVMe drives, which already use MSI
- **Risk:** Advanced — side effects: A device that doesn't support MSI can stop working until the value is removed (possibly from Safe Mode)
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/enabling-message-signaled-interrupts-in-the-registry
- **Success metric:** Latency — DPC/ISR latency of the device's driver. Test plan: PC Checkup's DPC/ISR trace before and after, plus a Benchmark Lab A/B; needs per-device proof.
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Held back: device-level, needs a restart and can stop devices from working; it would need per-device proof first.

## HPET and dynamic tick boot settings <a id="hpet-dynamic-tick"></a>

Would change the boot configuration's platform clock or dynamic tick. Held back: often harmful; PC Checkup offers to restore the defaults instead.

- **Problem it solves:** Guides claim forcing or disabling HPET, or turning off dynamic tick, lowers latency.
- **Mechanism:** Would set useplatformclock or disabledynamictick in the boot configuration (BCD). ([documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/bcdedit--set))
  - `bcdedit /set useplatformclock …`
  - `bcdedit /set disabledynamictick …`
- **Helps when:** Rare hardware with a broken timer, on a vendor's advice
- **Does not help when:** Almost every gaming PC: forcing the platform clock usually raises timer overhead
- **Risk:** Advanced — side effects: Higher timer overhead and lower frame rates on many PCs; Boot configuration changes need a restart and can trigger BitLocker recovery
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/devtest/bcdedit--set
- **Success metric:** FPS and smoothness — 1% low FPS. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Held back: often harmful. PC Checkup finds these settings and offers to restore Windows' defaults.

## Turn off multiplane overlay (MPO) <a id="mpo-off"></a>

Would turn off the display driver's multiplane overlays. Held back: a troubleshooting fix for flicker on some setups, not a boost.

- **Problem it solves:** On some driver and monitor setups, multiplane overlays cause flicker or stutter in windowed games.
- **Mechanism:** Would set the Desktop Window Manager's overlay test value in the registry so overlays aren't used, then restart. ([documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/multiplane-overlay-support))
  - `HKLM\SOFTWARE\Microsoft\Windows\Dwm: OverlayTestMode = 5`
- **Helps when:** Flicker or black flashes in windowed or borderless games on affected drivers
- **Does not help when:** PCs without flicker: overlays save GPU work and power
- **Risk:** Moderate — side effects: More GPU and power use for video and windowed games; Behaviour depends on the Windows version
- **Evidence:** Experimental — sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/multiplane-overlay-support
- **Success metric:** FPS and smoothness — Frame-time spikes in windowed mode. Test plan: Benchmark Lab A/B: 5 runs off vs 5 runs on, same scene; compare 1% low FPS and frame-time variance (Mann-Whitney U).
- **Scope:** Persistent · **Restart:** Reboot · **Applied from:** PC Boost
- **Preconditions:** Windows 10 22H2 or Windows 11
- **Status:** Held back — Held back: a troubleshooting fix, not a boost, and its behaviour depends on the Windows version. It may come back as a verified PC Checkup fix.
