/** TauriBackend (Phase 2): system facts and Core status are REAL; everything else still comes
 *  from the mock until its phase lands. Each method moves from MockBackend to a real Tauri
 *  command as phases complete, so the UI never changes shape. */
import { tr } from "../i18n";
import "../i18n/ui/backend_tauri";
import { invoke } from "@tauri-apps/api/core";
import { MockBackend } from "./mock";
import type { StartupItem } from "./generated/StartupItem";
import type { StartupLocation } from "./generated/StartupLocation";
import type { ActionResult, DiagnosticsContext, ChangeRecord, CoreConnection, CoreMetrics, Metrics, PriorityLevel, ProcessDetails, ProcessGroup, SystemMetrics, SystemSnapshot } from "./types";
import type { ChangeEntry } from "./generated/ChangeEntry";
import { presetPlan } from "../lib/presets";
import { ramStatusFrom } from "../lib/ramPolicy";
import type { DnsResult, DnsServer, RamCleanResult, RamMethod, RamStatus, Tweak, TweakApplyResult, TweakPreset } from "./types";
import type { RamCleanReport } from "./generated/RamCleanReport";
import type { TweakStatus } from "./generated/TweakStatus";
import { MOCK_NOT_RECOMMENDED } from "./mockData";
import type { BoostStep, BoostSummary, Game, GameProfile } from "./types";
import { closeListFor, endSession, startSession, stepsFrom, tintFor } from "./gameMode";
import { closeStep, type Closed } from "../lib/background";
import { useProfiles } from "../store/profiles";
import type {
  Adapter,
  CommunityEntry,
  Connection,
  Hop,
  QualityResult,
  ShapeCheck,
  ShaperRule,
  TrafficApp,
  TuneFinding,
  WifiReport,
  GeoInfo,
  GeoStatus,
} from "./types";
import type { MatchRecord, MatchSummary } from "./types";
import type { CommunityStatus, RelayProbe, UpdateInfo, UpdateStatus } from "./types";
import type { CommunityList } from "./generated/CommunityList";

interface WireCommunity {
  source: "bundled" | "downloaded";
  list: CommunityList;
  keyConfigured: boolean;
  rejected: string | null;
}
const statusOf = (s: WireCommunity): CommunityStatus => ({ source: s.source, version: s.list.version, validUntil: s.list.validUntil, keyConfigured: s.keyConfigured, rejected: s.rejected });
import type { CheckupReport } from "./generated/CheckupReport";
import type { RepairId } from "./generated/RepairId";
import type { BenchRun } from "./generated/BenchRun";
import type { ProcessRef } from "./generated/ProcessRef";

interface ProbeStats {
  sent: number;
  received: number;
  medianMs: number | null;
  jitterMs: number;
  lossPct: number;
}
import { purposeOf } from "./netPurpose";
import { enforced, useShaper } from "../store/shaper";

interface DetectedGame {
  id: string;
  name: string;
  launcher: string;
  installPath: string;
  exe: string | null;
  sizeGb: number | null;
  launch: { kind: "uri" | "client" | "exe" } | null;
  launchNote: string | null;
  antiCheat: string | null;
  art: string | null;
}

const LAUNCHERS: Game["launcher"][] = ["steam", "epic", "riot", "gog", "battlenet", "xbox", "ea", "ubisoft", "rockstar", "amazon", "itch", "manual"];

function toGame(g: DetectedGame): Game {
  return {
    id: g.id,
    name: g.name,
    launcher: LAUNCHERS.includes(g.launcher as Game["launcher"]) ? (g.launcher as Game["launcher"]) : "manual",
    canPlay: g.launch !== null,
    launchNote: g.launchNote,
    hasArt: g.art !== null,
    exe: g.exe ?? "",
    installPath: g.installPath,
    sizeGB: g.sizeGb ?? 0,
    lastPlayed: null,
    tint: tintFor(g.name),
    antiCheat: g.antiCheat,
    engine: g.exe && /-shipping\.exe$/i.test(g.exe) ? "unreal" : "other",
    profile: useProfiles.getState().get(g.id),
  };
}
import { useLive } from "../store/live";

// Apps closed for a session reopen when it ends. The Core's watchdog ends the session on its own
// when the game exits, so reopen them then too (Step 8 review S1).
useLive.subscribe((s, prev) => {
  if (prev.runningGame && !s.runningGame) void invoke<string[]>("relaunch_closed").catch(() => []);
});
import { useSettings } from "../store/settings";
import type { SystemSnapshot as WireSnapshot } from "./generated/SystemSnapshot";

export class TauriBackend extends MockBackend {
  override readonly kind: "mock" | "tauri" = "tauri";

  override async getSystemInfo(): Promise<SystemSnapshot> {
    const s = await invoke<WireSnapshot>("get_system_info");
    return { source: s.source, info: s.info, startupApps: s.startupApps };
  }

  override async getCoreConnection(): Promise<CoreConnection> {
    return invoke<CoreConnection>("core_connection");
  }

  override async getCoreMetrics(): Promise<CoreMetrics> {
    return invoke<CoreMetrics>("core_metrics");
  }

  override async setUiVisible(visible: boolean): Promise<void> {
    await invoke("ui_visibility", { visible });
  }

  override async restartApp(): Promise<void> {
    await invoke("app_restart");
  }

  /** Real system metrics from the unprivileged monitor (Phase 3). */
  override onMetrics(cb: (m: Metrics) => void, rateHz: number): () => void {
    let alive = true;
    // Live ping: one ICMP echo per tick to the game's server (or 1.1.1.1), with jitter as the
    // change from the previous reply and loss over the last 20 probes.
    let pingTarget = "1.1.1.1";
    let targetAt = 0;
    let lastRtt: number | null = null;
    const recent: boolean[] = [];
    const pingOnce = async (): Promise<Metrics["ping"]> => {
      if (Date.now() - targetAt > 10_000) {
        targetAt = Date.now();
        pingTarget = await this.resolveTarget("auto").catch(() => "1.1.1.1");
      }
      // No game server known: 1.1.1.1 only if the user allowed it (Settings → Privacy).
      if (pingTarget === "1.1.1.1" && !useSettings.getState().idlePing) {
        lastRtt = null;
        recent.length = 0;
        return null;
      }
      const s = await invoke<ProbeStats>("net_probe", { target: pingTarget, count: 1, tcpPort: null }).catch(() => null);
      const ok = !!s && s.received > 0 && s.medianMs !== null;
      recent.push(ok);
      while (recent.length > 20) recent.shift();
      const loss = (100 * recent.filter((x) => !x).length) / recent.length;
      if (!ok) return lastRtt === null ? null : { ms: lastRtt, jitter: 0, loss };
      const ms = s!.medianMs!;
      const jitter = lastRtt === null ? 0 : Math.abs(ms - lastRtt);
      lastRtt = ms;
      return { ms, jitter, loss };
    };
    const tick = () =>
      void Promise.all([invoke<SystemMetrics>("monitor_system"), pingOnce()])
        .then(([s, ping]) => {
          if (!alive) return;
          const g = s.gpu;
          cb({
            t: s.tMs,
            cpu: s.cpu,
            perCore: s.perCore,
            gpuAvailable: g !== null,
            gpu: { d3: g?.d3 ?? 0, compute: g?.compute ?? 0, copy: g?.copy ?? 0, videoDecode: g?.videoDecode ?? 0 },
            ram: {
              totalMB: s.ramTotalMb,
              usedMB: s.ramTotalMb - s.ramAvailableMb,
              availableMB: s.ramAvailableMb,
              commitMB: s.commitMb,
              commitLimitMB: s.commitLimitMb,
              standbyMB: s.standbyMb,
            },
            disk: { readMBs: s.diskReadMbs, writeMBs: s.diskWriteMbs, activePct: s.diskActivePct, latencyMs: s.diskLatencyMs },
            hardFaults: s.hardFaults,
            net: { downKbps: s.netDownKbps, upKbps: s.netUpKbps },
            ping,
            fps: null,
            notes: s.notes,
          });
        })
        .catch(() => undefined);
    tick();
    const h = setInterval(tick, 1000 / rateHz);
    return () => {
      alive = false;
      clearInterval(h);
    };
  }

  override async getProcesses(): Promise<ProcessGroup[]> {
    return invoke<ProcessGroup[]>("monitor_processes");
  }

  override async getProcessDetails(g: ProcessGroup): Promise<ProcessDetails> {
    return invoke<ProcessDetails>("process_details", { path: g.path });
  }

  /** Runs one Core action per process of the app; reports partial failures honestly. */
  private async forEach(g: ProcessGroup, cmd: string, args: Record<string, unknown>): Promise<ActionResult> {
    const changes: string[] = [];
    const errors: string[] = [];
    let dryRun = false;
    for (const target of g.processes) {
      try {
        const r = await invoke<ActionResult>(cmd, { target, ...args });
        dryRun = r.dryRun;
        changes.push(...r.changes);
      } catch (e) {
        errors.push(String(e));
      }
    }
    if (changes.length === 0) throw new Error(errors[0] ?? tr("ui.backend_tauri.nothingWasChanged"));
    if (errors.length) changes.push(`${errors.length} process(es) skipped: ${errors[0]}`);
    return { dryRun, changes, changeId: null };
  }

  override setPriority(g: ProcessGroup, level: PriorityLevel, dryRun: boolean) {
    return this.forEach(g, "core_set_priority", { level, dryRun });
  }
  override setEfficiencyMode(g: ProcessGroup, on: boolean, dryRun: boolean) {
    return this.forEach(g, "core_set_efficiency", { on, dryRun });
  }
  override endTask(g: ProcessGroup, dryRun: boolean) {
    return this.forEach(g, "core_end_process", { dryRun });
  }

  /** Real changes: the Core's journal plus per-user tweaks applied by the app. */
  override async getChanges(): Promise<ChangeRecord[]> {
    const toRecord = (c: ChangeEntry): ChangeRecord => ({ id: c.id, at: c.createdUnix * 1000, title: c.title, detail: c.detail, kind: "tweak", temporary: c.temporary });
    const core = await invoke<ChangeEntry[]>("core_list_changes").catch(() => [] as ChangeEntry[]);
    const user = await invoke<ChangeEntry[]>("user_changes").catch(() => [] as ChangeEntry[]);
    return [...core, ...user].map(toRecord).sort((a, b) => b.at - a.at);
  }
  override async revertChange(id: string): Promise<void> {
    if (id.startsWith("user:")) await invoke("user_revert", { id: id.slice(5) });
    else await invoke("core_revert", { id });
  }
  override async revertAll(): Promise<void> {
    const errors: string[] = [];
    await invoke("core_revert", { id: null }).catch((e: unknown) => errors.push(String(e)));
    await invoke("user_revert", { id: null }).catch((e: unknown) => errors.push(String(e)));
    if (errors.length) throw new Error(errors.join("; "));
  }

  /* ---------------- PC Boost (Phase 4) ---------------- */

  override async getTweaks(): Promise<Tweak[]> {
    const meta = await super.getTweaks(); // titles, descriptions, risk/evidence labels
    const status = await invoke<TweakStatus[]>("tweaks_status");
    const sys = useLive.getState().system;
    return meta.map((t) => {
      const st = status.find((s) => s.id === t.id);
      const rules = MOCK_NOT_RECOMMENDED[t.id] ?? [];
      return {
        ...t,
        enabled: st?.state === "applied",
        supported: !!st && st.state !== "unsupported",
        unsupportedReason: st?.reason ?? undefined,
        notRecommendedIf: rules.map((r) => ({ label: r.label, matches: sys ? r.when(sys.info) : false })),
      };
    });
  }

  override async setTweak(id: string, enabled: boolean, dryRun: boolean): Promise<TweakApplyResult> {
    try {
      const r = await invoke<ActionResult>("tweak_set", { id, on: enabled, dryRun });
      return { ok: true, dryRun: r.dryRun, changes: r.changes };
    } catch (e) {
      return { ok: false, dryRun, changes: [], error: String(e) };
    }
  }

  override async applyPreset(preset: Exclude<TweakPreset, "custom">, dryRun: boolean): Promise<TweakApplyResult> {
    const tweaks = await this.getTweaks();
    const changes: string[] = [];
    const errors: string[] = [];
    // "Default" reverts only what OTX.GNG changed; it never guesses Windows defaults (lib/presets.ts).
    for (const p of presetPlan(preset, tweaks)) {
      const r = await this.setTweak(p.id, p.on, dryRun);
      if (r.ok) changes.push(...r.changes);
      else if (p.on) errors.push(`${tweaks.find((t) => t.id === p.id)?.title ?? p.id}: ${r.error}`);
    }
    return { ok: errors.length === 0, dryRun, changes, error: errors.join("; ") || undefined };
  }

  private ramLog: RamCleanResult[] = [];

  override async getSensors(bridgePort: number | null) {
    return invoke<import("./generated/Sensors").Sensors>("monitor_sensors", { bridgePort });
  }

  override async getRamStatus(): Promise<RamStatus> {
    const s = await invoke<SystemMetrics>("monitor_system");
    return ramStatusFrom(s.ramTotalMb, s.ramAvailableMb, s.commitMb, s.commitLimitMb, s.standbyMb ?? 0, s.hardFaults ?? null);
  }

  override async cleanRam(methods: RamMethod[], trigger: RamCleanResult["trigger"]): Promise<RamCleanResult> {
    const allow = useSettings.getState().ramAllowList;
    // Never trim the running game (MASTER_PROMPT 8.2; Step 8 review B3).
    const game = useLive.getState().runningGame?.exe;
    const r = await invoke<RamCleanReport>("ram_clean", { methods, allow, skip: game ? [game] : [], dryRun: useSettings.getState().dryRun });
    const res: RamCleanResult = {
      id: `ram-${Date.now()}`,
      at: Date.now(),
      trigger,
      methods,
      availableBeforeMB: r.availableBeforeMb,
      availableAfterMB: r.availableAfterMb,
      freedMB: r.freedMb,
      skipped: r.skipped,
    };
    this.ramLog.unshift(res);
    return res;
  }

  override async getRamHistory(): Promise<RamCleanResult[]> {
    return [...this.ramLog];
  }

  private dnsList: DnsServer[] | null = null;

  override async getDnsServers(): Promise<DnsServer[]> {
    if (!this.dnsList) {
      const base = await super.getDnsServers();
      const current = await invoke<string[]>("dns_current").catch(() => [] as string[]);
      const local = current.some((ip) => ip.startsWith("127.") || ip === "::1");
      this.dnsList = base.map((s) =>
        s.isp
          ? { ...s, name: local ? "Current (set by a local app such as a VPN)" : "Current (your network)", v4: current.filter((i) => !i.includes(":")), v6: current.filter((i) => i.includes(":")) }
          : s,
      );
    }
    return [...this.dnsList];
  }

  override async benchmarkDns(onProgress: (done: number, total: number) => void): Promise<DnsResult[]> {
    const servers = await this.getDnsServers();
    const pairs = servers.filter((s) => s.v4[0] ?? s.v6[0]).map((s) => [s.id, s.v4[0] ?? s.v6[0]] as [string, string]);
    onProgress(0, 1);
    const res = await invoke<{ serverId: string; medianMs: number | null; jitterMs: number; failures: number; samples: number }[]>("dns_benchmark", { servers: pairs, samples: 8 });
    onProgress(1, 1);
    return res.map((r) => ({ serverId: r.serverId, medianMs: r.medianMs ?? Number.NaN, jitterMs: r.jitterMs, failures: r.failures, samples: r.samples }));
  }

  override async applyDns(serverId: string): Promise<void> {
    const s = (await this.getDnsServers()).find((x) => x.id === serverId);
    if (!s) throw new Error(tr("ui.backend_tauri.unknownDnsServer"));
    const r = await invoke<ActionResult>("dns_set", { servers: [...s.v4, ...s.v6], dryRun: useSettings.getState().dryRun });
    if (r.dryRun) throw new Error(tr("ui.backend_tauri.dryRun", { changes: r.changes.join("; ") }));
  }

  override async resetDns(): Promise<void> {
    await invoke<ActionResult>("dns_set", { servers: [], dryRun: useSettings.getState().dryRun });
  }

  override async getActiveDns(): Promise<string | null> {
    const current = await invoke<string[]>("dns_current").catch(() => [] as string[]);
    const servers = await this.getDnsServers();
    return servers.find((s) => !s.isp && s.v4.length > 0 && s.v4.every((ip) => current.includes(ip)))?.id ?? null;
  }

  /* ---------------- Network (Phase 6) ---------------- */

  private liveTrafficHistory = new Map<string, number[]>();

  override async getTraffic(): Promise<TrafficApp[]> {
    const rows = await invoke<{ id: string; exe: string; downKbps: number; upKbps: number; topRemote: string | null }[]>("net_traffic");
    const game = useLive.getState().runningGame?.exe ?? null;
    return rows.map((r) => {
      const h = this.liveTrafficHistory.get(r.id) ?? [];
      h.push(r.downKbps + r.upKbps);
      while (h.length > 60) h.shift();
      this.liveTrafficHistory.set(r.id, h);
      return { id: r.id, name: r.exe, downKbps: r.downKbps, upKbps: r.upKbps, purpose: purposeOf(r.exe, game), history: [...h] };
    });
  }

  override async getConnections(): Promise<Connection[]> {
    const rows =
      await invoke<
        {
          app: string;
          pid: number;
          protocol: "TCP" | "UDP";
          local: string;
          remote: string;
          state: string;
        }[]
      >("net_connections");
    // Country/network names: the local DB-IP files, if the user downloaded them (Settings).
    const names = await this.names(
      rows.map((r) => r.remote.replace(/:\d+$/, "")),
    );
    return rows.map((r, i) => ({
      id: `c${i}`,
      app: r.app,
      protocol: r.protocol,
      local: r.local,
      remote: r.remote,
      state: r.state,
      rdns: "",
      country: names[i]?.country ?? "-",
      asn: names[i]?.asn ?? "-",
    }));
  }

  override async getRules(): Promise<ShaperRule[]> {
    return [...useShaper.getState().rules];
  }

  override async saveRule(rule: ShaperRule): Promise<void> {
    const rules = useShaper.getState().rules;
    useShaper.getState().setRules(rules.some((r) => r.id === rule.id) ? rules.map((r) => (r.id === rule.id ? rule : r)) : [...rules, rule]);
    if (useShaper.getState().focus) await this.setFocusMode(true);
  }

  override async deleteRule(id: string): Promise<void> {
    useShaper.getState().setRules(useShaper.getState().rules.filter((r) => r.id !== id || r.essential));
    if (useShaper.getState().focus) await this.setFocusMode(true);
  }

  override async setFocusMode(on: boolean): Promise<void> {
    if (on) {
      // Rules for apps that are never shaped are left out here (the Core would refuse the set);
      // the Traffic Shaper page shows why. The game and its launchers are suspended by the Core.
      const want = enforced(useShaper.getState().rules);
      const checks = await this.shapeVet(
        want.map((r) => r.exe),
        null,
      ).catch(() => want.map(() => ({ kind: "allowed" as const, why: null })));
      const rules = want.filter((_, i) => checks[i]?.kind !== "never");
      const r = await invoke<ActionResult>("shaper_apply", {
        rules,
        dryRun: useSettings.getState().dryRun,
        game: useLive.getState().runningGame?.exe ?? null,
      });
      useShaper.getState().setFocus(!r.dryRun);
    } else {
      // Only Focus mode's own rules: a session's "pause during play" blocks stay until it ends.
      await invoke<ActionResult>("shaper_apply", { rules: [], dryRun: false, game: null });
      useShaper.getState().setFocus(false);
    }
  }

  override async restoreInternet(): Promise<void> {
    await invoke<ActionResult>("net_restore");
    useShaper.getState().setFocus(false);
  }

  /* ---------------- Quality, Route Lab, Multi Internet (Phase 7) ---------------- */

  /** "auto" targets resolve to the running game's busiest server, else 1.1.1.1. */
  private async resolveTarget(target: string): Promise<string> {
    if (!/auto/i.test(target)) return target.trim();
    const game = useLive.getState().runningGame;
    if (game) {
      const rows = await invoke<{ exe: string; topRemote: string | null }[]>("net_traffic").catch(() => []);
      const remote = rows.find((r) => r.exe.toLowerCase() === game.exe.toLowerCase())?.topRemote;
      if (remote) return remote.replace(/:\d+$/, "");
    }
    return "1.1.1.1";
  }

  private async probe(target: string, count: number): Promise<{ stats: ProbeStats; method: "ICMP" | "TCP" }> {
    const icmp = await invoke<ProbeStats>("net_probe", { target, count, tcpPort: null });
    if (icmp.received > 0) return { stats: icmp, method: "ICMP" };
    return { stats: await invoke<ProbeStats>("net_probe", { target, count, tcpPort: 443 }), method: "TCP" };
  }

  override async runQualityTest(target: string, onProgress: (pct: number) => void): Promise<QualityResult> {
    const host = await this.resolveTarget(target);
    onProgress(5);
    const idle = await this.probe(host, 12);
    onProgress(35);
    // Bufferbloat: latency while the link is busy. Uses Cloudflare's public speed-test endpoints
    // (about 25 MB down, 10 MB up). If they are unreachable the loaded values stay empty.
    const loaded = async (load: () => Promise<unknown>) => {
      const [r] = await Promise.all([this.probe(host, 8).catch(() => null), load().catch(() => null)]);
      return r?.stats.medianMs ?? Number.NaN;
    };
    const timed = async (bytes: number, run: () => Promise<unknown>) => {
      const t = performance.now();
      await run();
      return (bytes * 8) / 1e6 / ((performance.now() - t) / 1000);
    };
    let downMbps: number | undefined;
    let upMbps: number | undefined;
    const down = await loaded(async () => {
      downMbps = await timed(25_000_000, async () => {
        const res = await fetch(
          "https://speed.cloudflare.com/__down?bytes=25000000",
          { cache: "no-store" },
        );
        await res.arrayBuffer();
      });
    });
    onProgress(70);
    // While uploading, note which other apps upload too (they add to the queue).
    let uploaders: TrafficApp[] = [];
    const up = await loaded(async () => {
      const sample = new Promise<void>((done) =>
        setTimeout(() => {
          void this.getTraffic()
            .then((t) => (uploaders = t))
            .catch(() => undefined)
            .finally(done);
        }, 1500),
      );
      upMbps = await timed(10_000_000, () =>
        fetch("https://speed.cloudflare.com/__up", {
          method: "POST",
          body: new Uint8Array(10_000_000),
        }),
      );
      await sample;
    });
    onProgress(100);
    return {
      target: host,
      method: idle.method,
      pingMs: idle.stats.medianMs ?? Number.NaN,
      jitterMs: idle.stats.jitterMs,
      lossPct: idle.stats.lossPct,
      idleMs: idle.stats.medianMs ?? Number.NaN,
      loadedDownMs: down,
      loadedUpMs: up,
      dataUsedMB: 35,
      downMbps: Number.isFinite(down) ? downMbps : undefined,
      upMbps: Number.isFinite(up) ? upMbps : undefined,
      uploaders,
    };
  }

  override async getUpdateStatus(): Promise<UpdateStatus> {
    return invoke<UpdateStatus>("update_status");
  }
  override async checkUpdate(channel: "stable" | "beta"): Promise<UpdateInfo | null> {
    return invoke<UpdateInfo | null>("update_check", { channel });
  }
  override async installUpdate(version: string): Promise<void> {
    await invoke("update_install", { version });
  }
  override async getGeoStatus(): Promise<GeoStatus> {
    return invoke<GeoStatus>("geo_status");
  }
  override async downloadGeo(): Promise<GeoStatus> {
    return invoke<GeoStatus>("geo_download");
  }
  override async removeGeo(): Promise<GeoStatus> {
    return invoke<GeoStatus>("geo_remove");
  }
  /** Country and network names from the local DB-IP files ("-" when not downloaded). */
  private async names(
    ips: string[],
  ): Promise<{ country: string; asn: string }[]> {
    const info = await invoke<GeoInfo[]>("geo_lookup", { ips }).catch(() =>
      ips.map(() => null),
    );
    return info.map((g) =>
      g?.private
        ? { country: "-", asn: "Private" }
        : { country: g?.country ?? "-", asn: g?.network ?? "-" },
    );
  }

  override async getWifi(): Promise<WifiReport> {
    return invoke<WifiReport>("net_wifi");
  }

  override async traceroute(target: string): Promise<Hop[]> {
    const host = await this.resolveTarget(target);
    const hops = await invoke<
      {
        n: number;
        ip: string | null;
        avgMs: number | null;
        lossPct: number;
        segment: Hop["segment"];
      }[]
    >("net_traceroute", { target: host });
    const names = await this.names(hops.map((h) => h.ip ?? ""));
    return hops.map((h, i) => ({
      n: h.n,
      host: h.ip ?? "*",
      ip: h.ip ?? "*",
      asn: h.ip ? (names[i]?.asn ?? "-") : "-",
      avgMs: h.avgMs ?? 0,
      lossPct: h.lossPct,
      segment: h.segment,
    }));
  }

  override async getAdapters(): Promise<Adapter[]> {
    const rows = await invoke<{ luid: string; name: string; description: string; kind: string; up: boolean; hasGateway: boolean; metric: number; pingMs: number | null; lossPct: number | null }[]>("net_adapters");
    const live = rows.filter((r) => r.up && r.hasGateway);
    const best = live.length ? Math.min(...live.map((r) => r.metric)) : -1;
    const kinds: Adapter["kind"][] = ["ethernet", "wifi", "ppp", "vpn", "other"];
    return rows.map((r) => ({
      id: r.luid,
      name: r.description && r.description !== r.name ? `${r.name} (${r.description})` : r.name,
      kind: r.kind === "mobile" ? "tether" : kinds.includes(r.kind as Adapter["kind"]) ? (r.kind as Adapter["kind"]) : "other",
      connected: r.up && r.hasGateway,
      pingMs: r.pingMs,
      lossPct: r.lossPct,
      metric: r.metric,
      preferred: r.up && r.hasGateway && r.metric === best,
    }));
  }

  override async preferAdapter(id: string | null): Promise<ActionResult> {
    return invoke<ActionResult>("net_prefer", { luid: id, dryRun: useSettings.getState().dryRun });
  }

  override async getTuneFindings(): Promise<TuneFinding[]> {
    const out: TuneFinding[] = [];
    const sys = useLive.getState().system?.info;
    const vpn = await invoke<string | null>("net_vpn").catch(() => null);
    if (vpn) {
      out.push({ id: "vpn", title: tr("ui.backend_tauri.isCarryingAllYourTraffic", { vpn: vpn }), detail: tr("ui.backend_tauri.everyRoutePingAndDns", { vpn: vpn }), severity: "warn", evidence: "documented" });
    }
    const kind = sys?.network?.kind;
    if (kind === "wifi") out.push({ id: "link", title: tr("ui.backend_tauri.youAreOnWiFi"), detail: tr("ui.backend_tauri.wiFiAddsJitterCompared"), severity: "info", evidence: "documented" });
    else if (kind === "ppp" || kind === "mobile") out.push({ id: "link", title: tr("ui.backend_tauri.youAreOnAMobile"), detail: tr("ui.backend_tauri.mobileLinksVaryWithSignal"), severity: "info", evidence: "documented" });
    else if (kind === "ethernet") out.push({ id: "link", title: tr("ui.backend_tauri.youAreOnEthernet"), detail: tr("ui.backend_tauri.theMostStableLinkType"), severity: "ok", evidence: "documented" });

    const mtu = await invoke<number | null>("net_mtu", { target: "1.1.1.1" }).catch(() => null);
    if (mtu === null) out.push({ id: "mtu", title: tr("ui.backend_tauri.pathMtuCouldNotBe"), detail: tr("ui.backend_tauri.theTestTargetDidNot"), severity: "info", evidence: "documented" });
    else if (mtu >= 1400) out.push({ id: "mtu", title: tr("ui.backend_tauri.pathMtuWorksEndTo", { mtu: mtu }), detail: tr("ui.backend_tauri.noFragmentationProblemsToThe"), severity: "ok", evidence: "documented" });
    else out.push({ id: "mtu", title: tr("ui.backend_tauri.pathMtuIs", { mtu: mtu }), detail: tr("ui.backend_tauri.lowerThanTheUsual1500"), severity: "info", evidence: "documented" });

    const dns = await invoke<string[]>("dns_current").catch(() => [] as string[]);
    if (dns.some((d) => d.startsWith("127.") || d === "::1")) out.push({ id: "dns", title: tr("ui.backend_tauri.dnsIsHandledByA"), detail: tr("ui.backend_tauri.aVpnOrDnsApp"), severity: "info", evidence: "documented" });
    else out.push({ id: "dns", title: "DNS", detail: tr("ui.backend_tauri.compareResolversInPcBoost"), severity: "info", evidence: "documented" });

    const tweaks = await invoke<{ id: string; state: string; reason: string | null }[]>("tweaks_status").catch(() => []);
    const nic = tweaks.find((t) => t.id === "nic-power");
    if (nic?.state === "applied") out.push({ id: "power", title: tr("ui.backend_tauri.adapterPowerSavingIsOff"), detail: tr("ui.backend_tauri.theAdapterWillNotSleep"), severity: "ok", evidence: "documented" });
    else if (nic?.state === "unsupported") out.push({ id: "power", title: tr("ui.backend_tauri.adapterPowerSaving"), detail: nic.reason ?? tr("ui.backend_tauri.notAvailableForThisConnection"), severity: "info", evidence: "documented" });
    else if (nic) out.push({ id: "power", title: tr("ui.backend_tauri.adapterPowerSavingIsOn"), detail: tr("ui.backend_tauri.windowsMayLetTheAdapter"), severity: "warn", evidence: "documented", fixLabel: tr("ui.backend_tauri.turnOffPowerSaving"), fixTweak: "nic-power" });

    out.push({ id: "bloat", title: tr("ui.backend_tauri.bufferbloat"), detail: tr("ui.backend_tauri.runTheQualityTestIt"), severity: "info", evidence: "documented" });
    out.push({ id: "nagle", title: tr("ui.backend_tauri.tcpAcknowledgementTweaks"), detail: tr("ui.backend_tauri.mostShootersUseUdpSo"), severity: "info", evidence: "experimental" });
    return out;
  }

  /* ---------------- Community relays (Phase 9) ---------------- */

  override async getCommunity(): Promise<CommunityEntry[]> {
    const s = await invoke<WireCommunity>("community_list");
    const signed = s.source === "downloaded";
    const origin = signed ? ("signed" as const) : ("bundled" as const);
    const from = signed ? `Signed list v${s.list.version}` : `Bundled list v${s.list.version}`;
    const dns: CommunityEntry[] = s.list.dns.map((d) => ({ id: `dns-${d.id}`, kind: "dns", name: d.name, address: d.ipv4.join(", "), region: d.operator, pingMs: null, favorite: false, signatureOk: true, source: from, origin, testable: false }));
    // Relays from the list can be measured once their host gives you a client ID and token.
    const listed: CommunityEntry[] = s.list.relays.map((r) => ({ id: `list-${r.id}`, kind: "relay", name: r.name, address: r.address, region: r.region, pingMs: null, favorite: false, signatureOk: true, source: `${from} · ${r.operator}`, origin, testable: false }));
    const mine: CommunityEntry[] = useSettings.getState().relays.map((r) => ({
      id: r.id,
      kind: "relay",
      name: r.name,
      address: r.address,
      region: tr("ui.backend_tauri.addedByYou"),
      pingMs: null,
      favorite: false,
      signatureOk: true,
      source: r.clientId ? "Your relay (ID and token stored on this PC)" : "Your relay: add its client ID to test it",
      origin: "yours" as const,
      testable: !!r.clientId,
    }));
    return [...dns, ...mine, ...listed];
  }

  private relayCreds(id: string) {
    const r = useSettings.getState().relays.find((x) => x.id === id);
    return r?.clientId ? { address: r.address, clientIdHex: r.clientId, token: r.token } : null;
  }

  override async pingCommunity(id: string): Promise<number | null> {
    const c = this.relayCreds(id);
    if (!c) return null;
    return invoke<number | null>("relay_ping", c);
  }

  override async getCommunityStatus(): Promise<CommunityStatus> {
    return statusOf(await invoke<WireCommunity>("community_list"));
  }

  override async updateCommunityList(): Promise<CommunityStatus> {
    return statusOf(await invoke<WireCommunity>("community_update"));
  }

  override async probeRelay(id: string, target: string): Promise<RelayProbe> {
    const c = this.relayCreds(id);
    if (!c) return { status: "noReply", targetMs: null, sent: 0, lost: 0 };
    // "auto" means the running game's server, as for the trace.
    return invoke<RelayProbe>("relay_probe", { ...c, target: await this.resolveTarget(target), count: 4 });
  }

  /* ---------------- Sessions (Step 5) ---------------- */

  override async benchRunStart(target: ProcessRef, ping: boolean, _side: "A" | "B", pingTarget: string | null, seconds: number) {
    return invoke<string | null>("bench_run_start", { target, ping, pingTarget, seconds });
  }

  override async benchRunStop() {
    return invoke<BenchRun>("bench_run_stop");
  }

  override async benchRunCancel() {
    await invoke("bench_run_cancel");
  }

  override async listSessions() {
    return invoke<MatchSummary[]>("sessions_list");
  }

  override async getSession(id: number) {
    return invoke<MatchRecord | null>("session_get", { id });
  }

  override async deleteSession(id: number) {
    await invoke<boolean>("session_delete", { id });
  }

  override async exportSession(id: number, format: "json" | "csv" | "html") {
    return invoke<string>("session_export", { id, format });
  }

  /* ---------------- PC Checkup (Step 7) ---------------- */

  override async runCheckup(deep: boolean, bufferbloatGrade: string | null) {
    return invoke<CheckupReport>("checkup_run", { deep, bufferbloatGrade });
  }

  override async checkupRepair(id: RepairId, dryRun: boolean) {
    return invoke<ActionResult>("checkup_repair", { repair: id, dryRun });
  }

  override async setDisplayRefresh(device: string, hz: number) {
    return invoke<number>("display_refresh_set", { device, hz });
  }

  override async listStartup() {
    return invoke<{ items: StartupItem[]; core: boolean }>("startup_list");
  }

  override async setStartup(location: StartupLocation, name: string, enable: boolean, dryRun: boolean) {
    return invoke<ActionResult>("startup_set", { location, name, enable, dryRun });
  }

  override async setServiceDelayed(name: string, delayed: boolean, dryRun: boolean) {
    return invoke<ActionResult>("startup_delay", { name, delayed, dryRun });
  }

  override async setKeepUntouched(exes: string[]) {
    return invoke<boolean>("keep_set", { exes });
  }

  /* ---------------- Library and Game Mode (Phase 5) ---------------- */

  override async getGames(): Promise<Game[]> {
    return (await invoke<DetectedGame[]>("games_scan")).map(toGame);
  }

  override async addManualGame(path: string, name: string): Promise<Game> {
    return toGame(await invoke<DetectedGame>("games_add_manual", { path, name }));
  }

  override async removeManualGame(id: string): Promise<void> {
    await invoke("games_remove_manual", { id });
  }

  override async getGameArt(id: string): Promise<string | null> {
    return invoke<string | null>("game_art", { id });
  }

  override async vetApps(exes: string[]): Promise<(string | null)[]> {
    return invoke<(string | null)[]>("profile_vet", { exes });
  }

  override async getDiagnosticsContext(): Promise<DiagnosticsContext> {
    return invoke<DiagnosticsContext>("diagnostics_context");
  }

  override async saveDiagnostics(name: string, bytes: Uint8Array): Promise<string> {
    return invoke<string>("diagnostics_save", { name, bytes: Array.from(bytes) });
  }

  override async setCrashReports(on: boolean): Promise<void> {
    await invoke("set_crash_reports", { on });
  }

  override async shapeVet(
    exes: string[],
    game: string | null,
  ): Promise<ShapeCheck[]> {
    return invoke<ShapeCheck[]>("shape_vet", { exes, game });
  }

  override async updateGameProfile(
    id: string,
    profile: GameProfile,
  ): Promise<void> {
    const before = useProfiles.getState().get(id);
    useProfiles.getState().put(id, profile);
    if (before.gpuPreference !== profile.gpuPreference || before.disableFullscreenOptimizations !== profile.disableFullscreenOptimizations) {
      const gpu = profile.gpuPreference === "high-performance" ? 2 : profile.gpuPreference === "power-saving" ? 1 : 0;
      await invoke<string[]>("game_settings", { id, gpu, fsoOff: profile.disableFullscreenOptimizations });
    }
  }

  override async launchGame(id: string): Promise<void> {
    await invoke("game_launch", { id });
  }

  override async boost(gameId: string | null, onStep: (steps: BoostStep[]) => void): Promise<BoostSummary> {
    const t0 = Date.now();
    const running = useLive.getState().runningGame;
    const target = running && (gameId === null || running.gameId === gameId) ? running : null;
    const profile = useProfiles.getState().get(target?.gameId ?? gameId ?? "default");
    onStep([{ id: "start", label: tr("ui.backend_tauri.applyingGameMode"), status: "running" }]);
    // Close during play runs here, in your session (the Core can't see your windows).
    const s = useSettings.getState();
    await invoke<boolean>("keep_set", { exes: s.keepUntouched }).catch(() => false);
    const close = closeListFor(profile);
    const closed = close.length
      ? closeStep(await invoke<Closed[]>("close_apps", { apps: close, keep: s.keepUntouched, game: target?.exe ?? null, dryRun: s.dryRun }), s.dryRun)
      : null;
    const r = await startSession(target?.process ?? null, profile);
    const steps = stepsFrom(r);
    if (closed) steps.splice(Math.max(0, steps.findIndex((x) => x.id === "services")), 0, closed);
    onStep(steps);
    return { dryRun: r.dryRun, freedMB: Math.max(0, r.freedMb), steps, durationMs: Date.now() - t0 };
  }

  override async endBoost(): Promise<void> {
    await endSession();
    await invoke<string[]>("relaunch_closed").catch(() => []);
  }

  override async addDnsServer(name: string, v4: string[]): Promise<DnsServer> {
    const s: DnsServer = { id: `custom-${Date.now()}`, name, v4, v6: [], filtering: false, isp: false, custom: true };
    this.dnsList = [...(await this.getDnsServers()), s];
    return s;
  }
}

/** Desktop-only integrations. All are no-ops outside Tauri. */
export async function setCloseToTray(enabled: boolean): Promise<void> {
  await invoke("set_close_to_tray", { enabled });
}

/** Step 14: whether non-critical messages should wait (the user is playing or busy). */
export async function notifyGate(): Promise<import("../lib/etiquette").Gate> {
  return invoke("notify_gate");
}

/** Returns accelerators that could not be registered (already taken by another app). */
export async function setShortcuts(bindings: [string, string][]): Promise<string[]> {
  return invoke<string[]>("set_shortcuts", { bindings });
}

export async function setAutostart(enabled: boolean): Promise<boolean> {
  const a = await import("@tauri-apps/plugin-autostart");
  if (enabled) await a.enable();
  else await a.disable();
  return a.isEnabled();
}

export async function onDesktopEvent<T = string>(name: string, cb: (payload: T) => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(name, (e) => cb(e.payload));
}
