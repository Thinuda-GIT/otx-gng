/** Persisted user settings (General Settings page). Stored locally; nothing leaves the PC. */
import { tr } from "../i18n";
import "../i18n/ui/store_settings";
import type { HudCorner } from "../backend/generated/HudCorner";
import type { HudStyle } from "../backend/generated/HudStyle";
import { create } from "zustand";
import type { CloseRule } from "../lib/background";
import { persist, createJSONStorage } from "zustand/middleware";
import type { GlassQuality } from "../lib/glassQuality";

export type Accent = "green" | "cyan" | "violet" | "red" | "amber";

export interface Settings {
  /** "pseudo" is the test locale (Step 16): accented, 30% longer. */
  language: "en-US" | "pseudo";
  windowSize: "1280x720" | "1440x810" | "1600x900" | "1920x1080";
  // Application behavior
  launchOnStartup: boolean;
  minimizeToTray: boolean;
  // Notifications
  alertOnSessionStart: boolean;
  serverUnavailableAlerts: boolean;
  /** Game-time etiquette (Step 14): messages wait while a game is in front (critical ones still
   *  show, quietly). On by default. */
  holdToastsInGame: boolean;
  // Optimization
  realtimeOptimization: boolean;
  smartOptimization: boolean;
  dualRoutes: boolean;
  accuracy: "low" | "medium" | "high";
  // Advanced
  hardwareMonitoring: boolean;
  /** Optional Sensor bridge (Step 9): LibreHardwareMonitor's local web server. Off by default. */
  sensorBridge: boolean;
  sensorBridgePort: number;
  restartShortcut: string;
  restoreShortcut: string;
  /** Step 14: a hotkey is registered only when the user turned it on. */
  restartShortcutOn: boolean;
  restoreShortcutOn: boolean;
  hudShortcutOn: boolean;
  /** Benchmark Lab: starts and stops runs from inside the game (registered only during a test). */
  benchShortcut: string;
  /** Mini HUD (Step 13): shows or hides it in the game. Shows only for games whose profile allows it. */
  hudShortcut: string;
  hudCorner: HudCorner;
  hudStyle: HudStyle;
  redirectionMethod: "auto" | "firewall-qos" | "wireguard";
  // Appearance
  glassQuality: GlassQuality;
  /** Boost may change the power mode or plan on battery too (default: leave it as is). */
  boostPowerOnBattery: boolean;
  // Sessions (Step 5)
  recordSessions: boolean;
  sessionsMax: number;
  sessionsMaxMb: number;
  /** Lower-case exe → "This is a game" (true) / "Not a game" (false). */
  userMarks: Record<string, boolean>;
  reduceTransparency: "system" | "on" | "off";
  reduceMotion: "system" | "on" | "off";
  accent: Accent;
  uiScale: number;
  uiSounds: boolean;
  // Privacy
  telemetry: boolean;
  crashReports: boolean;
  /** Optional network feature: download signed community server lists from GitHub (Step 15). */
  communityLists: boolean;
  /** Live ping to 1.1.1.1 when no game server is known (Step 16: optional requests are off by
   *  default). The ping to a running game's own server is always on. */
  idlePing: boolean;
  /** Preset chosen in the first-run wizard; PC Boost offers it (MASTER_PROMPT 5.4). Nothing is applied by choosing. */
  preferredPreset: "onlyWhatWorks" | "default" | "high" | "custom";
  /** The PC Boost prompt to apply the wizard's preset was answered (Step 8.1). */
  presetOffered: boolean;
  // Updates
  updateChannel: "stable" | "beta";
  /** Check GitHub for an update once a day at start (off by default; Step 17). */
  updateAutoCheck: boolean;
  /** When the last automatic check ran (ms since epoch). */
  updateLastCheck: number;
  // Tweaks
  dryRun: boolean;
  // RAM routine
  ramAutoClean: boolean;
  ramOnGameStart: boolean;
  ramOnStatus: boolean;
  ramEveryHours: number;
  ramScheduleOn: boolean;
  ramSmartMode: boolean;
  ramAllowList: string[];
  // PC Boost → Background (Step 8.5)
  /** Never calmed, trimmed, closed or ended (sent to the Core, which enforces it). */
  keepUntouched: string[];
  closeDuringPlay: CloseRule[];
  /** Curated services (data/services_pausable.json) to pause during play. Off by default. */
  pauseServices: string[];
  /** "Pause during play": apps whose internet is blocked for a game session (Step 11.5). */
  pauseNetwork: string[];
  // Game Mode
  autoGameMode: boolean;
  multiFailover: boolean;
  /** Relays you added (address + access token), stored only on this PC. */
  /** Relays the user added (Step 15: the client ID and token their host gave them). */
  relays: { id: string; name: string; address: string; clientId?: string; token: string }[];
  // Onboarding
  firstRunDone: boolean;
  // Developer (Phase 1 only): simulates a game in the foreground to test glass auto-degrade
  simulateGameId: string | null;
}

export const DEFAULT_SETTINGS: Settings = {
  language: "en-US",
  windowSize: "1440x810",
  launchOnStartup: false, // asked in the first-run wizard, never assumed
  minimizeToTray: true,
  alertOnSessionStart: true,
  serverUnavailableAlerts: true,
  realtimeOptimization: false,
  smartOptimization: true,
  dualRoutes: false, // needs a relay (Tier 2); disabled until one is configured
  accuracy: "medium",
  hardwareMonitoring: false,
  sensorBridge: false,
  sensorBridgePort: 8085,
  // Three modifiers: games rarely bind them (Step 14).
  restartShortcut: "Shift+Ctrl+Alt+Q",
  restoreShortcut: "Shift+Ctrl+Alt+R",
  restartShortcutOn: false,
  restoreShortcutOn: false,
  hudShortcutOn: false,
  benchShortcut: "Shift+Ctrl+Alt+B",
  hudShortcut: "Shift+Ctrl+Alt+H",
  hudCorner: "topLeft",
  hudStyle: "minimal",
  redirectionMethod: "auto",
  glassQuality: "auto",
  boostPowerOnBattery: false,
  recordSessions: true,
  sessionsMax: 100,
  sessionsMaxMb: 200,
  userMarks: {},
  reduceTransparency: "system",
  reduceMotion: "system",
  accent: "green",
  uiScale: 1,
  uiSounds: false,
  telemetry: false,
  communityLists: false,
  idlePing: false,
  holdToastsInGame: true,
  preferredPreset: "onlyWhatWorks",
  presetOffered: true,
  crashReports: false,
  updateChannel: "stable",
  updateAutoCheck: false,
  updateLastCheck: 0,
  dryRun: false,
  ramAutoClean: false,
  ramOnGameStart: true,
  ramOnStatus: true,
  ramEveryHours: 12,
  ramScheduleOn: false,
  ramSmartMode: true,
  ramAllowList: ["Discord.exe", "obs64.exe"],
  keepUntouched: [],
  closeDuringPlay: [],
  pauseServices: [],
  pauseNetwork: [],
  autoGameMode: true,
  multiFailover: true,
  relays: [],
  firstRunDone: false,
  simulateGameId: null,
};

interface SettingsStore extends Settings {
  set: <K extends keyof Settings>(key: K, value: Settings[K]) => void;
  reset: () => void;
  importJson: (json: string) => { ok: boolean; applied: number; error?: string };
}

/** Accept only known keys whose value type matches the default's type. */
/** Settings that hold one of a fixed set of words; anything else in an imported file is dropped. */
const CHOICES: Partial<Record<keyof Settings, readonly string[]>> = {
  hudCorner: ["topLeft", "topRight", "bottomLeft", "bottomRight"],
  hudStyle: ["minimal", "neon"],
  language: ["en-US", "pseudo"],
  windowSize: ["1280x720", "1440x810", "1600x900", "1920x1080"],
  accuracy: ["low", "medium", "high"],
  redirectionMethod: ["auto", "firewall-qos", "wireguard"],
  glassQuality: ["auto", "full", "lite", "off"],
  reduceTransparency: ["system", "on", "off"],
  reduceMotion: ["system", "on", "off"],
  accent: ["green", "cyan", "violet", "red", "amber"],
  preferredPreset: ["onlyWhatWorks", "default", "high", "custom"],
  updateChannel: ["stable", "beta"],
};

/** Numbers an imported file may set, with the same limits as the controls that set them. */
const RANGES: Partial<Record<keyof Settings, [number, number]>> = {
  uiScale: [1, 2],
  sessionsMax: [5, 1000],
  sessionsMaxMb: [20, 5000],
  ramEveryHours: [1, 24],
  sensorBridgePort: [1024, 65535],
};

const EXE = /^[a-z0-9][a-z0-9 ._()+-]{0,63}\.exe$/i;

/** Values with their own shape: game marks are exe → true/false; close rules are checked here. */
function special(k: string, v: unknown): unknown {
  if (k === "userMarks") {
    if (!v || typeof v !== "object" || Array.isArray(v)) return undefined;
    const out: Record<string, boolean> = {};
    for (const [exe, mark] of Object.entries(v).slice(0, 2000)) if (EXE.test(exe) && typeof mark === "boolean") out[exe.toLowerCase()] = mark;
    return out;
  }
  if (k === "closeDuringPlay") {
    if (!Array.isArray(v)) return undefined;
    return v
      .filter((r): r is { exe: string; force: boolean; relaunch: boolean } => !!r && typeof r === "object" && typeof r.exe === "string" && EXE.test(r.exe) && typeof r.force === "boolean" && typeof r.relaunch === "boolean")
      .slice(0, 200)
      .map((r) => ({ exe: r.exe, force: r.force, relaunch: r.relaunch }));
  }
  return null; // not special
}

/** Persisted settings from an older version (v1 → v2 adds restoreShortcut; v2 → v3, Step 14:
 *  hotkeys are off until turned on, and the old two-modifier restart default moves to three).
 *  Missing keys fall back to defaults. */
export function migrateSettings(persisted: unknown, version: number): Settings {
  const p = { ...DEFAULT_SETTINGS, ...(persisted as Partial<Settings>) };
  if (version < 3 && p.restartShortcut === OLD_RESTART) p.restartShortcut = DEFAULT_SETTINGS.restartShortcut;
  return p;
}

const OLD_RESTART = "Shift+Ctrl+Q";

export function sanitizeImport(raw: unknown): Partial<Settings> {
  if (!raw || typeof raw !== "object") return {};
  // No prototype: a key like "__proto__" can never re-parent the result.
  const out: Record<string, unknown> = Object.create(null) as Record<string, unknown>;
  for (const [k, v] of Object.entries(raw as Record<string, unknown>)) {
    if (!Object.hasOwn(DEFAULT_SETTINGS, k)) continue;
    const sp = special(k, v);
    if (sp !== null) {
      if (sp !== undefined) out[k] = sp;
      continue;
    }
    const choices = CHOICES[k as keyof Settings];
    if (choices && !(typeof v === "string" && choices.includes(v))) continue;
    const range = RANGES[k as keyof Settings];
    if (range && !(typeof v === "number" && Number.isFinite(v) && v >= range[0] && v <= range[1])) continue;
    const def = (DEFAULT_SETTINGS as unknown as Record<string, unknown>)[k];
    if (Array.isArray(def)) {
      if (Array.isArray(v) && v.length <= 500 && v.every((x) => typeof x === "string" && x.length <= 260)) out[k] = v;
    } else if (def === null) {
      if (v === null || (typeof v === "string" && v.length <= 260)) out[k] = v;
    } else if (typeof v === typeof def && (typeof v !== "string" || v.length <= 260)) {
      out[k] = v;
    }
  }
  // A file exported before Step 14 carries the old two-modifier default.
  if (out.restartShortcut === OLD_RESTART) out.restartShortcut = DEFAULT_SETTINGS.restartShortcut;
  return { ...out } as Partial<Settings>;
}

export const useSettings = create<SettingsStore>()(
  persist(
    (set) => ({
      ...DEFAULT_SETTINGS,
      set: (key, value) => set({ [key]: value } as Partial<SettingsStore>),
      reset: () => set({ ...DEFAULT_SETTINGS, firstRunDone: true }),
      importJson: (json) => {
        try {
          const raw = JSON.parse(json) as unknown;
          // Accept our export envelope ({ app, version, settings }) or a flat object.
          const body =
            raw && typeof raw === "object" && "settings" in raw ? (raw as { settings: unknown }).settings : raw;
          const parsed = sanitizeImport(body);
          const n = Object.keys(parsed).length;
          if (n === 0) return { ok: false, applied: 0, error: tr("ui.store_settings.noValidOtxGngSettings") };
          set(parsed);
          return { ok: true, applied: n };
        } catch {
          return { ok: false, applied: 0, error: tr("ui.store_settings.thatFileIsNotValid") };
        }
      },
    }),
    {
      name: "otx-gng.settings",
      version: 3,
      migrate: (persisted, version) => migrateSettings(persisted, version) as SettingsStore,
      storage: createJSONStorage(() => localStorage),
      partialize: (s) => {
        const { set: _s, reset: _r, importJson: _i, ...rest } = s;
        void _s;
        void _r;
        void _i;
        return rest;
      },
    },
  ),
);

export function exportSettings(): string {
  const { set: _s, reset: _r, importJson: _i, ...rest } = useSettings.getState();
  void _s;
  void _r;
  void _i;
  return JSON.stringify({ app: "OTX.GNG", version: 3, settings: rest }, null, 2);
}
