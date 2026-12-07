/** Static seed data for the MockBackend. Realistic, but every value here is FAKE preview data.
 *  The UI shows a "Preview data" chip while the mock backend is active. */
import { DEFAULT_PROFILE } from "../store/profiles";
import type {
  Adapter,
  ChangeRecord,
  CommunityEntry,
  DnsServer,
  Game,
  GameProfile,
  ProcessGroup,
  ShaperRule,
  SystemInfo,
  SystemSnapshot,
  TuneFinding,
  Tweak,
} from "./types";

export const MOCK_SYSTEM: SystemSnapshot = {
  source: "mock",
  startupApps: 11,
  info: {
    os: { name: "Windows 11", build: 26100, ubr: 2314, displayVersion: "24H2", edition: "Core", supported: true },
    cpu: { model: "Intel Core i7-12700H", cores: 14, threads: 20, hybrid: true, performanceCores: 6, efficiencyCores: 8 },
    gpus: [
      { name: "NVIDIA GeForce RTX 3060 Laptop GPU", vendor: "nvidia", dedicatedVramMb: 6144, integrated: false, driverVersion: "32.0.15.6614" },
      { name: "Intel Iris Xe Graphics", vendor: "intel", dedicatedVramMb: 128, integrated: true, driverVersion: "31.0.101.5592" },
    ],
    ramMb: 15_872,
    disk: { model: "NVMe SSD 1 TB", kind: "nvme", systemDrive: "C:" },
    power: { formFactor: "laptop", onBattery: false, batterySaver: false, batteryPercent: 86, plan: "balanced" },
    network: { kind: "wifi", name: "Wi-Fi", description: "Intel Wi-Fi 6 AX201", linkMbps: 866 },
    startupAppsMachine: 4,
    antiCheats: [
      { name: "Riot Vanguard", service: "vgc", kernelDriver: false, running: true },
      { name: "Easy Anti-Cheat (EOS)", service: "EasyAntiCheat_EOS", kernelDriver: false, running: false },
    ],
    unavailable: [],
  },
};

const defaultProfile = (over: Partial<GameProfile> = {}): GameProfile => ({
  ...DEFAULT_PROFILE,
  tweakPreset: "high",
  ramCleanOnLaunch: true,
  cpuPriority: "high",
  cpuSets: "auto",
  ioPriority: "normal",
  gpuPreference: "high-performance",
  disableFullscreenOptimizations: false,
  networkProfile: "focus",
  backgroundApps: ["OneDrive.exe", "msedge.exe", "Spotify.exe"],
  ...over,
});

const DAY = 86_400_000;
const now = Date.now();

export const MOCK_GAMES: Game[] = [
  { id: "valorant", name: "Valorant", launcher: "riot", exe: "VALORANT-Win64-Shipping.exe", installPath: "C:\\Riot Games\\VALORANT", sizeGB: 38.2, lastPlayed: now - 0.2 * DAY, tint: "255 70 85", antiCheat: "Riot Vanguard", engine: "unreal", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile() },
  { id: "fortnite", name: "Fortnite", launcher: "epic", exe: "FortniteClient-Win64-Shipping.exe", installPath: "C:\\Program Files\\Epic Games\\Fortnite", sizeGB: 92.6, lastPlayed: now - 1.5 * DAY, tint: "140 108 255", antiCheat: "Easy Anti-Cheat", engine: "unreal", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile({ disableFullscreenOptimizations: true }) },
  { id: "cod", name: "Call of Duty", launcher: "battlenet", exe: "cod.exe", installPath: "D:\\Games\\Call of Duty", sizeGB: 148.4, lastPlayed: now - 4 * DAY, tint: "170 210 90", antiCheat: "Ricochet", engine: "other", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile() },
  { id: "cs2", name: "Counter-Strike 2", launcher: "steam", exe: "cs2.exe", installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Counter-Strike Global Offensive", sizeGB: 33.1, lastPlayed: now - 2 * DAY, tint: "255 176 32", antiCheat: "VAC", engine: "source", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile() },
  { id: "apex", name: "Apex Legends", launcher: "steam", exe: "r5apex.exe", installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Apex Legends", sizeGB: 71.0, lastPlayed: null, tint: "255 90 60", antiCheat: "Easy Anti-Cheat", engine: "source", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile() },
  { id: "lol", name: "League of Legends", launcher: "riot", exe: "League of Legends.exe", installPath: "C:\\Riot Games\\League of Legends", sizeGB: 21.4, lastPlayed: now - 7 * DAY, tint: "45 226 255", antiCheat: "Riot Vanguard", engine: "other", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile({ cpuPriority: "above" }) },
  { id: "gtav", name: "Grand Theft Auto V", launcher: "steam", exe: "GTA5.exe", installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Grand Theft Auto V", sizeGB: 105.3, lastPlayed: now - 12 * DAY, tint: "90 200 120", antiCheat: "BattlEye", engine: "other", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile() },
  { id: "minecraft", name: "Minecraft", launcher: "xbox", exe: "javaw.exe", installPath: "C:\\XboxGames\\Minecraft Launcher", sizeGB: 1.2, lastPlayed: now - 3 * DAY, tint: "110 200 90", antiCheat: null, engine: "other", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile({ networkProfile: "none" }) },
  { id: "fc26", name: "EA SPORTS FC 26", launcher: "ea", exe: "FC26.exe", installPath: "D:\\EA Games\\EA SPORTS FC 26", sizeGB: 52.0, lastPlayed: null, tint: "60 200 140", antiCheat: "EA Javelin Anti-Cheat", engine: "other", canPlay: false, launchNote: "Start it from the EA app: it has no documented launch command.", hasArt: false, profile: defaultProfile() },
  { id: "roblox", name: "Roblox", launcher: "manual", exe: "RobloxPlayerBeta.exe", installPath: "C:\\Users\\Player\\AppData\\Local\\Roblox", sizeGB: 0.9, lastPlayed: now - 5 * DAY, tint: "235 235 245", antiCheat: "Hyperion", engine: "other", canPlay: true, launchNote: null, hasArt: false, profile: defaultProfile({ cpuPriority: "above" }) },
];

/** Mock-only process record; converted to the protocol ProcessGroup by MockBackend. */
export interface Proc {
  id: string;
  name: string;
  exe: string;
  category: ProcessGroup["category"];
  pids: number[];
  gpuEngine: string;
  wsMB: number;
  privateMB: number;
  commitMB: number;
  protected: boolean;
  publisher: string;
  signed: boolean;
  description: string;
  path: string;
  startup: boolean;
  safeToClose: "yes" | "no" | "caution";
  priority: "idle" | "belowNormal" | "normal" | "aboveNormal" | "high";
  eco: boolean;
  base: { cpu: number; gpu: number; disk: number; down: number; up: number };
}

const p = (
  id: string,
  name: string,
  exe: string,
  category: ProcessGroup["category"],
  base: Proc["base"],
  mem: [number, number],
  meta: Partial<Proc> = {},
): Proc => ({
  id,
  name,
  exe,
  category,
  pids: meta.pids ?? [1000 + Math.floor(Math.random() * 30000)],
  gpuEngine: base.gpu > 0 ? "3D" : "-",
  wsMB: mem[0],
  privateMB: mem[1],
  commitMB: Math.round(mem[1] * 1.1),
  protected: false,
  publisher: "Unknown",
  signed: true,
  description: "",
  path: "",
  startup: false,
  safeToClose: "caution",
  priority: "normal",
  eco: false,
  base,
  ...meta,
});

export const MOCK_PROCESSES: Proc[] = [
  p("discord", "Discord", "Discord.exe", "background", { cpu: 1.8, gpu: 0.6, disk: 20, down: 64, up: 48 }, [612, 420], { pids: [4120, 4188, 4402, 5530, 5612], publisher: "Discord Inc.", description: "Voice and text chat. Keeps full network in Focus mode so voice chat keeps working.", path: "C:\\Users\\Player\\AppData\\Local\\Discord\\app-1.0.9200\\Discord.exe", startup: true, safeToClose: "yes" }),
  p("msedge", "Microsoft Edge", "msedge.exe", "browser", { cpu: 3.4, gpu: 2.1, disk: 60, down: 380, up: 22 }, [1480, 1120], { pids: [7012, 7044, 7090, 7166, 7230, 7301, 7380, 7412], publisher: "Microsoft Corporation", description: "Web browser. Open tabs, especially video, use CPU, GPU and memory.", path: "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe", startup: true, safeToClose: "yes" }),
  p("chrome", "Google Chrome", "chrome.exe", "browser", { cpu: 4.9, gpu: 3.4, disk: 90, down: 920, up: 40 }, [2210, 1840], { pids: [8800, 8812, 8840, 8901, 8977, 9010, 9050, 9120, 9180, 9240], publisher: "Google LLC", description: "Web browser with many child processes (one per tab or extension).", path: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", safeToClose: "yes" }),
  p("steam", "Steam", "steam.exe", "launcher", { cpu: 0.9, gpu: 0.2, disk: 2400, down: 18500, up: 120 }, [380, 260], { pids: [3010, 3090, 3104], publisher: "Valve Corp.", description: "Game launcher. It is downloading an update right now, which uses most of the bandwidth.", path: "C:\\Program Files (x86)\\Steam\\steam.exe", startup: true, safeToClose: "caution" }),
  p("riot", "Riot Client", "RiotClientServices.exe", "launcher", { cpu: 0.6, gpu: 0.1, disk: 8, down: 12, up: 6 }, [240, 180], { publisher: "Riot Games, Inc.", description: "Riot launcher. Needed to start Valorant and League of Legends.", path: "C:\\Riot Games\\Riot Client\\RiotClientServices.exe", safeToClose: "no" }),
  p("onedrive", "OneDrive", "OneDrive.exe", "background", { cpu: 0.7, gpu: 0, disk: 640, down: 40, up: 2600 }, [160, 110], { publisher: "Microsoft Corporation", description: "Cloud file sync. Uploads can raise ping through bufferbloat; it can be paused during games.", path: "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe", startup: true, safeToClose: "yes" }),
  p("spotify", "Spotify", "Spotify.exe", "background", { cpu: 1.1, gpu: 0.3, disk: 30, down: 320, up: 4 }, [420, 300], { pids: [6110, 6150, 6188], publisher: "Spotify AB", description: "Music streaming.", path: "C:\\Users\\Player\\AppData\\Roaming\\Spotify\\Spotify.exe", startup: true, safeToClose: "yes" }),
  p("searchindexer", "Windows Search", "SearchIndexer.exe", "system", { cpu: 0.8, gpu: 0, disk: 900, down: 0, up: 0 }, [92, 60], { publisher: "Microsoft Windows", description: "Indexes files for Start menu search. Can cause disk activity after large file changes.", path: "C:\\Windows\\System32\\SearchIndexer.exe", safeToClose: "no" }),
  p("msmpeng", "Microsoft Defender Antivirus", "MsMpEng.exe", "system", { cpu: 1.5, gpu: 0, disk: 400, down: 2, up: 1 }, [260, 220], { protected: true, publisher: "Microsoft Windows", description: "Antivirus engine. OTX.GNG never touches it.", path: "C:\\ProgramData\\Microsoft\\Windows Defender\\Platform\\MsMpEng.exe", safeToClose: "no" }),
  p("dwm", "Desktop Window Manager", "dwm.exe", "system", { cpu: 1.2, gpu: 4.5, disk: 0, down: 0, up: 0 }, [140, 90], { protected: true, publisher: "Microsoft Windows", description: "Draws every window on screen. Protected.", path: "C:\\Windows\\System32\\dwm.exe", safeToClose: "no" }),
  p("audiodg", "Windows Audio Device Graph", "audiodg.exe", "system", { cpu: 0.4, gpu: 0, disk: 0, down: 0, up: 0 }, [28, 20], { protected: true, publisher: "Microsoft Windows", description: "Audio processing. Protected so game and voice audio never break.", path: "C:\\Windows\\System32\\audiodg.exe", safeToClose: "no" }),
  p("csrss", "Client Server Runtime", "csrss.exe", "system", { cpu: 0.1, gpu: 0, disk: 0, down: 0, up: 0 }, [6, 2], { protected: true, publisher: "Microsoft Windows", description: "Core Windows process. Protected.", path: "C:\\Windows\\System32\\csrss.exe", safeToClose: "no" }),
  p("lsass", "Local Security Authority", "lsass.exe", "system", { cpu: 0.1, gpu: 0, disk: 0, down: 0, up: 0 }, [22, 10], { protected: true, publisher: "Microsoft Windows", description: "Handles sign-in and security. Protected.", path: "C:\\Windows\\System32\\lsass.exe", safeToClose: "no" }),
  p("vgc", "Riot Vanguard (user service)", "vgc.exe", "system", { cpu: 0.2, gpu: 0, disk: 0, down: 4, up: 2 }, [30, 18], { protected: true, publisher: "Riot Games, Inc.", description: "Anti-cheat service. OTX.GNG never touches anti-cheat processes.", path: "C:\\Program Files\\Riot Vanguard\\vgc.exe", safeToClose: "no" }),
  p("nvcontainer", "NVIDIA Container", "NVDisplay.Container.exe", "system", { cpu: 0.3, gpu: 0, disk: 0, down: 0, up: 0 }, [60, 40], { protected: true, publisher: "NVIDIA Corporation", description: "GPU driver service. Protected.", path: "C:\\Windows\\System32\\DriverStore\\FileRepository\\nvdisplay.container.exe", safeToClose: "no" }),
  p("svchost-wu", "Windows Update (svchost)", "svchost.exe", "system", { cpu: 0.9, gpu: 0, disk: 1200, down: 2400, up: 40 }, [110, 80], { protected: true, publisher: "Microsoft Windows", description: "Hosts Windows Update and Delivery Optimization. OTX.GNG can pause updates for a session but never blocks svchost.", path: "C:\\Windows\\System32\\svchost.exe", safeToClose: "no" }),
  p("explorer", "Windows Explorer", "explorer.exe", "system", { cpu: 0.6, gpu: 0.4, disk: 10, down: 0, up: 0 }, [180, 120], { publisher: "Microsoft Windows", description: "Taskbar, Start and File Explorer.", path: "C:\\Windows\\explorer.exe", safeToClose: "no" }),
  p("teams", "Microsoft Teams", "ms-teams.exe", "background", { cpu: 1.3, gpu: 0.8, disk: 20, down: 30, up: 12 }, [520, 400], { pids: [9900, 9932, 9950], publisher: "Microsoft Corporation", description: "Work chat. Can be closed while you play.", path: "C:\\Program Files\\WindowsApps\\MSTeams\\ms-teams.exe", startup: true, safeToClose: "yes" }),
  p("updater", "Unknown updater", "AppUpdateHelper.exe", "unknown", { cpu: 2.6, gpu: 0, disk: 300, down: 600, up: 10 }, [70, 50], { publisher: "Unknown publisher", signed: false, description: "Not in the offline knowledge file. Unsigned. Check the path before closing.", path: "C:\\Users\\Player\\AppData\\Local\\Temp\\AppUpdateHelper.exe", safeToClose: "caution" }),
  p("otx", "OTX.GNG", "OTX.GNG.exe", "background", { cpu: 0.4, gpu: 0.2, disk: 2, down: 0, up: 0 }, [96, 64], { pids: [2210, 2240, 2251], publisher: "OTX.GNG", description: "This app. Its UI pauses while a game is in the foreground.", path: "C:\\Program Files\\OTX.GNG\\OTX.GNG.exe", safeToClose: "yes" }),
];

export const MOCK_GAME_PROCESS = (g: Game): Proc =>
  p(`game-${g.id}`, g.name, g.exe, "game", { cpu: 38, gpu: 82, disk: 120, down: 95, up: 60 }, [6200, 5400], {
    publisher: "Game publisher",
    description: "The running game. OTX.GNG only changes its priority through documented Windows APIs; it never reads or writes game memory.",
    path: `${g.installPath}\\${g.exe}`,
    safeToClose: "caution",
    priority: "high",
  });

/** PC Boost entries come from the Tweak Cards (crates/otx-tweaks/data/cards.json). */
/** The tweak list from the Tweak Cards, loaded on first use (cards.json stays out of the entry bundle). */
export async function mockTweaks(): Promise<Omit<Tweak, "enabled" | "notRecommendedIf">[]> {
  return (await import("./cards")).tweaksFromCards();
}

/** Rules are evaluated against MOCK_SYSTEM by the mock. */
export const MOCK_NOT_RECOMMENDED: Record<string, { label: string; when: (s: SystemInfo) => boolean }[]> = {
  "ue-config": [
    { label: "The game's rules forbid editing its config files", when: () => false },
    { label: "You have not launched the game since installing it", when: () => false },
  ],
  "gpu-pref": [{ label: "This PC has no discrete GPU", when: (s) => !s.gpus.some((g) => !g.integrated) }],
  hags: [{ label: "Your GPU driver is older than 2021 or a game shows stutter after enabling it", when: () => false }],
  "perf-counters": [{ label: "You use monitoring tools from other vendors", when: () => false }],
  "nic-power": [{ label: "Laptop running on battery", when: (s) => s.power.formFactor === "laptop" && s.power.onBattery }],
  "game-dvr": [{ label: "You record clips with Game Bar", when: () => false }],
  "core-unpark": [{ label: "Laptop (more heat and battery use)", when: (s) => s.power.formFactor === "laptop" }],
  sysmain: [{ label: "Windows is installed on a hard disk (HDD)", when: (s) => s.disk?.kind === "hdd" }],
  "search-index": [{ label: "You use Start menu, Outlook or file search often", when: () => false }],
  "ultimate-plan": [{ label: "Laptop (more heat and battery use)", when: (s) => s.power.formFactor === "laptop" }],
  nagle: [{ label: "Your games use UDP (most shooters)", when: () => true }],
  "net-throttle": [{ label: "You stream or record while playing", when: () => false }],
};

/** What each tweak changes. Shown in dry-run previews. */
export const MOCK_TWEAK_CHANGES: Record<string, string[]> = {
  "ue-config": ["%LOCALAPPDATA%\\<Game>\\Saved\\Config\\Windows\\Engine.ini: backed up, then diff shown before writing"],
  "gpu-pref": ["HKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences\\<game exe>: GpuPreference=2;"],
  hags: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\HwSchMode: 1 → 2 (reboot)"],
  "key-repeat": ["SPI_SETKEYBOARDDELAY: 1 → 0", "SPI_SETKEYBOARDSPEED: 31 (fastest)"],
  "perf-counters": ["Perflib: third-party extensible providers → Disable Performance Counters = 1 (PerfOS, PerfProc, PerfDisk, GPU excluded)"],
  "fg-boost": ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\PriorityControl\\Win32PrioritySeparation: 0x2 → 0x26"],
  "bg-priority": ["Game Mode session list: background apps → Below Normal + EcoQoS (temporary)"],
  "nic-power": ["Wi-Fi adapter: Allow the computer to turn off this device to save power → Off"],
  "game-dvr": ["HKCU\\System\\GameConfigStore\\GameDVR_Enabled: 1 → 0", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR\\AppCaptureEnabled: 1 → 0"],
  "core-unpark": ["Active power plan → Processor performance core parking min cores (AC): 10% → 100%"],
  "ntfs-lastaccess": ["fsutil behavior disablelastaccess: 2 (system managed) → 1 (disabled)"],
  sysmain: ["Service SysMain: Automatic → Disabled, stopped"],
  "search-index": ["Service WSearch: Automatic (Delayed Start) → Disabled, stopped"],
  "ultimate-plan": ["powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61, then activate"],
  "game-mode": ["HKCU\\Software\\Microsoft\\GameBar\\AutoGameModeEnabled: 1"],
  "mouse-accel": ["SPI_SETMOUSE: MouseSpeed 1 → 0, thresholds 6/10 → 0/0"],
  "net-throttle": ["HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\NetworkThrottlingIndex: 10 → 0xFFFFFFFF"],
  nagle: ["Tcpip\\Parameters\\Interfaces\\{active adapter}\\TcpAckFrequency = 1, TCPNoDelay = 1"],
  "mmcss-games": ["SystemProfile\\Tasks\\Games: GPU Priority 8, Priority 6, Scheduling Category High"],
  "timer-res": [],
};

/** Windows defaults (the "Default" preset). */
export const WINDOWS_DEFAULT_ON = new Set(["game-mode"]);

export const MOCK_DNS: DnsServer[] = [
  { id: "isp", name: "Your ISP (current)", v4: ["192.168.1.1"], v6: [], filtering: false, isp: true, custom: false },
  { id: "cloudflare", name: "Cloudflare", v4: ["1.1.1.1", "1.0.0.1"], v6: ["2606:4700:4700::1111", "2606:4700:4700::1001"], filtering: false, isp: false, custom: false },
  { id: "google", name: "Google Public DNS", v4: ["8.8.8.8", "8.8.4.4"], v6: ["2001:4860:4860::8888", "2001:4860:4860::8844"], filtering: false, isp: false, custom: false },
  { id: "quad9", name: "Quad9", v4: ["9.9.9.9", "149.112.112.112"], v6: ["2620:fe::fe", "2620:fe::9"], filtering: false, isp: false, custom: false },
  { id: "opendns", name: "OpenDNS", v4: ["208.67.222.222", "208.67.220.220"], v6: ["2620:119:35::35", "2620:119:53::53"], filtering: false, isp: false, custom: false },
  { id: "adguard", name: "AdGuard DNS", v4: ["94.140.14.14", "94.140.15.15"], v6: ["2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff"], filtering: true, isp: false, custom: false },
  { id: "verisign", name: "Verisign", v4: ["64.6.64.6", "64.6.65.6"], v6: [], filtering: false, isp: false, custom: false },
];

/** Typical medians (ms) for the mock benchmark. Verisign is shown failing to illustrate how an
 *  unreachable resolver is reported (service availability is UNVERIFIED). */
export const MOCK_DNS_LATENCY: Record<string, { ms: number; fail: number }> = {
  isp: { ms: 24, fail: 0 },
  cloudflare: { ms: 11, fail: 0 },
  google: { ms: 17, fail: 0 },
  quad9: { ms: 21, fail: 0 },
  opendns: { ms: 26, fail: 0 },
  adguard: { ms: 33, fail: 1 },
  verisign: { ms: 0, fail: 10 },
};

export const MOCK_CHANGES: ChangeRecord[] = [
  { id: "c1", at: now - 3_600_000 * 26, title: "Network adapter power saving off", detail: "Wi-Fi adapter power management disabled", kind: "tweak", temporary: false },
  { id: "c2", at: now - 3_600_000 * 26, title: "Background game capture off", detail: "GameDVR_Enabled 1 → 0", kind: "tweak", temporary: false },
  { id: "c3", at: now - 3_600_000 * 3, title: "DNS set to Cloudflare", detail: "Wi-Fi IPv4 1.1.1.1, 1.0.0.1 (previous: automatic)", kind: "dns", temporary: false },
];

export const MOCK_RULES: ShaperRule[] = [
  { id: "r-discord", app: "Discord.exe", action: "allow", priority: "high", onlyWhileGaming: false, essential: true },
  { id: "r-steam", app: "steam.exe", action: "limit", upKbps: 500, downKbps: 5000, priority: "low", onlyWhileGaming: true, essential: false },
  { id: "r-onedrive", app: "OneDrive.exe", action: "block", priority: "low", onlyWhileGaming: true, essential: false },
  { id: "r-chrome", app: "chrome.exe", action: "limit", upKbps: 1000, priority: "normal", onlyWhileGaming: true, essential: false },
];

export const MOCK_ADAPTERS: Adapter[] = [
  { id: "wifi", name: "Wi-Fi (Intel Wi-Fi 6 AX201)", kind: "wifi", connected: true, pingMs: 31, lossPct: 0.4, metric: 35, preferred: false },
  { id: "eth", name: "Ethernet (Realtek PCIe 2.5GbE)", kind: "ethernet", connected: false, pingMs: null, lossPct: null, metric: 25, preferred: true },
  { id: "tether", name: "Phone tether (Remote NDIS)", kind: "tether", connected: false, pingMs: null, lossPct: null, metric: 50, preferred: false },
];

export const MOCK_TUNE: TuneFinding[] = [
  { id: "link", title: "You are on Wi-Fi (5 GHz, 72% signal)", detail: "Wi-Fi adds jitter compared with a cable. If you can, use Ethernet for ranked games.", severity: "info", evidence: "documented" },
  { id: "scan", title: "Periodic Wi-Fi scan spikes detected", detail: "Ping rose by about 40-80 ms roughly every 60 s, a pattern typical of background Wi-Fi scanning. Closing apps that request location or Wi-Fi lists often helps.", severity: "warn", evidence: "community" },
  { id: "bloat", title: "Bufferbloat under upload: grade C", detail: "Latency rose from 31 ms idle to 142 ms while uploading. Capping non-game upload during games fixes most of this.", severity: "warn", evidence: "documented", fixLabel: "Cap background upload" },
  { id: "power", title: "Adapter power saving is on", detail: "The adapter may sleep between packets on battery profiles.", severity: "warn", evidence: "documented", fixLabel: "Turn off power saving" },
  { id: "mtu", title: "MTU 1500 works end to end", detail: "Path MTU discovery found no fragmentation to the test target.", severity: "ok", evidence: "documented" },
  { id: "dns", title: "DNS is fast (11 ms)", detail: "DNS only affects lookups when a connection starts, not in-game ping.", severity: "ok", evidence: "documented" },
  { id: "nagle", title: "TCP acknowledgement tweaks", detail: "Your detected games use UDP, so Nagle/ACK changes are not expected to help.", severity: "info", evidence: "experimental" },
];

export const MOCK_COMMUNITY: CommunityEntry[] = [
  { id: "dns-cloudflare", kind: "dns", name: "Cloudflare 1.1.1.1", address: "1.1.1.1, 1.0.0.1", region: "Cloudflare, Inc.", pingMs: null, favorite: true, signatureOk: true, source: "Bundled list v1", origin: "bundled", testable: false },
  { id: "dns-google", kind: "dns", name: "Google Public DNS", address: "8.8.8.8, 8.8.4.4", region: "Google LLC", pingMs: null, favorite: false, signatureOk: true, source: "Bundled list v1", origin: "bundled", testable: false },
  { id: "dns-quad9", kind: "dns", name: "Quad9", address: "9.9.9.9, 149.112.112.112", region: "Quad9 Foundation", pingMs: null, favorite: false, signatureOk: true, source: "Bundled list v1", origin: "bundled", testable: false },
  { id: "relay-fra", kind: "relay", name: "Example relay: Frankfurt", address: "relay-fra.example.org:51888", region: "EU West", pingMs: null, favorite: false, signatureOk: true, source: "Your relay (example)", origin: "yours", testable: true },
  { id: "relay-sgp", kind: "relay", name: "Example relay: Singapore", address: "relay-sgp.example.org:51888", region: "Asia", pingMs: null, favorite: false, signatureOk: true, source: "Your relay (example)", origin: "yours", testable: true },
];
