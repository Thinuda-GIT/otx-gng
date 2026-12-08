import type { CloseRule } from "../lib/background";
import type { RamLevel } from "../lib/ramPolicy";
import type { MatchRecord } from "./generated/MatchRecord";
import type { MatchSummary } from "./generated/MatchSummary";
import type { BenchRun } from "./generated/BenchRun";
import type { ProcessRef as BenchTarget } from "./generated/ProcessRef";
import type { CheckupReport } from "./generated/CheckupReport";
import type { RepairId } from "./generated/RepairId";
import type { StartupItem } from "./generated/StartupItem";
import type { StartupLocation } from "./generated/StartupLocation";
/** The Backend contract between the UI and the system layer.
 *  Phase 1: MockBackend (realistic fake data). Phase 2+: TauriBackend talks to the Core service.
 *  From Phase 2 on these types are generated from the Rust `otx-protocol` crate (ts-rs). */

import type { CoreConnection } from "./generated/CoreConnection";
import type { CoreMetrics } from "./generated/CoreMetrics";
import type { SystemInfo } from "./generated/SystemInfo";
import type { ProcessGroup } from "./generated/ProcessGroup";
import type { PriorityLevel } from "./generated/PriorityLevel";
import type { ProcessDetails } from "./generated/ProcessDetails";
import type { ActionResult } from "./generated/ActionResult";

export type Tier = 0 | 1 | 2;

/** Generated from Rust (crates/otx-protocol) by ts-rs. Never edit the generated files by hand. */
export type { SystemInfo, CoreConnection };
export type { CoreStatus } from "./generated/CoreStatus";
export type { CoreMetrics } from "./generated/CoreMetrics";
export type { EtwSessionStats } from "./generated/EtwSessionStats";
export type { GpuInfo } from "./generated/GpuInfo";
export type { PowerPlan } from "./generated/PowerPlan";

/** System facts plus where they came from. "mock" only in the browser preview. */
export interface SystemSnapshot {
  source: "core" | "local" | "mock";
  info: SystemInfo;
  /** Machine-wide plus current-user startup entries. */
  startupApps: number;
}

/** UI-side metrics (mapped from the generated SystemMetrics in the desktop app). */
export interface Metrics {
  t: number;
  cpu: number;
  perCore: number[];
  /** False when the GPU performance counters are unavailable; values are then 0. */
  gpuAvailable: boolean;
  gpu: { d3: number; compute: number; copy: number; videoDecode: number };
  ram: { totalMB: number; usedMB: number; availableMB: number; commitMB: number; commitLimitMB: number; standbyMB: number | null };
  disk: { readMBs: number | null; writeMBs: number | null; activePct: number | null; latencyMs?: number | null };
  /** Hard page faults that read from disk, per second. */
  hardFaults?: number | null;
  net: { downKbps: number; upKbps: number };
  /** Measured against the game server from Phase 7; null until then. */
  ping: { ms: number; jitter: number; loss: number } | null;
  /** Frame-time capture from Phase 8; null until then. */
  fps: { avg: number; low1: number } | null;
  notes: string[];
}

export type { ProcessGroup } from "./generated/ProcessGroup";
export type { ProcessCategory } from "./generated/ProcessCategory";
export type { PriorityLevel } from "./generated/PriorityLevel";
export type { ProcessRef } from "./generated/ProcessRef";
export type { ProcessDetails } from "./generated/ProcessDetails";
export type { SignatureState } from "./generated/SignatureState";
export type { ActionResult } from "./generated/ActionResult";
export type { SystemMetrics } from "./generated/SystemMetrics";

export type Risk = "safe" | "moderate" | "advanced";
export type Evidence = "documented" | "community" | "experimental";

export interface NotRecommendedRule {
  label: string;
  /** Evaluated against THIS machine by the backend. */
  matches: boolean;
}

export interface Tweak {
  id: string;
  group: "system" | "input" | "network" | "power" | "game";
  title: string;
  description: string;
  icon: string; // lucide icon name, resolved in the UI
  risk: Risk;
  evidence: Evidence;
  beta: boolean;
  requiresReboot: boolean;
  appliesTo: ("win10" | "win11")[];
  inHighPerformance: boolean;
  enabled: boolean;
  supported: boolean;
  unsupportedReason?: string;
  notRecommendedIf: NotRecommendedRule[];
  conflictNote?: string;
}

export type TweakPreset = "default" | "onlyWhatWorks" | "high" | "custom";

export interface TweakApplyResult {
  ok: boolean;
  dryRun: boolean;
  changes: string[]; // human-readable description of each value that would change / changed
  error?: string;
}

export interface RamStatus {
  totalMB: number;
  usedMB: number;
  availableMB: number;
  standbyMB: number;
  modifiedMB: number;
  commitPct: number;
  status: RamLevel;
  reason: string;
  /** Hard page faults per second (supporting data), when measured. */
  hardFaultsPerSec: number | null;
}

export type RamMethod = "memoryPriority" | "trimWorkingSets" | "purgeStandby" | "purgeLowPriorityStandby" | "flushModified" | "trimFileCache";

export interface RamCleanResult {
  id: string;
  at: number;
  trigger: "manual" | "game-start" | "status" | "schedule" | "boost";
  methods: RamMethod[];
  availableBeforeMB: number;
  availableAfterMB: number;
  freedMB: number;
  skipped: string[];
}

export interface DnsServer {
  id: string;
  name: string;
  v4: string[];
  v6: string[];
  filtering: boolean;
  isp: boolean;
  custom: boolean;
}

export interface DnsResult {
  serverId: string;
  medianMs: number;
  jitterMs: number;
  failures: number;
  samples: number;
}

export type Launcher = "steam" | "epic" | "riot" | "gog" | "battlenet" | "xbox" | "ea" | "ubisoft" | "rockstar" | "amazon" | "itch" | "manual";

export interface Game {
  id: string;
  name: string;
  launcher: Launcher;
  /** Play can start it (through its launcher, or its program for games added by hand). */
  canPlay: boolean;
  /** Why Play can't start it, e.g. "Start it from the EA app". */
  launchNote: string | null;
  /** A picture from the launcher's own local cache (fetched on demand with getGameArt). */
  hasArt: boolean;
  exe: string;
  installPath: string;
  sizeGB: number;
  lastPlayed: number | null;
  tint: string; // "r g b" triplet extracted locally from the game's own icon (mocked here)
  antiCheat: string | null;
  engine: "unreal" | "unity" | "source" | "other";
  profile: GameProfile;
}

export interface GameProfile {
  tweakPreset: TweakPreset;
  ramCleanOnLaunch: boolean;
  /** "pressure": only when memory is low (the RAM Cleaner's rules); "always": every launch. */
  ramCleanWhen: "pressure" | "always";
  cpuPriority: "normal" | "above" | "high";
  cpuSets: "auto" | "performance-cores" | "off";
  ioPriority: "normal" | "high";
  gpuPreference: "default" | "power-saving" | "high-performance";
  disableFullscreenOptimizations: boolean;
  networkProfile: "none" | "focus" | "esports" | "streaming";
  backgroundApps: string[];
  /** Profiles 2.0 (Step 10). "auto": strict when the game uses a kernel-level anti-cheat. */
  boostPolicy: "auto" | "strict";
  /** The Mini HUD may show for this game (Step 13). */
  miniHud: boolean;
  /** "default" follows Settings → Record sessions. */
  recordSession: "default" | "on" | "off";
  /** Apps closed while this game runs (added to PC Boost → Background's list). */
  closeApps: CloseRule[];
  /** "default": pause the services chosen in PC Boost → Background; "off": pause none. */
  pauseServices: "default" | "off";
  /** "focus": turn on Focus mode (your Traffic Shaper rules) while this game runs. */
  focusTemplate: "none" | "focus";
  /** Wi-Fi game mode while playing (arrives with Network 2.0, Step 11). */
  wifiGameMode: boolean;
  /** "auto" follows the tweak preset; "performance" asks for best performance; "leave" changes nothing. */
  powerMode: "auto" | "performance" | "leave";
  notes: string;
}

export interface ChangeRecord {
  id: string;
  at: number;
  title: string;
  detail: string;
  kind: "tweak" | "priority" | "firewall" | "qos" | "power" | "dns" | "ram";
  temporary: boolean;
}

export interface BoostStep {
  id: string;
  label: string;
  status: "pending" | "running" | "done" | "skipped" | "failed";
  detail?: string;
}

export interface BoostSummary {
  /** True when the Core only reported what it would do. */
  dryRun: boolean;
  freedMB: number;
  steps: BoostStep[];
  durationMs: number;
}

export interface TrafficApp {
  id: string;
  name: string;
  downKbps: number;
  upKbps: number;
  purpose: "game" | "launcher" | "update" | "cloud-sync" | "streaming" | "browser" | "telemetry" | "voice" | "system" | "unknown";
  history: number[]; // last 60 s, total kbps
}

export interface Connection {
  id: string;
  app: string;
  protocol: "TCP" | "UDP";
  local: string;
  remote: string;
  state: string;
  rdns: string;
  country: string;
  asn: string;
}

export type RuleAction = "allow" | "limit" | "block";

export interface ShaperRule {
  id: string;
  app: string;
  action: RuleAction;
  upKbps?: number;
  downKbps?: number;
  priority: "high" | "normal" | "low";
  onlyWhileGaming: boolean;
  essential: boolean;
}

export interface Adapter {
  id: string;
  name: string;
  kind: "ethernet" | "wifi" | "tether" | "ppp" | "vpn" | "other";
  connected: boolean;
  pingMs: number | null;
  lossPct: number | null;
  metric: number;
  preferred: boolean;
}

export interface QualityResult {
  target: string;
  method: "ICMP" | "TCP" | "UDP";
  pingMs: number;
  jitterMs: number;
  lossPct: number;
  idleMs: number;
  loadedDownMs: number;
  loadedUpMs: number;
  dataUsedMB: number;
  /** Throughput measured during the load parts (Mbps), if they ran. */
  downMbps?: number;
  upMbps?: number;
  /** Other apps that uploaded the most during the upload part (Bufferbloat Wizard). */
  uploaders?: TrafficApp[];
}

export interface GeoStatus {
  installed: boolean;
  builtUnix: number | null;
  sizeBytes: number;
  stale: boolean;
  downloadMb: number;
  attribution: string;
  attributionUrl: string;
}

export interface GeoInfo {
  country: string | null;
  network: string | null;
  private: boolean;
}

export interface ShapeCheck {
  kind: "allowed" | "never" | "suspended";
  why: string | null;
}

export interface WifiNeighbour {
  ssid: string;
  band: "2.4" | "5" | "6";
  channel: number;
  rssiDbm: number;
}

/** Wi-Fi Doctor (WLAN API, read-only). */
export interface WifiReport {
  adapter: boolean;
  connected: boolean;
  ssid: string | null;
  band: "2.4" | "5" | "6" | null;
  channel: number | null;
  rssiDbm: number | null;
  qualityPct: number | null;
  rxMbps: number | null;
  txMbps: number | null;
  phy: string | null;
  sameChannel: WifiNeighbour[];
  nearby: number;
  advice: string[];
  note: string | null;
}

export interface Hop {
  n: number;
  host: string;
  ip: string;
  asn: string;
  avgMs: number;
  lossPct: number;
  segment: "local" | "isp" | "transit" | "destination";
}

export interface CommunityEntry {
  id: string;
  kind: "dns" | "relay";
  name: string;
  address: string;
  region: string;
  pingMs: number | null;
  favorite: boolean;
  signatureOk: boolean;
  source: string;
  /** Where the entry comes from: the list shipped in the app, a downloaded list whose signature
   * was checked, or a relay the user added. */
  origin: "bundled" | "signed" | "yours";
  /** A relay with a client ID and token stored here: Test can measure it. */
  testable: boolean;
}

/** The community list in use (Step 15). */
export interface CommunityStatus {
  source: "bundled" | "downloaded";
  version: number;
  validUntil: number;
  /** This build has a list-signing key; without one, lists aren't downloaded. */
  keyConfigured: boolean;
  /** Why the last download, or the saved copy, wasn't used. */
  rejected: string | null;
}

/** "Would a relay help?": the relay's own ICMP echoes to the game server (Step 15). */
export interface RelayProbe {
  status: "ok" | "refused" | "rateLimited" | "badRequest" | "unavailable" | "noReply";
  /** Median round trip from the relay; null when the target ignores ICMP. */
  targetMs: number | null;
  sent: number;
  lost: number;
}

export interface TuneFinding {
  id: string;
  title: string;
  detail: string;
  severity: "ok" | "info" | "warn";
  evidence: Evidence;
  fixLabel?: string;
  /** Tweak id the fix button applies (desktop app). */
  fixTweak?: string;
}

export interface Backend {
  readonly kind: "mock" | "tauri";
  getSystemInfo(): Promise<SystemSnapshot>;
  getCoreConnection(): Promise<CoreConnection>;
  /** The Core's own CPU, memory and ETW sessions (Settings → Core service). */
  getCoreMetrics(): Promise<CoreMetrics>;
  /** Relaunch the app (repair notice after a protocol mismatch). */
  restartApp(): Promise<void>;
  /** Window hidden/minimized ↔ visible: drives sampling rates and the WebView2 memory target. */
  setUiVisible(visible: boolean): Promise<void>;
  onMetrics(cb: (m: Metrics) => void, rateHz: number): () => void;
  getProcesses(): Promise<ProcessGroup[]>;
  getProcessDetails(g: ProcessGroup): Promise<ProcessDetails>;
  /** Applied to every process of the app; protected or inaccessible ones are reported, not hidden. */
  setPriority(g: ProcessGroup, level: PriorityLevel, dryRun: boolean): Promise<ActionResult>;
  setEfficiencyMode(g: ProcessGroup, on: boolean, dryRun: boolean): Promise<ActionResult>;
  endTask(g: ProcessGroup, dryRun: boolean): Promise<ActionResult>;

  getTweaks(): Promise<Tweak[]>;
  setTweak(id: string, enabled: boolean, dryRun: boolean): Promise<TweakApplyResult>;
  applyPreset(preset: Exclude<TweakPreset, "custom">, dryRun: boolean): Promise<TweakApplyResult>;

  getRamStatus(): Promise<RamStatus>;
  /** GPU and CPU sensors without drivers (Step 9). */
  /** `bridgePort`: read CPU temperature from LibreHardwareMonitor on this PC (null = off). */
  getSensors(bridgePort: number | null): Promise<import("./generated/Sensors").Sensors>;
  cleanRam(methods: RamMethod[], trigger: RamCleanResult["trigger"]): Promise<RamCleanResult>;
  getRamHistory(): Promise<RamCleanResult[]>;

  getDnsServers(): Promise<DnsServer[]>;
  benchmarkDns(onProgress: (done: number, total: number) => void): Promise<DnsResult[]>;
  applyDns(serverId: string): Promise<void>;
  resetDns(): Promise<void>;
  getActiveDns(): Promise<string | null>;
  addDnsServer(name: string, v4: string[]): Promise<DnsServer>;

  getGames(): Promise<Game[]>;
  updateGameProfile(id: string, profile: GameProfile): Promise<void>;
  /** Starts the game through its launcher (desktop app only). */
  launchGame(id: string): Promise<void>;
  /** Adds a game by its program file (full path to the .exe). */
  addManualGame(path: string, name: string): Promise<Game>;
  removeManualGame(id: string): Promise<void>;
  /** The game's local picture as a data URL, or null (nothing is downloaded). */
  getGameArt(id: string): Promise<string | null>;
  /** Part 3 check for imported profiles: why each app can't be closed or calmed (null = fine). */
  vetApps(exes: string[]): Promise<(string | null)[]>;
  /** Diagnostics export (Step 16): names to redact, the Core's recent log, the last crash report. */
  getDiagnosticsContext(): Promise<DiagnosticsContext>;
  /** Saves the previewed ZIP; returns where it went. */
  saveDiagnostics(name: string, bytes: Uint8Array): Promise<string>;
  /** Settings → Privacy: save crash reports on this PC (off by default). */
  setCrashReports(on: boolean): Promise<void>;
  /** Traffic Shaper safeguards (the Core checks again before every rule). */
  shapeVet(exes: string[], game: string | null): Promise<ShapeCheck[]>;

  getChanges(): Promise<ChangeRecord[]>;
  revertChange(id: string): Promise<void>;
  revertAll(): Promise<void>;
  boost(gameId: string | null, onStep: (steps: BoostStep[]) => void): Promise<BoostSummary>;
  /** Ends a Boost: reverts everything that session changed (the Core's journal). */
  endBoost(): Promise<void>;

  getTraffic(): Promise<TrafficApp[]>;
  getConnections(): Promise<Connection[]>;
  getRules(): Promise<ShaperRule[]>;
  saveRule(rule: ShaperRule): Promise<void>;
  deleteRule(id: string): Promise<void>;
  setFocusMode(on: boolean): Promise<void>;
  restoreInternet(): Promise<void>;

  getAdapters(): Promise<Adapter[]>;
  /** Prefer one connection (Multi Internet), or null to return to automatic. */
  preferAdapter(id: string | null): Promise<ActionResult>;
  runQualityTest(
    target: string,
    onProgress: (pct: number) => void,
  ): Promise<QualityResult>;
  getWifi(): Promise<WifiReport>;
  /** In-app updates (Step 17): whether an update key is built in, and the running version. */
  getUpdateStatus(): Promise<UpdateStatus>;
  /** One request to GitHub for the channel's manifest; null when already up to date. */
  checkUpdate(channel: "stable" | "beta"): Promise<UpdateInfo | null>;
  /** Installs the update the last check found, which must be `version` (passive installer); the app then exits. */
  installUpdate(version: string): Promise<void>;
  /** Network names (DB-IP Lite): downloaded only on request, looked up locally. */
  getGeoStatus(): Promise<GeoStatus>;
  downloadGeo(): Promise<GeoStatus>;
  removeGeo(): Promise<GeoStatus>;
  traceroute(target: string): Promise<Hop[]>;
  getTuneFindings(): Promise<TuneFinding[]>;
  getCommunity(): Promise<CommunityEntry[]>;
  pingCommunity(id: string): Promise<number | null>;
  getCommunityStatus(): Promise<CommunityStatus>;
  /** Downloads the signed list (only when the user asks) and returns what is in use now. */
  updateCommunityList(): Promise<CommunityStatus>;
  probeRelay(id: string, target: string): Promise<RelayProbe>;
  // Sessions (Step 5)
  listSessions(): Promise<MatchSummary[]>;
  getSession(id: number): Promise<MatchRecord | null>;
  deleteSession(id: number): Promise<void>;
  /** Saves an export and returns where it went (a file path, or the download name in the browser). */
  exportSession(id: number, format: "json" | "csv" | "html"): Promise<string>;
  // Benchmark Lab (Step 12)
  /** Starts measuring one run of `target`: frame capture, the fairness sampler and, with `ping`,
   *  pings to the game's server. `side` only shapes the browser preview's generated data. */
  /** Starts a run of `seconds` (only that long counts). Network tests ping `pingTarget` (the test's
   *  earlier runs' address) or pick one; returns the address pinged. `side` is for the preview only. */
  benchRunStart(target: BenchTarget, ping: boolean, side: "A" | "B", pingTarget: string | null, seconds: number): Promise<string | null>;
  benchRunStop(): Promise<BenchRun>;
  benchRunCancel(): Promise<void>;
  // PC Checkup (Step 7)
  /** Read-only scan; deep adds the 60-second driver latency trace. */
  runCheckup(deep: boolean, bufferbloatGrade: string | null): Promise<CheckupReport>;
  /** One journaled repair (dry run reports the change only). */
  checkupRepair(id: RepairId, dryRun: boolean): Promise<ActionResult>;
  /** Switches a display's refresh rate and returns the previous rate (for the 15 s countdown). */
  setDisplayRefresh(device: string, hz: number): Promise<number>;
  /** PC Boost → Startup (Step 8.4). `core` = machine items came from the Core and can be changed. */
  listStartup(): Promise<{ items: StartupItem[]; core: boolean }>;
  setStartup(location: StartupLocation, name: string, enable: boolean, dryRun: boolean): Promise<ActionResult>;
  setServiceDelayed(name: string, delayed: boolean, dryRun: boolean): Promise<ActionResult>;
  /** Sends the keep-untouched list to the Core (false when the Core isn't running). */
  setKeepUntouched(exes: string[]): Promise<boolean>;
}

export type { MatchSummary, MatchRecord };

/** What the app adds to a diagnostics export (Step 16). */
export interface DiagnosticsContext {
  userName: string | null;
  computerName: string | null;
  coreLog: string[] | null;
  coreLogNote: string | null;
  lastCrash: string | null;
}

/** Step 17 updater (src-tauri/src/updater.rs). */
export interface UpdateStatus {
  /** An update key is built in; without one, updates are Not available. */
  configured: boolean;
  current: string;
  /** The update the last check found, not installed yet. */
  pending: UpdateInfo | null;
}

export interface UpdateInfo {
  version: string;
  notes: string | null;
}
