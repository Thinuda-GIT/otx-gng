//! The checks: pure functions from [`Facts`] to [`Finding`]s. Wording follows rule 3.6:
//! plain, never a promise of more FPS, and "Unknown" when a fact couldn't be read.

use crate::*;

const GB: u64 = 1024 * 1024 * 1024;
const DAY: u64 = 86_400;
/// GPU drivers older than this get a "Can improve" (Step 7 E).
pub const GPU_DRIVER_MAX_AGE_DAYS: u64 = 183;
pub const FREE_PROBLEM_PCT: f64 = 5.0;
pub const FREE_LOW_PCT: f64 = 10.0;
pub const FREE_LOW_BYTES: u64 = 15 * GB;
pub const TEMP_LARGE_BYTES: u64 = 5 * GB;
pub const WIFI_WEAK_SIGNAL: u32 = 50;
pub const DPC_PROBLEM_US: f64 = 1000.0;
pub const DPC_HIGH_US: f64 = 500.0;
/// Memory speeds that part numbers commonly encode (MT/s).
const RAM_SPEEDS: &[u32] = &[
    2133, 2400, 2666, 2800, 2933, 3000, 3200, 3333, 3466, 3600, 3733, 3800, 4000, 4133, 4266, 4400, 4600, 4800, 5200, 5600, 6000, 6200,
    6400, 6600, 6800, 7000, 7200, 7600, 8000, 8200, 8400,
];

const SRC_GAME_MODE: &str =
    "https://support.microsoft.com/windows/use-game-mode-while-gaming-on-your-windows-device-a1ac7c52-5e60-4ca5-a0a6-cb2ab7f1e5a2";
const SRC_WINDOWED: &str = "https://support.microsoft.com/en-us/article/3f006843-2c7e-4ed0-9a5e-f9389e535952";
const SRC_POWER_MODE: &str =
    "https://support.microsoft.com/windows/change-the-power-mode-for-your-windows-pc-c2aff038-22c9-f46d-5ca0-78696fdf2de8";
const SRC_HAGS: &str = "https://devblogs.microsoft.com/directx/hardware-accelerated-gpu-scheduling/";
const SRC_REFRESH: &str =
    "https://support.microsoft.com/windows/change-your-display-refresh-rate-in-windows-c8ab5c3a-3a3e-c2e5-0ea1-2fd2f7ed7a73";
const SRC_PAGEFILE: &str = "https://learn.microsoft.com/troubleshoot/windows-client/performance/introduction-to-the-page-file";
const SRC_TRIM: &str = "https://learn.microsoft.com/windows-server/administration/windows-commands/fsutil-behavior";
const SRC_STORAGE: &str = "https://support.microsoft.com/windows/free-up-drive-space-in-windows-85529ccb-c365-490d-b548-831022bc9b32";
const SRC_TCP: &str = "https://learn.microsoft.com/troubleshoot/windows-client/networking/tcp-ip-performance-known-issues";
const SRC_BCD: &str = "https://learn.microsoft.com/windows-hardware/drivers/devtest/bcdedit--set";
const SRC_WU: &str = "https://learn.microsoft.com/windows/deployment/update/how-windows-update-works";
const SRC_DEFENDER: &str =
    "https://support.microsoft.com/windows/stay-protected-with-windows-security-2ae0363d-0ada-c064-8b56-6a39afb6a963";
const SRC_SECURE_BOOT: &str = "https://support.microsoft.com/windows/windows-11-and-secure-boot-a8ff1202-c0d9-42f5-940f-843abef64fad";
const SRC_TPM: &str = "https://support.microsoft.com/windows/enable-tpm-2-0-on-your-pc-1fd5a332-360d-4f46-a1e7-ae6b0c90645c";
const SRC_HVCI: &str = "https://support.microsoft.com/windows/core-isolation-e30ed737-17d8-42f3-a2a9-87521df09b78";
const SRC_DMA: &str = "https://learn.microsoft.com/windows/security/hardware-security/kernel-dma-protection-for-thunderbolt";
const SRC_VANGUARD: &str = "https://www.riotgames.com/en/news/vanguard-on-demand";
const SRC_BF6: &str = "https://www.ea.com/games/battlefield/battlefield-6/news/secure-boot-information";
const SRC_FACEIT: &str = "https://support.faceit.com/hc/en-us/articles/9394666828188";
const SRC_BO7: &str = "https://hothardware.com/news/cod-black-ops-7-battlefield-6-require-tpm-20-secure-boot";
const SRC_DO: &str = "https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference";
const SRC_LATENCYMON: &str = "https://www.resplendence.com/latencymon";
const SRC_GPU_PREF: &str = "https://support.microsoft.com/windows/manage-gpu-settings-on-windows-11-1d07a5c2-8a2d-4e8a-a24b-fae3d8a0c87c";

struct F(Finding);

fn f(id: &str, category: CheckCategory, title: &str) -> F {
    F(Finding {
        id: id.into(),
        category,
        title: title.into(),
        status: CheckStatus::Unknown,
        value: "Not reported".into(),
        why: String::new(),
        fix: None,
        source: None,
        experimental: false,
    })
}

impl F {
    fn s(mut self, status: CheckStatus, value: impl Into<String>) -> Self {
        self.0.status = status;
        self.0.value = value.into();
        self
    }
    fn why(mut self, why: impl Into<String>) -> Self {
        self.0.why = why.into();
        self
    }
    fn fix(mut self, fix: Fix) -> Self {
        self.0.fix = Some(fix);
        self
    }
    fn repair(self, id: RepairId) -> Self {
        self.fix(Fix::Repair { id })
    }
    fn guided(self, steps: &[&str]) -> Self {
        self.fix(Fix::Guided {
            steps: steps.iter().map(|s| s.to_string()).collect(),
        })
    }
    fn page(self, page: &str, tab: Option<&str>, label: &str) -> Self {
        self.fix(Fix::Page {
            page: page.into(),
            tab: tab.map(Into::into),
            label: label.into(),
        })
    }
    fn src(mut self, url: &str) -> Self {
        self.0.source = Some(url.into());
        self
    }
    /// Unknown findings keep their "why" but drop the fix (there's nothing known to fix).
    fn done(mut self) -> Finding {
        if self.0.status == CheckStatus::Unknown {
            self.0.fix = None;
        }
        self.0
    }
}

use CheckStatus::*;

fn yes_no(b: bool) -> &'static str {
    if b {
        "On"
    } else {
        "Off"
    }
}

fn gb(bytes: u64) -> String {
    let g = bytes as f64 / GB as f64;
    if g >= 100.0 {
        format!("{g:.0} GB")
    } else {
        format!("{g:.1} GB")
    }
}

fn list(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1..=3 => items.join(", "),
        n => format!("{} and {} more", items[..3].join(", "), n - 3),
    }
}

/// Runs every check. The latency findings appear only when the deep check was requested.
pub fn evaluate(x: &Facts) -> Vec<Finding> {
    let mut out = Vec::new();
    power(x, &mut out);
    display(x, &mut out);
    memory(x, &mut out);
    storage(x, &mut out);
    drivers(x, &mut out);
    leftovers(x, &mut out);
    security(x, &mut out);
    network(x, &mut out);
    latency(x, &mut out);
    out
}

// --- A. Power and performance ------------------------------------------------------------------

fn power(x: &Facts, out: &mut Vec<Finding>) {
    let p = &x.power;
    let c = CheckCategory::Power;
    // Modern Standby systems use power modes, not plans.
    if p.modern_standby == Some(true) {
        let m = f("power.mode", c, "Power mode").src(SRC_POWER_MODE);
        out.push(
            match p.power_mode {
                None => m.why("This PC uses Windows power modes (Modern Standby), and the mode couldn't be read."),
                Some(PowerModeKind::BestEfficiency) => m
                    .s(CanImprove, "Best power efficiency")
                    .why("Best power efficiency lowers CPU and GPU clocks to save energy. Boost switches to Best performance while you play and switches back afterwards.")
                    .page("boost", None, "Use Boost while playing"),
                Some(PowerModeKind::Balanced) => m
                    .s(Ok, "Balanced")
                    .why("Balanced is fine for everyday use. Boost switches to Best performance while you play."),
                Some(PowerModeKind::BestPerformance) => m.s(Ok, "Best performance").why("The PC runs at full speed when it needs to."),
            }
            .done(),
        );
    } else {
        let m = f("power.plan", c, "Power plan").src(SRC_POWER_MODE);
        let name = p.plan_name.clone().unwrap_or_default();
        out.push(
            match p.plan {
                None => m.why("The active power plan couldn't be read."),
                Some(PlanKind::PowerSaver) => m
                    .s(Problem, if name.is_empty() { "Power saver".into() } else { name })
                    .why("Power saver caps CPU speed to save energy, which can make games stutter.")
                    .repair(RepairId::PowerSaver),
                Some(k) => m
                    .s(Ok, if name.is_empty() { format!("{k:?}") } else { name })
                    .why("The active plan doesn't hold the CPU back."),
            }
            .done(),
        );
    }

    if p.laptop == Some(true) {
        let m = f("power.battery", c, "Running on battery");
        out.push(
            match p.on_battery {
                None => m.why("The power source couldn't be read."),
                Some(true) => m
                    .s(CanImprove, "On battery")
                    .why("Laptops lower CPU and GPU power on battery. Plug in the charger while you play."),
                Some(false) => m.s(Ok, "Plugged in").why("The laptop is on mains power."),
            }
            .done(),
        );
    }

    let m = f("power.throttling", c, "CPU throttling under load");
    out.push(
        match p.throttled_under_load {
            None => m.why("Needs CPU clock sensors (coming with sensor support) and a recorded game session."),
            Some(true) => m
                .s(Problem, "Throttled in recent games")
                .why("The CPU slowed down under load, usually because of heat or a power limit. Clean the fans and vents and check the laptop is on a hard surface.")
                .guided(&[
                    "Make sure the vents aren't blocked and the fans aren't clogged with dust.",
                    "On a laptop, play on a hard, flat surface and plugged in.",
                    "If it keeps happening, check temperatures with your PC maker's tool.",
                ]),
            Some(false) => m.s(Ok, "Not seen").why("The CPU kept its speed in recent games."),
        }
        .done(),
    );

    let m = f("power.gameMode", c, "Game Mode").src(SRC_GAME_MODE);
    out.push(
        match p.game_mode {
            None => m.why("The Game Mode setting couldn't be read."),
            Some(true) => m.s(Ok, "On").why("Windows lowers background activity while a game runs."),
            Some(false) => m
                .s(CanImprove, "Off")
                .why("Game Mode is on by default. It stops Windows Update from installing drivers and showing restart notifications during play.")
                .repair(RepairId::GameMode),
        }
        .done(),
    );

    let m = f("power.hags", c, "Hardware-accelerated GPU scheduling").src(SRC_HAGS);
    out.push(
        match p.hags {
            None => m.why("Not reported (the GPU or driver may not support it)."),
            Some(on) => m
                .s(Info, yes_no(on))
                .why("Information only: the effect depends on the game and the GPU. Some features (like DLSS Frame Generation) need it on. Measure it in Benchmark Lab before deciding."),
        }
        .done(),
    );

    let win11 = x.security.windows_build.is_some_and(|b| b >= 22000);
    if win11 {
        let m = f("power.windowed", c, "Optimizations for windowed games").src(SRC_WINDOWED);
        out.push(
            match p.windowed_optimizations {
                None => m.why("The setting couldn't be read."),
                Some(true) => m.s(Ok, "On").why("DirectX 10 and 11 games in windowed or borderless mode use the lower-latency flip model."),
                Some(false) => m
                    .s(CanImprove, "Off")
                    .why("Turning it on lets DirectX 10 and 11 games in windowed or borderless mode use the flip model: lower latency, and needed for Auto HDR and variable refresh rate.")
                    .repair(RepairId::WindowedOptimizations),
            }
            .done(),
        );
    }
}

// --- B. Display ---------------------------------------------------------------------------------

fn display(x: &Facts, out: &mut Vec<Finding>) {
    let d = &x.display;
    let c = CheckCategory::Display;
    if d.displays.is_empty() {
        out.push(
            f("display.refresh", c, "Refresh rate")
                .why("No display information was reported.")
                .done(),
        );
    }
    for (i, s) in d.displays.iter().enumerate() {
        let id = if i == 0 {
            "display.refresh".to_string()
        } else {
            format!("display.refresh.{i}")
        };
        let m = f(&id, c, &format!("Refresh rate — {}", s.name)).src(SRC_REFRESH);
        out.push(
            if s.max_hz > s.hz {
                m.s(CanImprove, format!("{} Hz of {} Hz", s.hz, s.max_hz))
                    .why(format!(
                        "This display can run at {} Hz at {}×{}, but runs at {} Hz. A higher refresh rate makes motion smoother and lowers latency.",
                        s.max_hz, s.width, s.height, s.hz
                    ))
                    .repair(RepairId::RefreshRate)
            } else {
                m.s(Ok, format!("{} Hz", s.hz)).why("The display runs at its highest refresh rate for this resolution.")
            }
            .done(),
        );
    }

    if d.desktop == Some(true) && d.discrete_gpu == Some(true) {
        let on_igpu: Vec<_> = d
            .displays
            .iter()
            .filter(|s| s.on_integrated == Some(true))
            .map(|s| s.name.clone())
            .collect();
        let known = d.displays.iter().any(|s| s.on_integrated.is_some());
        let m = f("display.port", c, "Monitor cable plugged into the graphics card");
        out.push(
            if !known {
                m.why("Which GPU drives each display couldn't be read.")
            } else if on_igpu.is_empty() {
                m.s(Ok, "Graphics card").why("Your displays are connected to the graphics card.")
            } else {
                m.s(Problem, format!("Motherboard: {}", list(&on_igpu)))
                    .why("A monitor is plugged into the motherboard, so it's driven by the integrated graphics instead of your graphics card. Games on it can run much slower.")
                    .guided(&[
                        "Turn off the PC.",
                        "Move the monitor cable from the motherboard's video port to a port on the graphics card (lower down, usually horizontal).",
                        "Turn the PC back on.",
                    ])
            }
            .done(),
        );
    }

    if !d.games_on_integrated.is_empty() {
        out.push(
            f("display.gameGpu", c, "Games on the integrated GPU")
                .s(Problem, list(&d.games_on_integrated))
                .why("Recent sessions show these games rendering on the integrated GPU of this laptop instead of the faster one.")
                .page("library", None, "Set the high-performance GPU per game")
                .src(SRC_GPU_PREF)
                .done(),
        );
    }
}

// --- C. Memory ----------------------------------------------------------------------------------

/// The highest known memory speed in a part number, e.g. "CMK16GX4M2B3200C16" → 3200.
pub fn speed_in_part(part: &str) -> Option<u32> {
    let mut best = None;
    let b = part.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let j = (i..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
            if j - i == 4 {
                if let std::result::Result::Ok(v) = part[i..j].parse::<u32>() {
                    if RAM_SPEEDS.contains(&v) {
                        best = best.max(Some(v));
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    best
}

fn memory(x: &Facts, out: &mut Vec<Finding>) {
    let m = &x.memory;
    let c = CheckCategory::Memory;
    let speed = f("memory.speed", c, "Memory speed");
    let configured = m.modules.iter().filter_map(|r| r.configured_mts).min();
    out.push(
        match configured {
            None => speed.why("The memory speed couldn't be read."),
            Some(cfg) => {
                let rated = m
                    .modules
                    .iter()
                    .filter_map(|r| r.rated_mts.into_iter().chain(r.part_number.as_deref().and_then(speed_in_part)).max())
                    .min();
                match rated {
                    Some(r) if r as f64 > cfg as f64 * 1.05 => speed
                        .s(CanImprove, format!("{cfg} MT/s (module suggests up to {r})"))
                        .why("Your memory may be running below its rated speed. Many kits need XMP or EXPO turned on in the BIOS to reach it. This is worth checking, not certain: the part number is only a hint.")
                        .guided(&[
                            "Restart into the BIOS/UEFI setup (often Del or F2 during start-up).",
                            "Find the memory profile setting: XMP (Intel), EXPO or DOCP (AMD).",
                            "Choose the profile, save and restart. If the PC doesn't start properly, the BIOS reverts after a few tries; turn the profile off again.",
                        ]),
                    _ => speed.s(Ok, format!("{cfg} MT/s")).why("The memory runs at the speed it reports."),
                }
            }
        }
        .done(),
    );

    if x.display.desktop == Some(true) && m.modules.len() == 1 {
        out.push(
            f("memory.single", c, "Single memory module")
                .s(Info, "1 module")
                .why("Desktop CPUs use two memory channels. With one module only one is used, which can lower performance in CPU-heavy games. Adding a matching second module is the fix.")
                .done(),
        );
    }

    let pf = f("memory.pagefile", c, "Page file").src(SRC_PAGEFILE);
    out.push(
        match &m.page_file {
            None => pf.why("The page file setting couldn't be read."),
            Some(PageFile::Disabled) => pf
                .s(Problem, "Turned off")
                .why("Without a page file, games and apps can crash when memory runs out, even with plenty of RAM. Some \"FPS packs\" turn it off; it doesn't make games faster.")
                .repair(RepairId::Pagefile),
            Some(PageFile::SystemManaged) => pf.s(Ok, "System managed").why("Windows sizes the page file as needed."),
            Some(PageFile::Custom { mb }) => pf
                .s(Ok, format!("Custom, {mb} MB"))
                .why("A custom size is fine as long as it's large enough."),
        }
        .done(),
    );
}

// --- D. Storage ---------------------------------------------------------------------------------

fn storage(x: &Facts, out: &mut Vec<Finding>) {
    let s = &x.storage;
    let c = CheckCategory::Storage;
    if !s.games_on_hdd.is_empty() {
        out.push(
            f("storage.gamesOnHdd", c, "Games on a hard drive")
                .s(CanImprove, list(&s.games_on_hdd))
                .why("Hard drives load much more slowly than SSDs, which shows up as long loading screens and texture pop-in. Move the game with its launcher's own move feature (Steam, Epic and others have one).")
                .page("library", None, "See where your games are installed")
                .done(),
        );
    }

    for v in &s.volumes {
        if v.total_bytes == 0 {
            continue;
        }
        let pct = v.free_bytes as f64 / v.total_bytes as f64 * 100.0;
        let m = f(
            &format!("storage.free.{}", v.letter.trim_end_matches(':')),
            c,
            &format!("Free space on {}", v.letter),
        )
        .src(SRC_STORAGE);
        let value = format!("{} free ({pct:.0}%)", gb(v.free_bytes));
        out.push(
            if pct < FREE_PROBLEM_PCT {
                m.s(Problem, value).why("The drive is almost full. Windows needs free space for updates, the page file and game patches; a nearly full drive can also slow down.")
            } else if pct < FREE_LOW_PCT || v.free_bytes < FREE_LOW_BYTES {
                m.s(CanImprove, value).why("Free space is getting low. Game updates often need tens of GB of free space while they install.")
            } else {
                m.s(Ok, value).why("There's enough free space.")
            }
            .guided(&[
                "Open Settings → System → Storage and review the suggestions.",
                "Uninstall games you no longer play from their launcher.",
            ])
            .done(),
        );
        if let Some(h) = v.health {
            if h != DriveHealth::Healthy {
                out.push(
                    f(
                        &format!("storage.health.{}", v.letter.trim_end_matches(':')),
                        c,
                        &format!("Drive health of {}", v.letter),
                    )
                    .s(if h == DriveHealth::Unhealthy { Problem } else { CanImprove }, format!("{h:?}"))
                    .why(
                        "Windows reports a problem with this drive. Back up important files now and check the drive with its maker's tool.",
                    )
                    .done(),
                );
            }
        }
    }

    let t = f("storage.trim", c, "SSD TRIM").src(SRC_TRIM);
    out.push(
        match s.trim_enabled {
            None => t.why("The TRIM setting couldn't be read."),
            Some(true) => t
                .s(Ok, "On")
                .why("Windows tells SSDs which blocks are free, which keeps them fast."),
            Some(false) => t
                .s(Problem, "Off")
                .why("TRIM is off, so SSDs get slower over time as they fill up. It's on by default in Windows.")
                .repair(RepairId::Trim),
        }
        .done(),
    );

    let t = f("storage.temp", c, "Temporary files");
    out.push(
        match s.temp_bytes {
            None => t.why("The size of the temporary folders couldn't be read."),
            Some(b) if b >= TEMP_LARGE_BYTES => t
                .s(CanImprove, gb(b))
                .why("Temporary files take a lot of space. Storage Sense can remove the ones no app is using. Game folders, shader caches, browser data, Downloads and the Recycle Bin aren't touched.")
                .guided(&[
                    "Open Settings → System → Storage → Temporary files.",
                    "Tick only \"Temporary files\", review the size, and select Remove files.",
                ]),
            Some(b) => t.s(Ok, gb(b)).why("Temporary files don't take much space."),
        }
        .done(),
    );
}

// --- E. Drivers and software --------------------------------------------------------------------

fn age_days(x: &Facts, d: &DriverFact) -> Option<u64> {
    d.date_unix.map(|t| x.now_unix.saturating_sub(t) / DAY)
}

fn drivers(x: &Facts, out: &mut Vec<Finding>) {
    let d = &x.drivers;
    let c = CheckCategory::Drivers;
    let m = f("drivers.gpu", c, "Graphics driver age");
    out.push(
        match d.gpu.first() {
            None => m.why("No graphics driver was reported."),
            Some(g) => match age_days(x, g) {
                None => m.why("The driver date wasn't reported."),
                Some(days) if days > GPU_DRIVER_MAX_AGE_DAYS => m
                    .s(CanImprove, format!("{} — {} months old", g.name, days / 30))
                    .why("New GPU drivers often fix problems and improve performance in recent games. OTX never downloads or installs drivers; use your GPU maker's own app or website.")
                    .guided(&[
                        "NVIDIA: the NVIDIA app (nvidia.com/drivers).",
                        "AMD: AMD Software: Adrenalin Edition (amd.com/support).",
                        "Intel: Intel Driver & Support Assistant (intel.com/content/www/us/en/support/detect.html).",
                    ]),
                Some(days) => m.s(Ok, format!("{} — {} days old", g.name, days)).why("The graphics driver is recent."),
            },
        }
        .done(),
    );

    if let Some(n) = &d.network {
        if let Some(days) = age_days(x, n) {
            out.push(
                f("drivers.network", c, "Network driver age")
                    .s(Info, format!("{} — {} years old", n.name, days / 365))
                    .why("Information only. If you have connection drops, a newer driver from the PC or motherboard maker's website is worth trying.")
                    .done(),
            );
        }
    }

    out.push(
        if d.other_optimizers.is_empty() {
            f("drivers.optimizers", c, "Other optimizer tools").s(Ok, "None running").why("No other optimizer is running that could fight over the same settings.")
        } else {
            f("drivers.optimizers", c, "Other optimizer tools")
                .s(CanImprove, list(&d.other_optimizers))
                .why("Two optimizers can change the same settings back and forth, which makes results hard to judge. Consider using one at a time.")
        }
        .done(),
    );

    if !d.overlays.is_empty() {
        out.push(
            f("drivers.overlays", c, "Overlays running")
                .s(Info, list(&d.overlays))
                .why("Overlays are usually fine (most anti-cheats allow them), but some cost a little performance. Measure with and without in Benchmark Lab if you're unsure.")
                .page("benchmark", None, "Measure it")
                .done(),
        );
    }

    let m = f("drivers.startup", c, "Startup apps");
    out.push(
        match d.startup_apps {
            None => m.why("Startup apps couldn't be counted."),
            Some(n) if n > 10 => m
                .s(CanImprove, format!("{n} apps"))
                .why("Many apps start with Windows and keep running in the background.")
                .page("boost", Some("startup"), "Review startup apps"),
            Some(n) => m.s(Ok, format!("{n} apps")).why("Only a few apps start with Windows."),
        }
        .done(),
    );
}

// --- F. Leftovers from other "FPS packs" --------------------------------------------------------

fn leftovers(x: &Facts, out: &mut Vec<Finding>) {
    let l = &x.leftovers;
    let c = CheckCategory::Leftovers;
    let m = f("leftovers.tcpAutotuning", c, "TCP receive window auto-tuning").src(SRC_TCP);
    out.push(
        match l.tcp_autotuning.as_deref() {
            None => m.why("The setting couldn't be read."),
            Some("normal") => m.s(Ok, "Normal").why("Windows' default."),
            Some(v) => m
                .s(Problem, v.to_string())
                .why("Auto-tuning lets downloads use your full connection speed. Some tweak packs turn it off, which can slow downloads a lot without helping games.")
                .repair(RepairId::TcpAutotuning),
        }
        .done(),
    );

    let m = f("leftovers.platformclock", c, "Forced platform clock (useplatformclock)").src(SRC_BCD);
    out.push(
        match l.useplatformclock {
            None => m.why("The boot configuration couldn't be read."),
            Some(false) => m.s(Ok, "Not set").why("Windows chooses the timer itself (the default)."),
            Some(true) if l.bitlocker_os != Some(false) => m
                .s(Problem, "Set")
                .why("Forcing the platform clock (HPET) makes timing calls slower and often hurts frame pacing. BitLocker protects this drive (or its state is unknown), so OTX shows the steps instead of changing the boot configuration.")
                .guided(&[
                    "Make sure you have your BitLocker recovery key (aka.ms/myrecoverykey).",
                    "Open Terminal (Admin) and run: bcdedit /deletevalue useplatformclock",
                    "Restart the PC.",
                ]),
            Some(true) => m
                .s(Problem, "Set")
                .why("Forcing the platform clock (HPET) makes timing calls slower and often hurts frame pacing. Windows' default is to not set it.")
                .repair(RepairId::Platformclock),
        }
        .done(),
    );

    let m = f("leftovers.wuauserv", c, "Windows Update service").src(SRC_WU);
    out.push(
        match l.wuauserv_start.as_deref() {
            None => m.why("The service couldn't be read."),
            Some("disabled") => m
                .s(Problem, "Disabled")
                .why("Windows Update is turned off, so security fixes and driver updates don't arrive. To keep updates out of your games, use active hours and Game Mode instead.")
                .repair(RepairId::Wuauserv),
            Some(v) => m.s(Ok, format!("{}{}", v[..1].to_uppercase(), &v[1..])).why("Windows Update can run."),
        }
        .done(),
    );

    if !l.dns_servers.is_empty() {
        let m = f("leftovers.dns", c, "DNS servers");
        out.push(
            match l.dns_responding {
                None => m.why("The DNS servers couldn't be tested."),
                Some(true) => m.s(Ok, l.dns_servers.join(", ")).why("Your custom DNS servers answer."),
                Some(false) => m
                    .s(Problem, l.dns_servers.join(", "))
                    .why("The configured DNS servers didn't answer, so websites and game logins can fail or be slow. Note: DNS affects how fast connections start, not in-game ping.")
                    .repair(RepairId::DnsAuto),
            }
            .done(),
        );
    }

    if l.defender_off_by_policy == Some(true) {
        out.push(
            f("leftovers.defender", c, "Microsoft Defender turned off by policy")
                .s(Problem, "Off by policy")
                .why("A policy turns off Microsoft Defender, which some tweak packs do. OTX never changes security settings; open Windows Security to review it. If your PC is managed by work or school, ask the administrator.")
                .guided(&["Open Windows Security → Virus & threat protection.", "Follow the steps shown there to turn protection back on."])
                .src(SRC_DEFENDER)
                .done(),
        );
    }

    if !l.hosts_update_blocks.is_empty() {
        out.push(
            f("leftovers.hosts", c, "Hosts file blocks Microsoft updates")
                .s(Problem, list(&l.hosts_update_blocks))
                .why("Entries in the hosts file block Microsoft update servers. Information only: OTX doesn't edit the hosts file.")
                .guided(&[
                    r"Open Notepad as administrator and open C:\Windows\System32\drivers\etc\hosts.",
                    "Remove the lines that mention the domains listed here, and save.",
                ])
                .done(),
        );
    }

    if l.offloads_all_off == Some(true) {
        out.push(
            f("leftovers.offloads", c, "Network adapter offloads all turned off")
                .s(Info, "All off")
                .why("Every offload on the network adapter is off, which moves that work to the CPU. Information only: it's rarely helpful, but changing adapter settings can drop the connection, so OTX doesn't change it.")
                .done(),
        );
    }
}

// --- G. Security and anti-cheat readiness -------------------------------------------------------

fn security(x: &Facts, out: &mut Vec<Finding>) {
    let s = &x.security;
    let c = CheckCategory::Security;
    let m = f("security.secureBoot", c, "Secure Boot").src(SRC_SECURE_BOOT);
    out.push(
        match (s.secure_boot, s.uefi) {
            (_, Some(false)) => m
                .s(Problem, "Legacy BIOS mode")
                .why("The PC starts in legacy BIOS mode, so Secure Boot isn't available. Battlefield 6, Call of Duty: Black Ops 7, FACEIT and Riot Vanguard need Secure Boot. Switching to UEFI can need the disk converted; follow your PC maker's guide."),
            (None, _) => m.why("The Secure Boot state couldn't be read."),
            (Some(true), _) => m.s(Ok, "On").why("Needed by Battlefield 6, Call of Duty: Black Ops 7, FACEIT and Riot Vanguard."),
            (Some(false), _) => m
                .s(Problem, "Off")
                .why("Battlefield 6, Call of Duty: Black Ops 7, FACEIT and Riot Vanguard need Secure Boot. Turn it on in the BIOS/UEFI setup; OTX never changes firmware settings.")
                .guided(&[
                    "Restart into the BIOS/UEFI setup (often Del or F2).",
                    "Find Secure Boot (often under Boot or Security) and set it to Enabled. If it's greyed out, set the boot mode to UEFI first.",
                    "Save and restart. Your PC maker's guide has the exact steps.",
                ]),
        }
        .done(),
    );

    let m = f("security.tpm", c, "TPM 2.0").src(SRC_TPM);
    out.push(
        match (s.tpm_present, s.tpm_ready, s.tpm_version.as_deref()) {
            (None, _, _) => m.why("The TPM state couldn't be read."),
            (Some(false), _, _) => m
                .s(Problem, "Not found")
                .why("No TPM was found. Call of Duty: Black Ops 7, FACEIT and Riot Vanguard need TPM 2.0. Most PCs from 2016 on have one built into the CPU (Intel PTT or AMD fTPM) that can be turned on in the BIOS.")
                .guided(&["Restart into the BIOS/UEFI setup.", "Turn on Intel PTT or AMD fTPM (sometimes called Security Device Support).", "Save and restart."]),
            (Some(true), _, Some(v)) if !v.starts_with('2') => m
                .s(Problem, format!("TPM {v}"))
                .why("Games that need a TPM need version 2.0."),
            (Some(true), Some(false), _) => m
                .s(CanImprove, "Present, not ready")
                .why("The TPM is there but isn't ready for use. Open Windows Security → Device security → Security processor details to see what it needs."),
            (Some(true), _, v) => m.s(Ok, format!("TPM {}", v.unwrap_or("present"))).why("Needed by Call of Duty: Black Ops 7, FACEIT and Riot Vanguard."),
        }
        .src(SRC_FACEIT)
        .done(),
    );

    let m = f("security.memoryIntegrity", c, "VBS and Memory Integrity").src(SRC_HVCI);
    out.push(
        match (s.vbs_running, s.hvci_running) {
            (None, None) => m.why("The state couldn't be read."),
            (_, Some(true)) => m
                .s(Ok, "Running")
                .why("Memory Integrity protects Windows from malicious drivers and is required by Riot Vanguard's checks. Some guides suggest turning it off for a little FPS; OTX never does that, because it lowers security and some anti-cheats require it."),
            (vbs, _) => m
                .s(Info, if vbs == Some(true) { "VBS on, Memory Integrity off" } else { "Off" })
                .why("Riot Vanguard needs VBS with Memory Integrity (HVCI). Turn it on in Windows Security → Device security → Core isolation if a game asks for it. Some guides suggest keeping it off for a little FPS; OTX never changes it either way.")
                .guided(&["Open Windows Security → Device security → Core isolation details.", "Turn on Memory integrity and restart."]),
        }
        .done(),
    );

    let m = f("security.dma", c, "Kernel DMA Protection (IOMMU)").src(SRC_DMA);
    out.push(
        match s.dma_protection {
            None => m.why("Not reported on this PC."),
            Some(true) => m.s(Ok, "On").why("Riot Vanguard's checks need IOMMU."),
            Some(false) => m
                .s(Info, "Off")
                .why("Riot Vanguard's checks need IOMMU. It's turned on in the BIOS (Intel VT-d or AMD-Vi/IOMMU) where the hardware supports it."),
        }
        .done(),
    );

    let m = f("security.windows", c, "Windows version").src(SRC_VANGUARD);
    out.push(
        match (&s.windows_name, s.windows_build) {
            (Some(n), Some(b)) => {
                let dv = s.display_version.clone().unwrap_or_default();
                let value = format!("{n} {dv} (build {b})").replace("  ", " ");
                if b >= 26200 {
                    m.s(Ok, value).why("Meets Riot Vanguard's Windows 11 25H2 requirement.")
                } else if b >= 22000 {
                    m.s(Info, value).why("Riot Vanguard's Pre-Check needs Windows 11 25H2 or later. Windows Update offers it when your PC is ready.")
                } else {
                    m.s(Info, value).why("Windows 10. Riot Vanguard's Pre-Check needs Windows 11 25H2 or later, and Windows 10 gets security updates only through Extended Security Updates.")
                }
            }
            _ => m.why("The Windows version couldn't be read."),
        }
        .done(),
    );
}

/// Sources for the anti-cheat requirements shown in category G (Appendix D).
pub fn security_sources() -> [(&'static str, &'static str); 4] {
    [
        ("Battlefield 6 — Secure Boot", SRC_BF6),
        ("Black Ops 7 — TPM 2.0 and Secure Boot", SRC_BO7),
        ("FACEIT — Secure Boot and TPM 2.0", SRC_FACEIT),
        ("Riot Vanguard Pre-Check", SRC_VANGUARD),
    ]
}

// --- H. Network quick checks --------------------------------------------------------------------

fn network(x: &Facts, out: &mut Vec<Finding>) {
    let n = &x.network;
    let c = CheckCategory::Network;
    let m = f("network.link", c, "Connection type");
    out.push(
        match n.link {
            None => m.why("No active connection was reported."),
            Some(NetLink::Ethernet) => m.s(Ok, "Ethernet").why("A cable gives the steadiest ping."),
            Some(NetLink::Other) => m.s(Info, "Other").why("Information only."),
            Some(NetLink::WiFi) => {
                let band = n.wifi_band.clone().unwrap_or_else(|| "Wi-Fi".into());
                let sig = n.wifi_signal.map(|s| format!(", signal {s}%")).unwrap_or_default();
                let weak = n.wifi_signal.is_some_and(|s| s < WIFI_WEAK_SIGNAL);
                let slow_band = n.wifi_band.as_deref() == Some("2.4 GHz");
                if weak || slow_band {
                    m.s(CanImprove, format!("{band}{sig}"))
                        .why(if weak {
                            "The Wi-Fi signal is weak, which causes ping spikes and packet loss. Move closer to the router, or use a cable for games."
                        } else {
                            "2.4 GHz Wi-Fi is crowded and slower. If your router offers 5 GHz or 6 GHz, connect to that, or use a cable for games."
                        })
                        .page("network", None, "Test your connection")
                } else {
                    m.s(Ok, format!("{band}{sig}")).why("Wi-Fi works for games; a cable is still steadier.")
                }
            }
        }
        .done(),
    );

    let m = f("network.bufferbloat", c, "Bufferbloat (lag when the line is busy)");
    out.push(
        match n.bufferbloat_grade.as_deref() {
            None => m.why("No quality test has run yet.").page("network", None, "Run the quality test"),
            Some(g @ ("A+" | "A" | "B")) => m.s(Ok, format!("Grade {g}")).why("Ping stays steady when the connection is busy."),
            Some(g) => m
                .s(if g == "F" { Problem } else { CanImprove }, format!("Grade {g}"))
                .why("Ping rises a lot when someone downloads or streams. Router settings (SQM or Smart Queue) fix this best.")
                .page("network", None, "Open the Network Analyzer"),
        }
        .done(),
    );

    let m = f("network.deliveryOptimization", c, "Uploading updates to other PCs").src(SRC_DO);
    out.push(
        match n.do_internet_upload {
            None => m.why("The Delivery Optimization setting couldn't be read."),
            Some(false) => m.s(Ok, "Off").why("Windows doesn't upload updates to PCs on the internet."),
            Some(true) => m
                .s(CanImprove, "On")
                .why("Windows may upload updates to other PCs on the internet, which uses upload bandwidth. Turn it off in Settings → Windows Update → Advanced options → Delivery Optimization.")
                .guided(&[
                    "Open Settings → Windows Update → Advanced options → Delivery Optimization.",
                    "Turn off \"Allow downloads from other PCs\", or choose \"Devices on my local network\".",
                ]),
        }
        .done(),
    );

    if !n.uploaders.is_empty() {
        out.push(
            f("network.uploaders", c, "Background uploads")
                .s(Info, list(&n.uploaders))
                .why("These apps are uploading now. Uploads during play can raise ping.")
                .page("network", None, "See traffic per app")
                .done(),
        );
    }
}

// --- I. Latency (Experimental, deep scan only) --------------------------------------------------

fn latency(x: &Facts, out: &mut Vec<Finding>) {
    let l = &x.latency;
    if !l.ran && l.error.is_none() {
        return;
    }
    let mut m = f("latency.dpc", CheckCategory::Latency, "Driver latency (DPC/ISR)").src(SRC_LATENCYMON);
    m.0.experimental = true;
    let worst = l.drivers.first();
    out.push(
        if let Some(e) = &l.error {
            m.why(format!("The trace couldn't run: {e}"))
        } else if let Some(w) = worst {
            let top: Vec<String> = l.drivers.iter().take(3).map(|d| format!("{} {:.0} µs", d.driver, d.max_us)).collect();
            let why = format!(
                "For {} s OTX watched how long drivers keep the CPU busy (DPCs and ISRs). Long ones can cause audio crackle and stutter. Longest: {}. This is a short sample; for a longer test, LatencyMon shows the same numbers.",
                l.seconds,
                top.join(", ")
            );
            if w.max_us >= DPC_PROBLEM_US {
                m.s(Problem, format!("{} — {:.0} µs", w.driver, w.max_us))
                    .why(format!("{why} Updating or rolling back that driver is the usual fix."))
            } else if w.max_us >= DPC_HIGH_US {
                m.s(CanImprove, format!("{} — {:.0} µs", w.driver, w.max_us)).why(why)
            } else {
                m.s(Ok, format!("Longest {:.0} µs", w.max_us)).why(why)
            }
        } else {
            m.s(Ok, "No long calls").why(format!("For {} s no driver kept the CPU busy for long.", l.seconds))
        }
        .done(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn find<'a>(v: &'a [Finding], id: &str) -> &'a Finding {
        v.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("no finding {id}"))
    }
    fn has(v: &[Finding], id: &str) -> bool {
        v.iter().any(|f| f.id == id)
    }
    fn st(v: &[Finding], id: &str) -> CheckStatus {
        find(v, id).status
    }
    fn repair_of(v: &[Finding], id: &str) -> Option<RepairId> {
        match &find(v, id).fix {
            Some(Fix::Repair { id }) => Some(*id),
            _ => None,
        }
    }
    fn base() -> Facts {
        Facts {
            now_unix: NOW,
            ..Default::default()
        }
    }

    #[test]
    fn empty_facts_give_unknowns_without_fixes() {
        let v = evaluate(&base());
        assert!(!v.is_empty());
        for f in &v {
            if f.status == Unknown {
                assert!(f.fix.is_none(), "{} has a fix while Unknown", f.id);
                assert!(!f.why.is_empty(), "{} has no explanation", f.id);
            }
        }
        // Optional checks stay hidden when their facts are absent.
        for id in [
            "power.battery",
            "display.port",
            "memory.single",
            "leftovers.dns",
            "leftovers.defender",
            "latency.dpc",
            "power.windowed",
        ] {
            assert!(!has(&v, id), "{id} should be hidden");
        }
        let ids: std::collections::HashSet<_> = v.iter().map(|f| f.id.clone()).collect();
        assert_eq!(ids.len(), v.len(), "ids are unique");
    }

    #[test]
    fn power_plan_and_modern_standby() {
        let mut x = base();
        x.power.plan = Some(PlanKind::PowerSaver);
        let v = evaluate(&x);
        assert_eq!(st(&v, "power.plan"), Problem);
        assert_eq!(repair_of(&v, "power.plan"), Some(RepairId::PowerSaver));
        x.power.plan = Some(PlanKind::Balanced);
        assert_eq!(st(&evaluate(&x), "power.plan"), Ok);
        // Modern Standby: power modes, not plans.
        x.power.modern_standby = Some(true);
        x.power.power_mode = Some(PowerModeKind::BestEfficiency);
        let v = evaluate(&x);
        assert!(!has(&v, "power.plan"));
        assert_eq!(st(&v, "power.mode"), CanImprove);
    }

    #[test]
    fn battery_game_mode_hags_and_windowed() {
        let mut x = base();
        x.power.laptop = Some(true);
        x.power.on_battery = Some(true);
        x.power.game_mode = Some(false);
        x.power.hags = Some(true);
        x.power.windowed_optimizations = Some(false);
        x.security.windows_build = Some(19045);
        let v = evaluate(&x);
        assert_eq!(st(&v, "power.battery"), CanImprove);
        assert_eq!(repair_of(&v, "power.gameMode"), Some(RepairId::GameMode));
        assert_eq!(st(&v, "power.hags"), Info);
        assert!(!has(&v, "power.windowed"), "Windows 10 has no windowed optimizations");
        x.security.windows_build = Some(26100);
        assert_eq!(repair_of(&evaluate(&x), "power.windowed"), Some(RepairId::WindowedOptimizations));
    }

    #[test]
    fn refresh_rate_per_display() {
        let mut x = base();
        x.display.displays = vec![
            DisplayFact {
                device: "D1".into(),
                name: "Main".into(),
                width: 2560,
                height: 1440,
                hz: 60,
                max_hz: 165,
                primary: true,
                on_integrated: Some(false),
            },
            DisplayFact {
                device: "D2".into(),
                name: "Side".into(),
                width: 1920,
                height: 1080,
                hz: 60,
                max_hz: 60,
                primary: false,
                on_integrated: Some(true),
            },
        ];
        let v = evaluate(&x);
        assert_eq!(st(&v, "display.refresh"), CanImprove);
        assert_eq!(find(&v, "display.refresh").value, "60 Hz of 165 Hz");
        assert_eq!(repair_of(&v, "display.refresh"), Some(RepairId::RefreshRate));
        assert_eq!(st(&v, "display.refresh.1"), Ok);
        // Motherboard output only matters on desktops with a discrete GPU.
        assert!(!has(&v, "display.port"));
        x.display.desktop = Some(true);
        x.display.discrete_gpu = Some(true);
        let v = evaluate(&x);
        assert_eq!(st(&v, "display.port"), Problem);
        assert!(find(&v, "display.port").value.contains("Side"));
        x.display.games_on_integrated = vec!["Fortnite".into()];
        assert_eq!(st(&evaluate(&x), "display.gameGpu"), Problem);
    }

    #[test]
    fn memory_speed_is_only_a_hint() {
        assert_eq!(speed_in_part("CMK16GX4M2B3200C16"), Some(3200));
        assert_eq!(speed_in_part("F4-3600C16-8GVKC"), Some(3600));
        assert_eq!(speed_in_part("KF560C36-16"), None, "560 is not a 4-digit speed");
        assert_eq!(speed_in_part("M378A1K43CB2-CTD"), None);
        let mut x = base();
        x.memory.modules = vec![RamModule {
            capacity_mb: 8192,
            configured_mts: Some(2133),
            rated_mts: Some(2133),
            part_number: Some("CMK16GX4M2B3200C16".into()),
        }];
        x.display.desktop = Some(true);
        let v = evaluate(&x);
        let f = find(&v, "memory.speed");
        assert_eq!(f.status, CanImprove);
        assert!(f.why.contains("worth checking"), "phrased as a hint, never certain");
        assert!(matches!(f.fix, Some(Fix::Guided { .. })), "never automatic");
        assert_eq!(st(&v, "memory.single"), Info);
        x.memory.modules[0].configured_mts = Some(3200);
        assert_eq!(st(&evaluate(&x), "memory.speed"), Ok);
    }

    #[test]
    fn page_file() {
        let mut x = base();
        x.memory.page_file = Some(PageFile::Disabled);
        let v = evaluate(&x);
        assert_eq!(st(&v, "memory.pagefile"), Problem);
        assert_eq!(repair_of(&v, "memory.pagefile"), Some(RepairId::Pagefile));
        x.memory.page_file = Some(PageFile::SystemManaged);
        assert_eq!(st(&evaluate(&x), "memory.pagefile"), Ok);
    }

    #[test]
    fn free_space_thresholds() {
        let vol = |free_gb: u64, total_gb: u64| Volume {
            letter: "C:".into(),
            total_bytes: total_gb * GB,
            free_bytes: free_gb * GB,
            media: Media::Ssd,
            health: Some(DriveHealth::Healthy),
            system: true,
        };
        let mut x = base();
        for (free, total, want) in [(20, 1000, Problem), (80, 1000, CanImprove), (12, 100, CanImprove), (200, 1000, Ok)] {
            x.storage.volumes = vec![vol(free, total)];
            assert_eq!(st(&evaluate(&x), "storage.free.C"), want, "{free}/{total} GB");
        }
        x.storage.volumes[0].health = Some(DriveHealth::Warning);
        assert_eq!(st(&evaluate(&x), "storage.health.C"), CanImprove);
    }

    #[test]
    fn trim_temp_and_hdd_games() {
        let mut x = base();
        x.storage.trim_enabled = Some(false);
        x.storage.temp_bytes = Some(8 * GB);
        x.storage.games_on_hdd = vec!["Elden Ring".into()];
        let v = evaluate(&x);
        assert_eq!(repair_of(&v, "storage.trim"), Some(RepairId::Trim));
        assert_eq!(st(&v, "storage.temp"), CanImprove);
        assert!(find(&v, "storage.temp").why.contains("shader caches"), "says what is never deleted");
        assert_eq!(st(&v, "storage.gamesOnHdd"), CanImprove);
    }

    #[test]
    fn driver_age_and_tools() {
        let mut x = base();
        x.drivers.gpu = vec![DriverFact {
            name: "NVIDIA GeForce RTX 3070".into(),
            version: Some("31.0.15.5222".into()),
            date_unix: Some(NOW - 200 * DAY),
        }];
        x.drivers.other_optimizers = vec!["Razer Cortex".into()];
        x.drivers.overlays = vec!["Discord".into()];
        x.drivers.startup_apps = Some(14);
        let v = evaluate(&x);
        let g = find(&v, "drivers.gpu");
        assert_eq!(g.status, CanImprove);
        assert!(g.why.contains("never downloads or installs drivers"));
        assert_eq!(st(&v, "drivers.optimizers"), CanImprove);
        assert_eq!(st(&v, "drivers.overlays"), Info);
        assert_eq!(st(&v, "drivers.startup"), CanImprove);
        x.drivers.gpu[0].date_unix = Some(NOW - 30 * DAY);
        assert_eq!(st(&evaluate(&x), "drivers.gpu"), Ok);
    }

    #[test]
    fn leftovers_and_bitlocker_guard() {
        let mut x = base();
        x.leftovers.tcp_autotuning = Some("disabled".into());
        x.leftovers.useplatformclock = Some(true);
        x.leftovers.bitlocker_os = Some(false);
        x.leftovers.wuauserv_start = Some("disabled".into());
        x.leftovers.dns_servers = vec!["10.9.9.9".into()];
        x.leftovers.dns_responding = Some(false);
        x.leftovers.defender_off_by_policy = Some(true);
        x.leftovers.hosts_update_blocks = vec!["update.microsoft.com".into()];
        x.leftovers.offloads_all_off = Some(true);
        let v = evaluate(&x);
        assert_eq!(repair_of(&v, "leftovers.tcpAutotuning"), Some(RepairId::TcpAutotuning));
        assert_eq!(repair_of(&v, "leftovers.platformclock"), Some(RepairId::Platformclock));
        assert_eq!(repair_of(&v, "leftovers.wuauserv"), Some(RepairId::Wuauserv));
        assert_eq!(repair_of(&v, "leftovers.dns"), Some(RepairId::DnsAuto));
        // Information only, never an automatic change.
        for id in ["leftovers.defender", "leftovers.hosts", "leftovers.offloads"] {
            assert!(!matches!(find(&v, id).fix, Some(Fix::Repair { .. })), "{id}");
        }
        // BitLocker on, or unknown: guidance instead of a BCD change.
        for bl in [Some(true), None] {
            x.leftovers.bitlocker_os = bl;
            let v = evaluate(&x);
            assert!(
                matches!(find(&v, "leftovers.platformclock").fix, Some(Fix::Guided { .. })),
                "{bl:?}"
            );
        }
        x.leftovers.tcp_autotuning = Some("normal".into());
        x.leftovers.wuauserv_start = Some("manual".into());
        let v = evaluate(&x);
        assert_eq!(st(&v, "leftovers.tcpAutotuning"), Ok);
        assert_eq!(find(&v, "leftovers.wuauserv").value, "Manual");
    }

    #[test]
    fn security_never_offers_a_repair() {
        let mut x = base();
        x.security = SecurityFacts {
            uefi: Some(true),
            secure_boot: Some(false),
            tpm_present: Some(true),
            tpm_ready: Some(true),
            tpm_version: Some("1.2".into()),
            vbs_running: Some(false),
            hvci_running: Some(false),
            dma_protection: Some(false),
            windows_name: Some("Windows 11".into()),
            windows_build: Some(26100),
            display_version: Some("24H2".into()),
        };
        let v = evaluate(&x);
        assert_eq!(st(&v, "security.secureBoot"), Problem);
        assert_eq!(st(&v, "security.tpm"), Problem);
        assert_eq!(st(&v, "security.memoryIntegrity"), Info);
        assert!(find(&v, "security.memoryIntegrity").why.contains("OTX never changes it"));
        assert_eq!(st(&v, "security.windows"), Info);
        for f in v.iter().filter(|f| f.category == CheckCategory::Security) {
            assert!(!matches!(f.fix, Some(Fix::Repair { .. })), "{} must be read-only", f.id);
        }
        x.security.uefi = Some(false);
        assert_eq!(find(&evaluate(&x), "security.secureBoot").value, "Legacy BIOS mode");
        x.security.windows_build = Some(26200);
        x.security.hvci_running = Some(true);
        let v = evaluate(&x);
        assert_eq!(st(&v, "security.windows"), Ok);
        assert!(find(&v, "security.memoryIntegrity").why.contains("OTX never does that"));
    }

    #[test]
    fn network_checks() {
        let mut x = base();
        x.network.link = Some(NetLink::WiFi);
        x.network.wifi_band = Some("5 GHz".into());
        x.network.wifi_signal = Some(35);
        x.network.bufferbloat_grade = Some("F".into());
        x.network.do_internet_upload = Some(true);
        x.network.uploaders = vec!["OneDrive".into()];
        let v = evaluate(&x);
        assert_eq!(st(&v, "network.link"), CanImprove);
        assert_eq!(st(&v, "network.bufferbloat"), Problem);
        assert_eq!(st(&v, "network.deliveryOptimization"), CanImprove);
        assert_eq!(st(&v, "network.uploaders"), Info);
        x.network.wifi_signal = Some(90);
        x.network.wifi_band = Some("2.4 GHz".into());
        assert_eq!(st(&evaluate(&x), "network.link"), CanImprove);
        x.network.link = Some(NetLink::Ethernet);
        x.network.bufferbloat_grade = Some("A".into());
        let v = evaluate(&x);
        assert_eq!(st(&v, "network.link"), Ok);
        assert_eq!(st(&v, "network.bufferbloat"), Ok);
    }

    #[test]
    fn latency_only_in_deep_scans() {
        let mut x = base();
        assert!(!has(&evaluate(&x), "latency.dpc"));
        x.latency = LatencyFacts {
            ran: true,
            error: None,
            seconds: 60,
            drivers: vec![
                DriverLatency {
                    driver: "ndis.sys".into(),
                    max_us: 1450.0,
                    total_ms: 80.0,
                },
                DriverLatency {
                    driver: "dxgkrnl.sys".into(),
                    max_us: 300.0,
                    total_ms: 40.0,
                },
            ],
        };
        let v = evaluate(&x);
        let f = find(&v, "latency.dpc");
        assert_eq!(f.status, Problem);
        assert!(f.experimental);
        assert!(f.why.contains("LatencyMon"));
        x.latency.drivers[0].max_us = 200.0;
        assert_eq!(st(&evaluate(&x), "latency.dpc"), Ok);
        x.latency = LatencyFacts {
            ran: false,
            error: Some("needs the Core service".into()),
            ..Default::default()
        };
        assert_eq!(st(&evaluate(&x), "latency.dpc"), Unknown);
    }

    #[test]
    fn repairs_catalogue() {
        let all = repairs();
        assert_eq!(all.len(), 10);
        // Only the platform clock repair is Moderate, so "Fix all safe items" never touches BCD.
        let not_safe: Vec<_> = all.iter().filter(|r| !r.safe_documented()).map(|r| r.id).collect();
        assert_eq!(not_safe, vec![RepairId::Platformclock]);
        assert!(repair(RepairId::Pagefile).reboot && repair(RepairId::Platformclock).reboot);
        assert!(repair(RepairId::RefreshRate).user_scope);
    }

    #[test]
    fn merge_fills_only_missing_facts() {
        let mut core = base();
        core.power.plan = Some(PlanKind::Balanced);
        let mut app = Facts::default();
        app.power.plan = Some(PlanKind::PowerSaver);
        app.power.game_mode = Some(true);
        app.network.uploaders = vec!["Steam".into()];
        core.merge(app);
        assert_eq!(core.power.plan, Some(PlanKind::Balanced));
        assert_eq!(core.power.game_mode, Some(true));
        assert_eq!(core.network.uploaders, vec!["Steam".to_string()]);
        assert_eq!(core.now_unix, NOW);
    }

    #[test]
    fn wording_follows_the_honesty_rules() {
        // A fully populated "bad" PC: nothing may promise FPS or call standby memory wasted.
        let mut x = base();
        x.power.plan = Some(PlanKind::PowerSaver);
        x.power.game_mode = Some(false);
        x.memory.page_file = Some(PageFile::Disabled);
        x.storage.trim_enabled = Some(false);
        x.leftovers.tcp_autotuning = Some("disabled".into());
        let text: String = evaluate(&x).iter().map(|f| format!("{} {} {}", f.title, f.value, f.why)).collect();
        for banned in ["more FPS", "FPS boost", "guarantee", "wasted", "unlock"] {
            assert!(!text.to_lowercase().contains(&banned.to_lowercase()), "contains {banned:?}");
        }
        let json = serde_json::to_string(&evaluate(&x)).unwrap();
        assert!(json.contains("\"kind\":\"repair\""));
    }
}
