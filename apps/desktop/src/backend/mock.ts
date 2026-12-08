/** MockBackend: realistic fake data so the whole UI can be reviewed before any system code exists.
 *  It never touches the real system. */
import type { CommunityStatus, DiagnosticsContext, RelayProbe, UpdateInfo, UpdateStatus } from "./types";
import { presetPlan } from "../lib/presets";
import { mockTweaks } from "./mockData";
import type { StartupItem } from "./generated/StartupItem";
import type { StartupLocation } from "./generated/StartupLocation";
import { ramStatusFrom } from "../lib/ramPolicy";
import type {
  Backend,
  BoostStep,
  BoostSummary,
  ChangeRecord,
  Connection,
  ActionResult,
  CoreConnection,
  CoreMetrics,
  ProcessDetails,
  DnsResult,
  DnsServer,
  Game,
  GameProfile,
  Hop,
  Metrics,
  PriorityLevel,
  ProcessGroup,
  QualityResult,
  GeoStatus,
  ShapeCheck,
  WifiReport,
  RamCleanResult,
  RamMethod,
  RamStatus,
  ShaperRule,
  TrafficApp,
  Tweak,
  TweakApplyResult,
  TweakPreset,
} from "./types";
import { MOCK_SESSIONS } from "./mockSessions";
import type { BenchRun } from "./generated/BenchRun";
import type { ProcessRef } from "./generated/ProcessRef";
import type { RepairId } from "./generated/RepairId";
import { useSettings } from "../store/settings";
import { DEFAULT_PROFILE } from "../store/profiles";
import { closeListFor, sessionProfileFrom } from "./gameMode";
import {
  MOCK_ADAPTERS,
  MOCK_CHANGES,
  MOCK_COMMUNITY,
  MOCK_DNS,
  MOCK_DNS_LATENCY,
  MOCK_GAME_PROCESS,
  MOCK_GAMES,
  MOCK_NOT_RECOMMENDED,
  MOCK_PROCESSES,
  MOCK_RULES,
  MOCK_SYSTEM,
  MOCK_TUNE,
  MOCK_TWEAK_CHANGES,
  WINDOWS_DEFAULT_ON,
} from "./mockData";
import { clamp } from "../lib/format";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const jitter = (v: number, pct: number) => v * (1 + (Math.random() * 2 - 1) * pct);
const walk = (v: number, step: number, lo: number, hi: number) => clamp(v + (Math.random() * 2 - 1) * step, lo, hi);
let idSeq = 100;
const nextId = (p: string) => `${p}-${++idSeq}`;

export class MockBackend implements Backend {
  readonly kind: "mock" | "tauri" = "mock";

  private gameRunning: Game | null = null;
  private qualityRuns = 0;
  /** Tweak on/off; unset ids start in the sample state below. */
  private tweakState = new Map<string, boolean>();
  private tweakOn(id: string): boolean {
    return this.tweakState.get(id) ?? (WINDOWS_DEFAULT_ON.has(id) || id === "nic-power" || id === "game-dvr");
  }
  private changes: ChangeRecord[] = [...MOCK_CHANGES];
  private ramHistory: RamCleanResult[] = [];
  private usedMB = 11_880;
  private standbyMB = 2_900;
  private priorities = new Map<string, PriorityLevel>();
  private eco = new Set<string>();
  private ended = new Set<string>();
  private dns: DnsServer[] = [...MOCK_DNS];
  private activeDns: string | null = "cloudflare";
  private games: Game[] = MOCK_GAMES.map((g) => ({ ...g, profile: { ...g.profile } }));
  private rules: ShaperRule[] = [...MOCK_RULES];
  private trafficHistory = new Map<string, number[]>();

  /** Mock-only: simulates a game in the foreground (drives Glass auto-degrade and live HUD). */
  simulateGame(gameId: string | null): void {
    this.gameRunning = gameId ? (this.games.find((g) => g.id === gameId) ?? null) : null;
  }

  async getSystemInfo() {
    await sleep(120);
    return structuredClone(MOCK_SYSTEM);
  }

  async getCoreConnection(): Promise<CoreConnection> {
    return { link: "notRunning", message: "Browser preview: there is no Core service here.", status: null };
  }

  async getCoreMetrics(): Promise<CoreMetrics> {
    return {
      uptimeS: 3600,
      cpuTimeMs: 180,
      cpuAvgPctOfCore: 0.005,
      privateBytes: 6_400_000,
      workingSetBytes: 13_000_000,
      lastSampleUs: 420,
      etw: [
        { name: "OTX.GNG Network", running: false, eventsLost: 0, buffersLost: 0 },
        { name: "OTX.GNG Frames", running: false, eventsLost: 0, buffersLost: 0 },
      ],
    };
  }

  async setUiVisible(_visible: boolean): Promise<void> {}

  async restartApp(): Promise<void> {
    window.location.reload();
  }

  onMetrics(cb: (m: Metrics) => void, rateHz: number): () => void {
    const threads = MOCK_SYSTEM.info.cpu.threads;
    let cpu = 14;
    let gpu = 6;
    let ping = 31;
    const cores = Array.from({ length: threads }, () => 10);
    const tick = () => {
      const g = this.gameRunning;
      cpu = walk(cpu, 4, g ? 38 : 6, g ? 72 : 28);
      gpu = walk(gpu, 5, g ? 78 : 2, g ? 98 : 18);
      ping = walk(ping, 2.5, 24, 48);
      for (let i = 0; i < threads; i++) cores[i] = walk(cores[i]!, 9, 1, i < 2 && g ? 98 : 88);
      this.usedMB = walk(this.usedMB, 40, 8_000, MOCK_SYSTEM.info.ramMb - 900);
      const total = MOCK_SYSTEM.info.ramMb;
      cb({
        t: Date.now(),
        cpu,
        perCore: [...cores],
        gpuAvailable: true,
        gpu: { d3: gpu, compute: gpu * 0.08, copy: gpu * 0.12, videoDecode: g ? 0 : 3 + Math.random() * 4 },
        ram: {
          totalMB: total,
          usedMB: this.usedMB,
          availableMB: total - this.usedMB,
          commitMB: this.usedMB * 1.32,
          commitLimitMB: total + 4_096,
          standbyMB: this.standbyMB,
        },
        disk: { readMBs: jitter(g ? 42 : 6, 0.6), writeMBs: jitter(3, 0.8), activePct: clamp(jitter(g ? 28 : 7, 0.7), 0, 100) },
        net: { downKbps: jitter(g ? 160 : 21_000, 0.3), upKbps: jitter(g ? 90 : 2_700, 0.4) },
        ping: { ms: ping, jitter: Math.abs(jitter(3, 0.8)), loss: Math.random() < 0.08 ? 1 : 0 },
        fps: g ? { avg: jitter(212, 0.06), low1: jitter(141, 0.1) } : null,
        notes: [],
      });
    };
    tick();
    const h = setInterval(tick, 1000 / rateHz);
    return () => clearInterval(h);
  }

  async getProcesses(): Promise<ProcessGroup[]> {
    const list = this.gameRunning ? [MOCK_GAME_PROCESS(this.gameRunning), ...MOCK_PROCESSES] : MOCK_PROCESSES;
    return list
      .filter((pr) => !this.ended.has(pr.id))
      .map(({ base, ...pr }) => {
        const cpu = Math.max(0, jitter(base.cpu, 0.5));
        const gpu = Math.max(0, jitter(base.gpu, 0.5));
        const io = Math.max(0, jitter(base.disk, 0.6));
        return {
          id: pr.id,
          name: pr.name,
          exe: pr.exe,
          path: pr.path || null,
          category: pr.category,
          processes: pr.pids.map((pid) => ({ pid, createTime: "133795871234567890" })),
          cpu,
          gpu,
          gpuEngine: base.gpu > 0 ? pr.gpuEngine : null,
          memoryMb: pr.privateMB,
          workingSetMb: pr.wsMB,
          commitMb: pr.commitMB,
          ioReadKbs: io,
          ioWriteKbs: io * 0.3,
          priority: this.priorities.get(pr.id) ?? pr.priority,
          sessionId: pr.category === "system" ? 0 : 1,
          protected: pr.protected,
          hog: pr.category !== "game" && (cpu > 4 || pr.wsMB > 1400 || io > 2000),
          description: pr.description || null,
          safeToClose: pr.safeToClose,
        };
      });
  }

  async getProcessDetails(g: ProcessGroup): Promise<ProcessDetails> {
    const pr = MOCK_PROCESSES.find((x) => x.id === g.id);
    return {
      path: g.path,
      signer: pr?.signed ? pr.publisher : null,
      signature: pr?.signed ? "valid" : "noEmbedded",
      startup: pr?.startup ?? false,
      efficiencyMode: this.eco.has(g.id),
    };
  }

  async setPriority(g: ProcessGroup, level: PriorityLevel, dryRun: boolean): Promise<ActionResult> {
    await sleep(150);
    this.guardProtected(g);
    const desc = `${g.exe}: priority → ${level}`;
    if (!dryRun) {
      this.priorities.set(g.id, level);
      this.log({ title: desc, detail: `${g.processes.length} process(es)`, kind: "priority", temporary: true });
    }
    return { dryRun, changes: [desc], changeId: null };
  }

  async setEfficiencyMode(g: ProcessGroup, on: boolean, dryRun: boolean): Promise<ActionResult> {
    await sleep(150);
    this.guardProtected(g);
    if (!dryRun) {
      if (on) this.eco.add(g.id);
      else this.eco.delete(g.id);
    }
    return { dryRun, changes: [`${g.exe}: efficiency mode ${on ? "on" : "off"}`], changeId: null };
  }

  async endTask(g: ProcessGroup, dryRun: boolean): Promise<ActionResult> {
    await sleep(250);
    this.guardProtected(g);
    if (!dryRun) this.ended.add(g.id);
    return { dryRun, changes: [`${g.exe} ended`], changeId: null };
  }

  private guardProtected(g: ProcessGroup) {
    if (g.protected) throw new Error("This process is protected and cannot be changed.");
  }

  async getTweaks(): Promise<Tweak[]> {
    await sleep(100);
    return (await mockTweaks()).map((t) => ({
      ...t,
      enabled: this.tweakOn(t.id),
      notRecommendedIf: (MOCK_NOT_RECOMMENDED[t.id] ?? []).map((r) => ({ label: r.label, matches: r.when(MOCK_SYSTEM.info) })),
    }));
  }

  async setTweak(id: string, enabled: boolean, dryRun: boolean): Promise<TweakApplyResult> {
    await sleep(dryRun ? 120 : 380);
    const t = (await mockTweaks()).find((x) => x.id === id);
    if (!t) return { ok: false, dryRun, changes: [], error: "Unknown tweak id" };
    if (!t.supported) return { ok: false, dryRun, changes: [], error: t.unsupportedReason };
    const changes = (MOCK_TWEAK_CHANGES[id] ?? []).map((c) => (enabled ? c : `Revert: ${c}`));
    if (!dryRun) {
      this.tweakState.set(id, enabled);
      if (enabled) this.log({ title: t.title, detail: changes.join("; "), kind: "tweak", temporary: false });
      else this.changes = this.changes.filter((c) => c.title !== t.title);
    }
    return { ok: true, dryRun, changes };
  }

  async applyPreset(preset: Exclude<TweakPreset, "custom">, dryRun: boolean): Promise<TweakApplyResult> {
    const changes: string[] = [];
    if (preset === "default") {
      for (const t of await mockTweaks()) {
        if (!t.supported) continue;
        const want = WINDOWS_DEFAULT_ON.has(t.id);
        if (this.tweakOn(t.id) !== want) changes.push(...(await this.setTweak(t.id, want, dryRun)).changes);
      }
      return { ok: true, dryRun, changes };
    }
    for (const p of presetPlan(preset, await this.getTweaks())) changes.push(...(await this.setTweak(p.id, p.on, dryRun)).changes);
    return { ok: true, dryRun, changes };
  }

  async getSensors(bridgePort: number | null): Promise<import("./generated/Sensors").Sensors> {
    await sleep(60);
    const j = (v: number, d: number) => Math.round((v + (Math.random() - 0.5) * d) * 10) / 10;
    return {
      gpus: [
        { name: "NVIDIA GeForce RTX 4070", temperatureC: j(62, 2), temperatureMaxC: 88, temperatureWarningC: null, fanRpm: Math.round(j(1450, 60)), fanMaxRpm: 3300, powerPct: j(71, 6), memoryClockMhz: 10501, memoryMaxMhz: 10501, engineClockMhz: Math.round(j(2610, 40)), engineMaxMhz: 2805 },
      ],
      cpu: { baseMhz: 3200, effectiveMhz: j(4380, 120), perCoreMhz: Array.from({ length: 12 }, () => j(4300, 400)), performanceLimitPct: 100, limitFlags: 0 },
      bridge: bridgePort ? { source: "LibreHardwareMonitor", cpuTemperatureC: j(68, 3), cpuPackagePowerW: j(34, 4) } : null,
      notes: [],
    };
  }

  async getRamStatus(): Promise<RamStatus> {
    const total = MOCK_SYSTEM.info.ramMb;
    const commitLimit = total + 4_096;
    return { ...ramStatusFrom(total, total - this.usedMB, this.usedMB * 1.32, commitLimit, this.standbyMB, 3), modifiedMB: 180 };
  }

  async cleanRam(methods: RamMethod[], trigger: RamCleanResult["trigger"]): Promise<RamCleanResult> {
    await sleep(900);
    const before = MOCK_SYSTEM.info.ramMb - this.usedMB;
    let freed = 0;
    if (methods.includes("trimWorkingSets")) freed += jitter(900, 0.3);
    if (methods.includes("memoryPriority")) freed += jitter(120, 0.3);
    if (methods.includes("flushModified")) freed += 140;
    if (methods.includes("trimFileCache")) freed += jitter(220, 0.3);
    // Standby purge raises "free" memory but standby pages already count as available,
    // so it does not change available memory. The mock reflects that honestly.
    if (methods.includes("purgeStandby")) this.standbyMB = 300;
    freed = Math.round(freed);
    this.usedMB = Math.max(6_000, this.usedMB - freed);
    const res: RamCleanResult = {
      id: nextId("ram"),
      at: Date.now(),
      trigger,
      methods,
      availableBeforeMB: before,
      availableAfterMB: before + freed,
      freedMB: freed,
      skipped: ["Game process", "Protected system processes", "Anti-cheat services", "Audio services", "Allow-listed apps"],
    };
    this.ramHistory.unshift(res);
    return res;
  }

  async getRamHistory() {
    return [...this.ramHistory];
  }

  async getDnsServers() {
    return [...this.dns];
  }

  async benchmarkDns(onProgress: (done: number, total: number) => void): Promise<DnsResult[]> {
    const samples = 10;
    const total = this.dns.length * samples;
    let done = 0;
    const out: DnsResult[] = [];
    for (const s of this.dns) {
      const lat = MOCK_DNS_LATENCY[s.id] ?? { ms: 20 + Math.random() * 30, fail: 0 };
      const xs: number[] = [];
      for (let i = 0; i < samples; i++) {
        await sleep(35);
        if (i >= lat.fail) xs.push(jitter(lat.ms, 0.25));
        onProgress(++done, total);
      }
      xs.sort((a, b) => a - b);
      const med = xs.length ? xs[Math.floor(xs.length / 2)]! : Number.NaN;
      const jit = xs.length > 1 ? xs[xs.length - 1]! - xs[0]! : 0;
      out.push({ serverId: s.id, medianMs: med, jitterMs: jit, failures: lat.fail, samples });
    }
    return out;
  }

  async applyDns(serverId: string) {
    await sleep(500);
    const s = this.dns.find((d) => d.id === serverId);
    if (!s) throw new Error("Unknown DNS server");
    const prev = this.activeDns ? this.dns.find((d) => d.id === this.activeDns)?.name : "automatic";
    this.activeDns = serverId;
    this.changes = this.changes.filter((c) => c.kind !== "dns");
    this.log({ title: `DNS set to ${s.name}`, detail: `Wi-Fi IPv4 ${s.v4.join(", ")} (previous: ${prev}); cache flushed; verified`, kind: "dns", temporary: false });
  }

  async resetDns() {
    await sleep(400);
    this.activeDns = null;
    this.changes = this.changes.filter((c) => c.kind !== "dns");
  }

  async getActiveDns() {
    return this.activeDns;
  }

  async addDnsServer(name: string, v4: string[]) {
    const s: DnsServer = { id: nextId("dns"), name, v4, v6: [], filtering: false, isp: false, custom: true };
    this.dns.push(s);
    return s;
  }

  async getGames() {
    await sleep(150);
    return this.games.map((g) => ({ ...g, profile: { ...g.profile } }));
  }

  async updateGameProfile(id: string, profile: GameProfile) {
    const g = this.games.find((x) => x.id === id);
    if (g) g.profile = { ...profile };
  }

  async launchGame(id: string) {
    await sleep(300);
    const g = this.games.find((x) => x.id === id);
    if (g && !g.canPlay) throw new Error(g.launchNote ?? "Start it from its launcher.");
    this.simulateGame(id);
  }

  async addManualGame(path: string, name: string): Promise<Game> {
    await sleep(100);
    const p = path.trim().replace(/^"|"$/g, "");
    if (!/^[a-z]:\\.+\.exe$/i.test(p)) throw new Error("Choose a program file (.exe) on this PC.");
    if (/\\windows\\/i.test(p)) throw new Error("Windows, security and anti-cheat programs can't be added as games.");
    const exe = p.split("\\").pop()!;
    const g: Game = {
      id: `manual:${p.toLowerCase()}`,
      name: name.trim() || exe.replace(/\.exe$/i, ""),
      launcher: "manual",
      canPlay: true,
      launchNote: null,
      hasArt: false,
      exe,
      installPath: p.slice(0, p.length - exe.length - 1),
      sizeGB: 0,
      lastPlayed: null,
      tint: "120 140 255",
      antiCheat: null,
      engine: "other",
      profile: { ...DEFAULT_PROFILE },
    };
    this.games = [...this.games.filter((x) => x.id !== g.id), g];
    return g;
  }

  async removeManualGame(id: string) {
    this.games = this.games.filter((g) => g.id !== id || g.launcher !== "manual");
  }

  async getGameArt(_id: string): Promise<string | null> {
    return null;
  }

  async getDiagnosticsContext(): Promise<DiagnosticsContext> {
    return {
      userName: "Player",
      computerName: "GAMING-PC",
      coreLog: [String.raw`2026-12-07T20:01:02Z INFO session started for C:\Users\<user>\Games\valorant.exe`, "2026-12-07T20:31:40Z INFO session ended: 3 changes reverted"],
      coreLogNote: null,
      lastCrash: null,
    };
  }

  async saveDiagnostics(name: string, bytes: Uint8Array): Promise<string> {
    const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "application/zip" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    return name;
  }

  async setCrashReports(_on: boolean): Promise<void> {}

  async vetApps(exes: string[]): Promise<(string | null)[]> {
    const never = ["explorer.exe", "msmpeng.exe", "vgc.exe", "easyanticheat.exe", "steam.exe", "discord.exe", "obs64.exe"];
    return exes.map((e) => (never.includes(e.toLowerCase()) ? "protected apps are never closed or calmed" : null));
  }

  async shapeVet(exes: string[], game: string | null): Promise<ShapeCheck[]> {
    const never: Record<string, string> = {
      "svchost.exe": "Windows needs it for networking",
      "lsass.exe": "Windows needs it for networking",
      "vgc.exe": "anti-cheat: blocking it can get you kicked or flagged",
      "easyanticheat.exe":
        "anti-cheat: blocking it can get you kicked or flagged",
      "beservice.exe": "anti-cheat: blocking it can get you kicked or flagged",
      "discord.exe": "voice chat is kept working during play",
      "teamspeak.exe": "voice chat is kept working during play",
      "obs64.exe": "streaming and recording apps are kept working",
    };
    const launchers = [
      "steam.exe",
      "epicgameslauncher.exe",
      "battle.net.exe",
      "riotclientservices.exe",
      "eadesktop.exe",
    ];
    return exes.map((e) => {
      const l = e.toLowerCase();
      if (!/^[^\\/:"]+\.exe$/i.test(e))
        return { kind: "never", why: "not a program name" };
      if (never[l]) return { kind: "never", why: never[l] };
      if (game && l === game.toLowerCase())
        return {
          kind: "suspended",
          why: "it's the game you're playing; the rule applies again when it closes",
        };
      if (game && launchers.includes(l))
        return {
          kind: "suspended",
          why: "launchers keep their connection while a game runs",
        };
      return { kind: "allowed", why: null };
    });
  }

  async getChanges() {
    return [...this.changes].sort((a, b) => b.at - a.at);
  }

  async revertChange(id: string) {
    await sleep(300);
    const c = this.changes.find((x) => x.id === id);
    if (!c) return;
    const t = (await mockTweaks()).find((x) => x.title === c.title);
    if (t) this.tweakState.set(t.id, WINDOWS_DEFAULT_ON.has(t.id));
    if (c.kind === "dns") this.activeDns = null;
    this.changes = this.changes.filter((x) => x.id !== id);
  }

  async revertAll() {
    await sleep(700);
    for (const t of await mockTweaks()) this.tweakState.set(t.id, WINDOWS_DEFAULT_ON.has(t.id));
    this.changes = [];
    this.activeDns = null;
    this.priorities.clear();
    this.eco.clear();
  }

  /** Mirrors the Core's ten Boost 2.0 steps (crates/otx-core/src/pipeline.rs) with sample data. */
  async boost(gameId: string | null, onStep: (steps: BoostStep[]) => void): Promise<BoostSummary> {
    const t0 = Date.now();
    const dry = useSettings.getState().dryRun;
    const ram = await this.getRamStatus();
    const pressure = ram.status !== "healthy";
    const protectedGame = gameId === "valorant"; // Vanguard: shows the normal "access denied" skip
    // The game's own profile (Profiles 2.0), as the Core receives it.
    const prof = this.games.find((g) => g.id === gameId)?.profile ?? DEFAULT_PROFILE;
    const sp = sessionProfileFrom(prof);
    const prio: string = ({ high: "High", aboveNormal: "Above Normal", normal: "Normal" } as Record<string, string>)[sp.gamePriority] ?? "Normal";
    const close = closeListFor(prof);
    type Plan = Omit<BoostStep, "status"> & { result: BoostStep["status"] };
    const plan: Plan[] = [
      { id: "snapshot", label: "Snapshot current state", result: "done", detail: dry ? "Dry run: nothing below is changed" : "Every change below is journaled before it is made" },
      { id: "preflight", label: "Pre-flight checks", result: "done", detail: `${protectedGame ? "Riot Vanguard running: strict policy (no affinity changes, Mini HUD off)" : "No anti-cheat detected"}; plugged in` },
      gameId === null
        ? { id: "cpu-game", label: "Prioritize the game", result: "skipped", detail: "No game running: general tune-up" }
        : protectedGame
          ? { id: "cpu-game", label: "Prioritize the game", result: "skipped", detail: "Protected by anti-cheat — skipped (this is normal)" }
          : { id: "cpu-game", label: "Prioritize the game", result: "done", detail: `${dry ? "Would set " : ""}game: priority ${prio}, power throttling off` },
      { id: "cpu-bg", label: "Calm background apps", result: "done", detail: dry ? "Would calm 5 apps (Below Normal + efficiency mode)" : "5 apps calmed (Below Normal + efficiency mode); their CPU 6.2% → 1.4% (measured)" },
      ...(close.length ? [{ id: "close", label: "Close apps during play", result: "done" as const, detail: `${dry ? "Would close" : "Closed"} ${close.map((c) => c.exe).join(", ")}` }] : []),
      sp.pauseServices.length
        ? { id: "services", label: "Pause services and updaters", result: "done", detail: `${dry ? "Would pause" : "Paused"} ${sp.pauseServices.join(", ")} until the session ends` }
        : { id: "services", label: "Pause services and updaters", result: "skipped", detail: "None chosen (you pick them in PC Boost → Background)" },
      { id: "network", label: "Focus network on the game", result: "skipped", detail: "Focus mode is a separate switch in Traffic Shaper" },
      sp.highPerformancePower
        ? { id: "power", label: "Power", result: "done", detail: `${dry ? "Would switch" : "Switched"} power mode Balanced → Best performance; restored when the session ends` }
        : { id: "power", label: "Power", result: "skipped", detail: "This profile leaves the power mode as it is" },
      pressure
        ? { id: "ram", label: "Free memory", result: "done", detail: "" }
        : { id: "ram", label: "Free memory", result: "skipped", detail: `Skipped — memory is healthy (${Math.round((ram.availableMB / ram.totalMB) * 100)}% available; Windows' cache is helping you)` },
      { id: "watchdog", label: "Auto-revert watchdog", result: dry ? "skipped" : "done", detail: dry ? "Dry run: nothing to revert" : gameId ? "Everything reverts when the game exits" : "Everything reverts when you end the session or close OTX.GNG" },
      { id: "summary", label: "Summary", result: "done", detail: "" },
    ];
    const steps: BoostStep[] = plan.map(({ result: _r, ...p }) => ({ ...p, status: "pending" }));
    let freed = 0;
    for (const [i, p] of plan.entries()) {
      const s = steps[i]!;
      s.status = "running";
      onStep(structuredClone(steps));
      await sleep(160 + Math.random() * 160);
      if (p.id === "ram" && pressure) {
        if (dry) s.detail = "Would lower background memory priority and trim idle apps";
        else {
          const r = await this.cleanRam(["memoryPriority", "trimWorkingSets"], "boost");
          freed = r.freedMB;
          s.detail = `${r.freedMB} MB more available (measured)`;
        }
      }
      if (p.id === "summary") {
        const done = steps.filter((x) => x.status === "done").length;
        const skipped = steps.filter((x) => x.status === "skipped").length;
        s.detail = dry ? `Dry run: ${done} steps would act, ${skipped} skipped` : `${done + 4} changes made in ${done} steps, ${skipped} skipped`;
      }
      s.status = p.result;
      onStep(structuredClone(steps));
    }
    if (!dry) {
      this.log({ title: gameId ? `Game priority: ${prio} (session)` : "Background apps calmed (session)", detail: "Restored when the session ends", kind: "priority", temporary: true });
      if (sp.highPerformancePower) this.log({ title: "Power mode: Best performance (session)", detail: "was Balanced", kind: "power", temporary: true });
    }
    return { dryRun: dry, freedMB: freed, steps, durationMs: Date.now() - t0 };
  }

  async endBoost(): Promise<void> {
    await sleep(400);
    this.changes = this.changes.filter((c) => !c.temporary);
  }

  async getTraffic(): Promise<TrafficApp[]> {
    const base: Omit<TrafficApp, "history">[] = [
      { id: "steam", name: "Steam", downKbps: jitter(18_500, 0.2), upKbps: jitter(120, 0.3), purpose: "update" },
      { id: "chrome", name: "Google Chrome", downKbps: jitter(920, 0.6), upKbps: jitter(40, 0.5), purpose: "streaming" },
      { id: "onedrive", name: "OneDrive", downKbps: jitter(40, 0.5), upKbps: jitter(2_600, 0.3), purpose: "cloud-sync" },
      { id: "wu", name: "Windows Update (Delivery Optimization)", downKbps: jitter(2_400, 0.4), upKbps: jitter(40, 0.5), purpose: "update" },
      { id: "spotify", name: "Spotify", downKbps: jitter(320, 0.3), upKbps: 4, purpose: "streaming" },
      { id: "discord", name: "Discord", downKbps: jitter(64, 0.3), upKbps: jitter(48, 0.3), purpose: "voice" },
      { id: "diag", name: "Connected User Experiences (DiagTrack)", downKbps: jitter(3, 0.8), upKbps: jitter(12, 0.8), purpose: "telemetry" },
      { id: "updater", name: "AppUpdateHelper.exe", downKbps: jitter(600, 0.5), upKbps: 10, purpose: "unknown" },
    ];
    if (this.gameRunning) base.unshift({ id: "game", name: this.gameRunning.name, downKbps: jitter(95, 0.2), upKbps: jitter(60, 0.2), purpose: "game" });
    return base.map((a) => {
      const h = this.trafficHistory.get(a.id) ?? Array.from({ length: 60 }, () => (a.downKbps + a.upKbps) * jitter(1, 0.3));
      h.push(a.downKbps + a.upKbps);
      while (h.length > 60) h.shift();
      this.trafficHistory.set(a.id, h);
      return { ...a, history: [...h] };
    });
  }

  async getConnections(): Promise<Connection[]> {
    const rows: [string, Connection["protocol"], string, string, string, string, string][] = [
      ["steam.exe", "TCP", "23.62.%d.%d:443", "ESTABLISHED", "a23-62-1-1.deploy.static.akamaitechnologies.com", "NL", "AS20940 Akamai"],
      ["chrome.exe", "TCP", "142.250.%d.%d:443", "ESTABLISHED", "fra16s56-in-f14.1e100.net", "DE", "AS15169 Google"],
      ["chrome.exe", "UDP", "142.250.%d.%d:443", "-", "QUIC", "DE", "AS15169 Google"],
      ["Discord.exe", "UDP", "66.22.%d.%d:50004", "-", "Voice server", "DE", "AS49544 i3D.net"],
      ["Discord.exe", "TCP", "162.159.%d.%d:443", "ESTABLISHED", "gateway.discord.gg", "US", "AS13335 Cloudflare"],
      ["OneDrive.exe", "TCP", "13.107.%d.%d:443", "ESTABLISHED", "onedrive.live.com", "IE", "AS8068 Microsoft"],
      ["svchost.exe", "TCP", "13.89.%d.%d:443", "ESTABLISHED", "Delivery Optimization", "US", "AS8075 Microsoft"],
      ["Spotify.exe", "TCP", "35.186.%d.%d:443", "ESTABLISHED", "spclient.wg.spotify.com", "BE", "AS15169 Google"],
      ["RiotClientServices.exe", "TCP", "104.18.%d.%d:443", "ESTABLISHED", "auth.riotgames.com", "US", "AS13335 Cloudflare"],
    ];
    if (this.gameRunning) rows.unshift([this.gameRunning.exe, "UDP", "162.249.%d.%d:7086", "-", "Game server (detected via ETW)", "DE", "AS6507 Riot Games"]);
    const out: Connection[] = [];
    rows.forEach((r, i) => {
      for (let k = 0; k < (i < 3 ? 3 : 1); k++) {
        const remote = r[2].replace("%d", String(1 + ((i * 7 + k) % 250))).replace("%d", String(10 + k * 3));
        out.push({
          id: `conn-${i}-${k}`,
          app: r[0],
          protocol: r[1],
          local: `192.168.1.24:${49_152 + i * 31 + k}`,
          remote,
          state: r[3],
          rdns: r[4],
          country: r[5],
          asn: r[6],
        });
      }
    });
    return out;
  }

  async getRules() {
    return [...this.rules];
  }

  async saveRule(rule: ShaperRule) {
    const i = this.rules.findIndex((r) => r.id === rule.id);
    if (i >= 0) this.rules[i] = rule;
    else this.rules.push(rule);
  }

  async deleteRule(id: string) {
    this.rules = this.rules.filter((r) => r.id !== id || r.essential);
  }

  async setFocusMode(on: boolean) {
    await sleep(400);
    if (on) this.log({ title: "Focus mode on", detail: "Firewall rules (group OTX.GNG) + QoS throttles applied", kind: "firewall", temporary: true });
    else this.changes = this.changes.filter((c) => c.kind !== "firewall");
  }

  async restoreInternet() {
    await sleep(500);
    this.changes = this.changes.filter((c) => c.kind !== "firewall" && c.kind !== "qos");
  }

  async preferAdapter(id: string | null): Promise<ActionResult> {
    await sleep(300);
    return { dryRun: false, changes: [id ? `Preferred ${id}` : "Back to automatic"], changeId: null };
  }

  async getAdapters() {
    return MOCK_ADAPTERS.map((a) => ({ ...a, pingMs: a.pingMs === null ? null : jitter(a.pingMs, 0.15) }));
  }

  async runQualityTest(target: string, onProgress: (pct: number) => void): Promise<QualityResult> {
    for (let i = 1; i <= 20; i++) {
      await sleep(120);
      onProgress(i * 5);
    }
    // Each run is a little better than the last, so the wizard's re-test comparison has something to show.
    this.qualityRuns += 1;
    const up = this.qualityRuns === 1 ? 31 + 245 : 31 + 14;
    return {
      target,
      method: "ICMP",
      pingMs: 31,
      jitterMs: 4,
      lossPct: 0.4,
      idleMs: 31,
      loadedDownMs: 31 + 37,
      loadedUpMs: up,
      dataUsedMB: 35,
      downMbps: 212,
      upMbps: 21.4,
      uploaders:
        this.qualityRuns === 1
          ? [
              {
                id: "onedrive.exe",
                name: "OneDrive",
                downKbps: 40,
                upKbps: 6200,
                purpose: "cloud-sync",
                history: [],
              },
            ]
          : [],
    };
  }

  private geoInstalled = false;
  private geoStatus(): GeoStatus {
    return {
      installed: this.geoInstalled,
      builtUnix: this.geoInstalled
        ? Math.floor(Date.now() / 1000) - 5 * 86400
        : null,
      sizeBytes: this.geoInstalled ? 41_000_000 : 0,
      stale: false,
      downloadMb: 17.3,
      attribution: "IP Geolocation by DB-IP",
      attributionUrl: "https://db-ip.com",
    };
  }
  /** The preview has no update key, like any build made before the key exists. */
  async getUpdateStatus(): Promise<UpdateStatus> {
    return { configured: false, current: "0.3.0", pending: null };
  }
  async checkUpdate(_channel: "stable" | "beta"): Promise<UpdateInfo | null> {
    throw new Error("Updates aren't available in the browser preview.");
  }
  async installUpdate(_version: string): Promise<void> {
    throw new Error("Updates aren't available in the browser preview.");
  }
  async getGeoStatus(): Promise<GeoStatus> {
    return this.geoStatus();
  }
  async downloadGeo(): Promise<GeoStatus> {
    await sleep(800);
    this.geoInstalled = true;
    return this.geoStatus();
  }
  async removeGeo(): Promise<GeoStatus> {
    this.geoInstalled = false;
    return this.geoStatus();
  }

  async getWifi(): Promise<WifiReport> {
    await sleep(200);
    return {
      adapter: true,
      connected: true,
      ssid: "HomeNet",
      band: "2.4",
      channel: 6,
      rssiDbm: -67,
      qualityPct: 66,
      rxMbps: 144.4,
      txMbps: 130,
      phy: "Wi-Fi 4 (802.11n)",
      sameChannel: [
        { ssid: "Neighbour-5G-ext", band: "2.4", channel: 6, rssiDbm: -61 },
        { ssid: "FlatWifi", band: "2.4", channel: 6, rssiDbm: -72 },
        { ssid: "Printer-Direct", band: "2.4", channel: 6, rssiDbm: -77 },
      ],
      nearby: 14,
      advice: [
        "You're on 2.4 GHz. If your router offers 5 GHz or 6 GHz, connect to that network: it's usually less crowded and faster at short range.",
        "The signal is fair (-67 dBm). Closer to the router is better for games.",
        "3 other networks share your channel. Choosing a less used channel in the router's settings can reduce interference.",
        "For the steadiest ping, use an Ethernet cable when you can.",
      ],
      note: null,
    };
  }

  async traceroute(target: string): Promise<Hop[]> {
    await sleep(1600);
    return [
      { n: 1, host: "router.home", ip: "192.168.1.1", asn: "Private", avgMs: 3.1, lossPct: 0, segment: "local" },
      { n: 2, host: "-", ip: "100.72.0.1", asn: "AS64512 Your ISP", avgMs: 9.8, lossPct: 0, segment: "isp" },
      { n: 3, host: "core1.isp.example", ip: "203.0.113.9", asn: "AS64512 Your ISP", avgMs: 11.2, lossPct: 0, segment: "isp" },
      { n: 4, host: "ix-ae5.transit.example", ip: "198.51.100.17", asn: "AS64600 Transit", avgMs: 18.9, lossPct: 0, segment: "transit" },
      { n: 5, host: "be2.fra.transit.example", ip: "198.51.100.88", asn: "AS64600 Transit", avgMs: 27.4, lossPct: 40, segment: "transit" },
      { n: 6, host: "edge.game.example", ip: "192.0.2.10", asn: "AS64700 Game network", avgMs: 29.6, lossPct: 0, segment: "transit" },
      { n: 7, host: target, ip: "192.0.2.77", asn: "AS64700 Game network", avgMs: 30.8, lossPct: 0, segment: "destination" },
    ];
  }

  async getTuneFindings() {
    return [...MOCK_TUNE];
  }

  async getCommunity() {
    return MOCK_COMMUNITY.map((c) => ({ ...c }));
  }

  async getCommunityStatus(): Promise<CommunityStatus> {
    return { source: "bundled", version: 1, validUntil: 1830211200, keyConfigured: false, rejected: null };
  }

  async updateCommunityList(): Promise<CommunityStatus> {
    await sleep(400);
    return { ...(await this.getCommunityStatus()), rejected: "This version has no list-signing key yet, so lists aren't downloaded. The bundled list is used." };
  }

  async probeRelay(id: string, target: string): Promise<RelayProbe> {
    await sleep(700);
    const c = MOCK_COMMUNITY.find((x) => x.id === id);
    if (!c || c.kind !== "relay") return { status: "noReply" as const, targetMs: null, sent: 4, lost: 4 };
    if (/^(10|127|192\.168)\./.test(target)) return { status: "refused" as const, targetMs: null, sent: 4, lost: 4 };
    return { status: "ok" as const, targetMs: c.region === "Asia" ? jitter(160, 0.1) : jitter(9, 0.2), sent: 4, lost: 0 };
  }

  async pingCommunity(id: string) {
    await sleep(600);
    const c = MOCK_COMMUNITY.find((x) => x.id === id);
    if (!c || !c.signatureOk || c.kind === "dns") return null;
    return c.region === "Asia" ? jitter(190, 0.1) : jitter(24, 0.15);
  }

  /* ---------------- PC Checkup (Step 7) ---------------- */

  private checkupFixed = new Set<RepairId>();

  async runCheckup(deep: boolean, _bufferbloatGrade: string | null) {
    await sleep(deep ? 2500 : 900);
    const { mockCheckupReport } = await import("./mockCheckup");
    return mockCheckupReport(deep, this.checkupFixed);
  }

  async checkupRepair(id: RepairId, dryRun: boolean): Promise<ActionResult> {
    await sleep(300);
    const { mockRepair } = await import("./mockCheckup");
    const r = mockRepair(id);
    const changes = [r.explain];
    if (!dryRun) {
      this.checkupFixed.add(id);
      if (r.reboot) changes.push("Takes effect after a restart");
    }
    return { dryRun, changes, changeId: dryRun ? null : `mock-${id}` };
  }

  async setDisplayRefresh(_device: string, hz: number): Promise<number> {
    await sleep(200);
    const prev = this.checkupFixed.has("refreshRate") ? 144 : 60;
    if (hz === 144) this.checkupFixed.add("refreshRate");
    else this.checkupFixed.delete("refreshRate");
    return prev;
  }

  /* ---------------- Startup (Step 8.4) ---------------- */

  private startup: StartupItem[] | null = null;

  async listStartup() {
    await sleep(300);
    this.startup ??= (await import("./mockStartup")).mockStartupItems();
    return { items: this.startup.map((i) => ({ ...i })), core: true };
  }

  async setStartup(location: StartupLocation, name: string, enable: boolean, dryRun: boolean): Promise<ActionResult> {
    await sleep(250);
    await this.listStartup();
    const it = this.startup!.find((i) => i.location === location && i.name === name);
    if (!it) throw new Error(`${name} is no longer there`);
    const change = `Startup: ${it.display} → ${enable ? "on" : "off"}`;
    if (!dryRun) {
      it.enabled = enable;
      this.log({ title: `Startup: ${it.display} ${enable ? "on" : "off"}`, detail: change, kind: "tweak", temporary: false });
    }
    return { dryRun, changes: [change], changeId: dryRun ? null : `mock-startup-${name}` };
  }

  async setServiceDelayed(name: string, delayed: boolean, dryRun: boolean): Promise<ActionResult> {
    await sleep(250);
    await this.listStartup();
    const it = this.startup!.find((i) => i.location === "service" && i.name === name);
    if (!it) throw new Error(`${name} is not an automatic service`);
    if (!dryRun) it.delayed = delayed;
    return { dryRun, changes: [`Service ${it.display}: start type → ${delayed ? "Automatic (Delayed Start)" : "Automatic"}`], changeId: null };
  }

  async setKeepUntouched(_exes: string[]): Promise<boolean> {
    await sleep(80);
    return true;
  }

  /* ---------------- Sessions (Step 5) ---------------- */

  private sessions = [...MOCK_SESSIONS];

  async listSessions() {
    await sleep(120);
    return this.sessions.map((r) => r.summary);
  }

  async getSession(id: number) {
    await sleep(150);
    return this.sessions.find((r) => r.summary.id === id) ?? null;
  }

  async deleteSession(id: number) {
    await sleep(100);
    this.sessions = this.sessions.filter((r) => r.summary.id !== id);
  }

  /** The browser can't write files: it downloads the export instead. */
  /* ---------------- Benchmark Lab (preview: generated data, labelled as such) ---------------- */

  private bench: { side: "A" | "B"; ping: boolean; at: number; limit: number } | null = null;
  private benchRuns = 0;

  async benchRunStart(_target: ProcessRef, ping: boolean, side: "A" | "B", pingTarget: string | null, seconds: number) {
    if (this.bench) throw new Error("A Benchmark Lab run is already being measured.");
    this.bench = { side, ping, at: Date.now(), limit: seconds };
    return ping ? (pingTarget ?? "203.0.113.10") : null;
  }

  async benchRunStop(): Promise<BenchRun> {
    const b = this.bench;
    if (!b) throw new Error("No Benchmark Lab run is being measured.");
    this.bench = null;
    this.benchRuns++;
    const normal = (m: number, sd: number) => m + sd * Math.sqrt(-2 * Math.log(Math.random() || 1e-9)) * Math.cos(2 * Math.PI * Math.random());
    // Side B is ~3 % faster with fewer stutters, so the preview shows a "Better" result.
    const fps = normal(b.side === "B" ? 148 : 144, 1.4);
    const seconds = Math.min(b.limit, Math.max(1, (Date.now() - b.at) / 1000));
    return {
      metrics: {
        frames: Math.round(fps * seconds),
        avgFps: fps,
        low1Fps: normal(fps * 0.72, 1.2),
        low01Fps: null,
        p99Ms: normal(1000 / (fps * 0.75), 0.15),
        stutters: Math.max(0, Math.round(normal(b.side === "B" ? 2 : 3, 1))),
        frameSdMs: normal(1.1, 0.05),
        pingMs: b.ping ? normal(b.side === "B" ? 27 : 29, 0.6) : null,
        jitterMs: b.ping ? normal(1.2, 0.2) : null,
        lossPct: b.ping ? 0 : null,
      },
      // Every seventh run is marked affected, so the repeat flow can be seen.
      flags: this.benchRuns % 7 === 3 ? ["Other apps used more than 25% of the CPU for 4 s"] : [],
      seconds,
    };
  }

  async benchRunCancel() {
    this.bench = null;
  }

  async exportSession(id: number, format: "json" | "csv" | "html") {
    const r = this.sessions.find((x) => x.summary.id === id);
    if (!r) throw new Error("This session no longer exists.");
    const name = `OTX.GNG ${r.summary.name} session ${id}.${format}`;
    const csv = ["t_s,cpu_pct", ...r.samples.map((x) => `${x.tMs / 1000},${x.cpu.toFixed(2)}`)].join("\n");
    const body = format === "json" ? JSON.stringify(r, null, 2) : format === "csv" ? csv : `<!DOCTYPE html><title>${r.summary.name}</title><h1>${r.summary.name}</h1>`;
    if (typeof document !== "undefined" && typeof URL.createObjectURL === "function") {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([body]));
      a.download = name;
      a.click();
      URL.revokeObjectURL(a.href);
    }
    return name;
  }

  private log(c: Omit<ChangeRecord, "id" | "at">) {
    this.changes.unshift({ ...c, id: nextId("chg"), at: Date.now() });
  }
}
