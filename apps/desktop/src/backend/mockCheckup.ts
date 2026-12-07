/** Browser-preview PC Checkup (Step 7): a sample PC with a few leftovers from an "FPS pack".
 *  The real findings come from `otx_checkup::evaluate` in Rust; these are sample data only. */
import type { CheckupReport } from "./generated/CheckupReport";
import type { Facts } from "./generated/Facts";
import type { Finding } from "./generated/Finding";
import type { Repair } from "./generated/Repair";
import type { RepairId } from "./generated/RepairId";

const REPAIRS: Repair[] = [
  { id: "tcpAutotuning", title: "TCP receive window auto-tuning back to normal", risk: "safe", documented: true, reboot: false, userScope: false, explain: "Sets the TCP auto-tuning level to Windows' default (normal). Undo restores the previous level." },
  { id: "trim", title: "Re-enable SSD TRIM", risk: "safe", documented: true, reboot: false, userScope: false, explain: "Sets DisableDeleteNotification to 0 (Windows' default), so SSDs are told which blocks are free." },
  { id: "pagefile", title: "System-managed page file", risk: "safe", documented: true, reboot: true, userScope: false, explain: "Lets Windows size the page file on the system drive. Takes effect after a restart." },
  { id: "platformclock", title: "Remove the forced platform clock", risk: "moderate", documented: true, reboot: true, userScope: false, explain: "Deletes the useplatformclock value from the boot configuration (Windows' default is to not have it). A restore point is created first. Takes effect after a restart." },
  { id: "wuauserv", title: "Windows Update service back to its default start type", risk: "safe", documented: true, reboot: false, userScope: false, explain: "Sets the Windows Update service to Manual (trigger start), the Windows 10 and 11 default." },
  { id: "dnsAuto", title: "Automatic DNS", risk: "safe", documented: true, reboot: false, userScope: false, explain: "The configured DNS servers didn't answer. Switches the active adapter back to the DNS servers your network provides." },
  { id: "refreshRate", title: "Use the monitor's highest refresh rate", risk: "safe", documented: true, reboot: false, userScope: true, explain: "Switches the display to its highest refresh rate at the current resolution. If you don't confirm within 15 seconds, the old mode comes back." },
  { id: "powerSaver", title: "Leave the Power saver plan", risk: "safe", documented: true, reboot: false, userScope: false, explain: "Switches the active power plan from Power saver to Balanced." },
  { id: "gameMode", title: "Turn on Game Mode", risk: "safe", documented: true, reboot: false, userScope: true, explain: "Turns on Windows Game Mode (the Windows default), which lowers background activity while a game runs." },
  { id: "windowedOptimizations", title: "Turn on optimizations for windowed games", risk: "safe", documented: true, reboot: false, userScope: true, explain: "DirectX 10 and 11 games in windowed or borderless mode use the flip model (lower latency; needed for Auto HDR and VRR). Other graphics settings are kept. Restart the game afterwards." },
];

type F = Omit<Finding, "source" | "experimental" | "fix"> & Partial<Pick<Finding, "source" | "experimental" | "fix">>;
const f = (x: F): Finding => ({ source: null, experimental: false, fix: null, ...x });
const repair = (id: RepairId) => ({ kind: "repair" as const, id });

/** The sample PC before any repair. `fixed` repairs show their "after" state. */
function findings(deep: boolean, fixed: Set<RepairId>): Finding[] {
  const done = (id: RepairId) => fixed.has(id);
  const list: Finding[] = [
    f({ id: "power.plan", category: "power", title: "Power plan", status: done("powerSaver") ? "ok" : "problem", value: done("powerSaver") ? "Balanced" : "Power saver", why: done("powerSaver") ? "The active plan doesn't hold the CPU back." : "Power saver caps CPU speed to save energy, which can make games stutter.", fix: done("powerSaver") ? null : repair("powerSaver") }),
    f({ id: "power.throttling", category: "power", title: "CPU throttling under load", status: "unknown", value: "Not reported", why: "Needs CPU clock sensors (coming with sensor support) and a recorded game session." }),
    f({ id: "power.gameMode", category: "power", title: "Game Mode", status: done("gameMode") ? "ok" : "canImprove", value: done("gameMode") ? "On" : "Off", why: "Game Mode is on by default. It stops Windows Update from installing drivers and showing restart notifications during play.", fix: done("gameMode") ? null : repair("gameMode") }),
    f({ id: "power.hags", category: "power", title: "Hardware-accelerated GPU scheduling", status: "info", value: "On", why: "Information only: the effect depends on the game and the GPU. Some features (like DLSS Frame Generation) need it on. Measure it in Benchmark Lab before deciding." }),
    f({ id: "power.windowed", category: "power", title: "Optimizations for windowed games", status: done("windowedOptimizations") ? "ok" : "canImprove", value: done("windowedOptimizations") ? "On" : "Off", why: "Turning it on lets DirectX 10 and 11 games in windowed or borderless mode use the flip model: lower latency, and needed for Auto HDR and variable refresh rate.", fix: done("windowedOptimizations") ? null : repair("windowedOptimizations") }),
    f({ id: "display.refresh", category: "display", title: "Refresh rate — Generic PnP Monitor (DISPLAY1)", status: done("refreshRate") ? "ok" : "canImprove", value: done("refreshRate") ? "144 Hz" : "60 Hz of 144 Hz", why: done("refreshRate") ? "The display runs at its highest refresh rate for this resolution." : "This display can run at 144 Hz at 1920×1080, but runs at 60 Hz. A higher refresh rate makes motion smoother and lowers latency.", fix: done("refreshRate") ? null : repair("refreshRate") }),
    f({ id: "display.port", category: "display", title: "Monitor cable plugged into the graphics card", status: "ok", value: "Graphics card", why: "Your displays are connected to the graphics card." }),
    f({ id: "memory.speed", category: "memory", title: "Memory speed", status: "canImprove", value: "2133 MT/s (module suggests up to 3200)", why: "Your memory may be running below its rated speed. Many kits need XMP or EXPO turned on in the BIOS to reach it. This is worth checking, not certain: the part number is only a hint.", fix: { kind: "guided", steps: ["Restart into the BIOS/UEFI setup (often Del or F2 during start-up).", "Find the memory profile setting: XMP (Intel), EXPO or DOCP (AMD).", "Choose the profile, save and restart. If the PC doesn't start properly, the BIOS reverts after a few tries; turn the profile off again."] } }),
    f({ id: "memory.pagefile", category: "memory", title: "Page file", status: done("pagefile") ? "ok" : "problem", value: done("pagefile") ? "System managed (after restart)" : "Turned off", why: "Without a page file, games and apps can crash when memory runs out, even with plenty of RAM. Some \"FPS packs\" turn it off; it doesn't make games faster.", fix: done("pagefile") ? null : repair("pagefile"), source: "https://learn.microsoft.com/troubleshoot/windows-client/performance/introduction-to-the-page-file" }),
    f({ id: "storage.gamesOnHdd", category: "storage", title: "Games on a hard drive", status: "canImprove", value: "Elden Ring", why: "Hard drives load much more slowly than SSDs, which shows up as long loading screens and texture pop-in. Move the game with its launcher's own move feature (Steam, Epic and others have one).", fix: { kind: "page", page: "library", tab: null, label: "See where your games are installed" } }),
    f({ id: "storage.free.C", category: "storage", title: "Free space on C:", status: "canImprove", value: "41.2 GB free (8%)", why: "Free space is getting low. Game updates often need tens of GB of free space while they install.", fix: { kind: "guided", steps: ["Open Settings → System → Storage and review the suggestions.", "Uninstall games you no longer play from their launcher."] } }),
    f({ id: "storage.trim", category: "storage", title: "SSD TRIM", status: done("trim") ? "ok" : "problem", value: done("trim") ? "On" : "Off", why: done("trim") ? "Windows tells SSDs which blocks are free, which keeps them fast." : "TRIM is off, so SSDs get slower over time as they fill up. It's on by default in Windows.", fix: done("trim") ? null : repair("trim") }),
    f({ id: "storage.temp", category: "storage", title: "Temporary files", status: "ok", value: "1.8 GB", why: "Temporary files don't take much space." }),
    f({ id: "drivers.gpu", category: "drivers", title: "Graphics driver age", status: "canImprove", value: "NVIDIA GeForce RTX 3070 — 8 months old", why: "New GPU drivers often fix problems and improve performance in recent games. OTX never downloads or installs drivers; use your GPU maker's own app or website.", fix: { kind: "guided", steps: ["NVIDIA: the NVIDIA app (nvidia.com/drivers).", "AMD: AMD Software: Adrenalin Edition (amd.com/support).", "Intel: Intel Driver & Support Assistant."] } }),
    f({ id: "drivers.optimizers", category: "drivers", title: "Other optimizer tools", status: "ok", value: "None running", why: "No other optimizer is running that could fight over the same settings." }),
    f({ id: "drivers.overlays", category: "drivers", title: "Overlays running", status: "info", value: "Discord (its in-game overlay may be on)", why: "Overlays are usually fine (most anti-cheats allow them), but some cost a little performance. Measure with and without in Benchmark Lab if you're unsure.", fix: { kind: "page", page: "benchmark", tab: null, label: "Measure it" } }),
    f({ id: "drivers.startup", category: "drivers", title: "Startup apps", status: "canImprove", value: "13 apps", why: "Many apps start with Windows and keep running in the background.", fix: { kind: "page", page: "boost", tab: "startup", label: "Review startup apps" } }),
    f({ id: "leftovers.tcpAutotuning", category: "leftovers", title: "TCP receive window auto-tuning", status: done("tcpAutotuning") ? "ok" : "problem", value: done("tcpAutotuning") ? "Normal" : "disabled", why: done("tcpAutotuning") ? "Windows' default." : "Auto-tuning lets downloads use your full connection speed. Some tweak packs turn it off, which can slow downloads a lot without helping games.", fix: done("tcpAutotuning") ? null : repair("tcpAutotuning") }),
    f({ id: "leftovers.platformclock", category: "leftovers", title: "Forced platform clock (useplatformclock)", status: done("platformclock") ? "ok" : "problem", value: done("platformclock") ? "Not set (after restart)" : "Set", why: "Forcing the platform clock (HPET) makes timing calls slower and often hurts frame pacing. Windows' default is to not set it.", fix: done("platformclock") ? null : repair("platformclock") }),
    f({ id: "leftovers.wuauserv", category: "leftovers", title: "Windows Update service", status: done("wuauserv") ? "ok" : "problem", value: done("wuauserv") ? "Manual" : "Disabled", why: done("wuauserv") ? "Windows Update can run." : "Windows Update is turned off, so security fixes and driver updates don't arrive. To keep updates out of your games, use active hours and Game Mode instead.", fix: done("wuauserv") ? null : repair("wuauserv") }),
    f({ id: "security.secureBoot", category: "security", title: "Secure Boot", status: "ok", value: "On", why: "Needed by Battlefield 6, Call of Duty: Black Ops 7, FACEIT and Riot Vanguard." }),
    f({ id: "security.tpm", category: "security", title: "TPM 2.0", status: "ok", value: "TPM 2.0", why: "Needed by Call of Duty: Black Ops 7, FACEIT and Riot Vanguard.", source: "https://support.faceit.com/hc/en-us/articles/9394666828188" }),
    f({ id: "security.memoryIntegrity", category: "security", title: "VBS and Memory Integrity", status: "ok", value: "Running", why: "Memory Integrity protects Windows from malicious drivers and is required by Riot Vanguard's checks. Some guides suggest turning it off for a little FPS; OTX never does that, because it lowers security and some anti-cheats require it." }),
    f({ id: "security.dma", category: "security", title: "Kernel DMA Protection (IOMMU)", status: "unknown", value: "Not reported", why: "Not reported on this PC." }),
    f({ id: "security.windows", category: "security", title: "Windows version", status: "info", value: "Windows 11 24H2 (build 26100)", why: "Riot Vanguard's Pre-Check needs Windows 11 25H2 or later. Windows Update offers it when your PC is ready.", source: "https://www.riotgames.com/en/news/vanguard-on-demand" }),
    f({ id: "network.link", category: "network", title: "Connection type", status: "canImprove", value: "2.4 GHz, signal 62%", why: "2.4 GHz Wi-Fi is crowded and slower. If your router offers 5 GHz or 6 GHz, connect to that, or use a cable for games.", fix: { kind: "page", page: "network", tab: null, label: "Test your connection" } }),
    f({ id: "network.bufferbloat", category: "network", title: "Bufferbloat (lag when the line is busy)", status: "unknown", value: "Not reported", why: "No quality test has run yet." }),
    f({ id: "network.deliveryOptimization", category: "network", title: "Uploading updates to other PCs", status: "ok", value: "Off", why: "Windows doesn't upload updates to PCs on the internet." }),
  ];
  if (deep) {
    list.push(
      f({ id: "latency.dpc", category: "latency", title: "Driver latency (DPC/ISR)", status: "canImprove", value: "ndis.sys — 640 µs", experimental: true, why: "For 60 s OTX watched how long drivers keep the CPU busy (DPCs and ISRs). Long ones can cause audio crackle and stutter. Longest: ndis.sys 640 µs, nvlddmkm.sys 310 µs, dxgkrnl.sys 120 µs. This is a short sample; for a longer test, LatencyMon shows the same numbers.", source: "https://www.resplendence.com/latencymon" }),
    );
  }
  return list;
}

const FACTS: Facts = {
  nowUnix: 0,
  power: { plan: "powerSaver", planName: "Power saver", modernStandby: false, powerMode: null, laptop: false, onBattery: false, throttledUnderLoad: null, gameMode: false, hags: true, windowedOptimizations: false },
  display: {
    displays: [{ device: "\\\\.\\DISPLAY1", name: "Generic PnP Monitor (DISPLAY1)", width: 1920, height: 1080, hz: 60, maxHz: 144, primary: true, onIntegrated: false }],
    desktop: true,
    discreteGpu: true,
    gamesOnIntegrated: [],
  },
  memory: { modules: [], pageFile: { kind: "disabled" } },
  storage: { volumes: [], gamesOnHdd: ["Elden Ring"], trimEnabled: false, tempBytes: 1.8e9 },
  drivers: { gpu: [], network: null, otherOptimizers: [], overlays: ["Discord"], startupApps: 13 },
  leftovers: { tcpAutotuning: "disabled", useplatformclock: true, bitlockerOs: false, wuauservStart: "disabled", dnsServers: [], dnsResponding: null, defenderOffByPolicy: false, hostsUpdateBlocks: [], offloadsAllOff: null },
  security: { uefi: true, secureBoot: true, tpmPresent: true, tpmReady: true, tpmVersion: "2.0", vbsRunning: true, hvciRunning: true, dmaProtection: null, windowsName: "Windows 11", windowsBuild: 26100, displayVersion: "24H2" },
  network: { link: "wiFi", wifiBand: "2.4 GHz", wifiSignal: 62, bufferbloatGrade: null, doInternetUpload: false, uploaders: [] },
  latency: { ran: false, error: null, seconds: 60, drivers: [] },
};

export function mockCheckupReport(deep: boolean, fixed: Set<RepairId>): CheckupReport {
  const now = Math.floor(Date.now() / 1000);
  return { finishedUnix: now, deep, durationMs: deep ? 64_200 : 3_900, findings: findings(deep, fixed), facts: { ...FACTS, nowUnix: now }, repairs: REPAIRS };
}

export function mockRepair(id: RepairId): Repair {
  return REPAIRS.find((r) => r.id === id)!;
}
