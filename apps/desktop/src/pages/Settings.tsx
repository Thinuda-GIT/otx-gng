import { tr } from "../i18n";
import "../i18n/ui/pages_settings";
import { Download, Keyboard, RotateCcw, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Divider, PageHeader, Panel, Row, ToggleRow } from "../components/ui";
import { GlassBadge, GlassButton, GlassModal, GlassSegmented, GlassSelect, GlassSlider, GlassToggle } from "../design-system";
import { revertEverything } from "../lib/actions";
import { downloadText } from "../lib/dom";
import { useLive } from "../store/live";
import { exportSettings, useSettings, type Accent } from "../store/settings";
import { useUi } from "../store/ui";
import { APP_VERSION } from "../shell/Sidebar";
import { CoreBadge } from "../shell/CoreBadge";
import { backend } from "../backend";
import type { CoreConnection, CoreMetrics, SystemSnapshot } from "../backend/types";
import { isTauri } from "../lib/tauri";
import { CcByLink, DbIpCredit, NetworkNames } from "./settings/NetworkNames";
import { HudPreview } from "./settings/HudPreview";
import { PrivacyPanel } from "./settings/PrivacyPanel";
import { DiagnosticsPanel } from "./settings/DiagnosticsPanel";
import { makeBackup, readBackup } from "../lib/backup";
import { useProfiles } from "../store/profiles";
import { useBench } from "../store/bench";
import type { PageId } from "../store/ui";

/** Builds "Shift+Ctrl+Q"-style strings. Requires at least one modifier so plain typing is never stolen. */
export function shortcutFromEvent(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">): string | null {
  const k = e.key;
  if (["Control", "Shift", "Alt", "Meta"].includes(k)) return null;
  const mods = [e.shiftKey && "Shift", e.ctrlKey && "Ctrl", e.altKey && "Alt"].filter(Boolean) as string[];
  if (mods.length === 0) return null;
  const key = k.length === 1 ? k.toUpperCase() : /^F\d{1,2}$/.test(k) ? k : null;
  if (!key) return null;
  return [...mods, key].join("+");
}

const ACCENTS: { value: Accent; rgb: string }[] = [
  { value: "green", rgb: "30 242 160" },
  { value: "cyan", rgb: "45 226 255" },
  { value: "violet", rgb: "139 108 255" },
  { value: "red", rgb: "255 61 90" },
  { value: "amber", rgb: "255 176 32" },
];

type Capturing = null | "restartShortcut" | "restoreShortcut" | "benchShortcut" | "hudShortcut";

/** One hotkey: the combination, an on/off switch (Step 14: only hotkeys the user turned on are
 *  registered) and, inline, whether Windows refused it. */
function ShortcutRow(p: {
  label: string;
  hint: string | undefined;
  keyName: "restartShortcut" | "restoreShortcut" | "hudShortcut";
  onKey: "restartShortcutOn" | "restoreShortcutOn" | "hudShortcutOn";
  capturing: Capturing;
  setCapturing: (c: Capturing) => void;
  failures: string[];
}) {
  const { t } = useTranslation();
  const combo = useSettings((s) => s[p.keyName]);
  const on = useSettings((s) => s[p.onKey]);
  const set = useSettings((s) => s.set);
 // Another OTX.GNG hotkey with the same keys (Windows would refuse the second one).
  const twin = useSettings((s) => {
    const others = (["restartShortcut", "restoreShortcut", "hudShortcut", "benchShortcut"] as const).filter((k) => k !== p.keyName);
    return on && others.some((k) => s[k] === combo);
  });
  const taken = on && p.failures.includes(combo);
  const hint = p.capturing === p.keyName ? t("settings.shortcutHint") : twin ? t("settings.shortcutTwin") : taken ? t("settings.shortcutTaken") : !on ? [p.hint, t("settings.shortcutOff")].filter(Boolean).join(" ") : p.hint;
  return (
    <Row label={p.label} hint={hint} badge={taken ? <GlassBadge tone="warn">{t("settings.shortcutTakenBadge")}</GlassBadge> : undefined}>
      <div className="flex items-center gap-3">
        <GlassButton size="sm" icon={<Keyboard size={14} />} onClick={() => p.setCapturing(p.keyName)} aria-live="polite" disabled={!on}>
          {p.capturing === p.keyName ? tr("ui.pages_settings.pressKeys") : combo}
        </GlassButton>
        <GlassToggle label={tr("ui.pages_settings.registerThisHotkey", { label: p.label })} checked={on} onChange={(v) => set(p.onKey, v)} />
      </div>
    </Row>
  );
}

export function Settings() {
  const { t } = useTranslation();
  const s = useSettings();
  const subTab = useUi((x) => x.subTab.settings);
  const toast = useUi((x) => x.toast);
  const glass = useLive((x) => x.glass);
  const gpuTier = useLive((x) => x.gpuTier);
  const system = useLive((x) => x.system);
  const core = useLive((x) => x.core);
  const [capturing, setCapturing] = useState<Capturing>(null);
  const failures = useUi((x) => x.shortcutFailures);
  const [resetOpen, setResetOpen] = useState(false);
  const [revertOpen, setRevertOpen] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (subTab) document.getElementById(`settings-${subTab}`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [subTab]);

  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") return setCapturing(null);
      const sc = shortcutFromEvent(e);
      if (sc) {
        s.set(capturing, sc);
        setCapturing(null);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing, s]);

  const onImport = async (f: File | undefined) => {
    if (!f) return;
    const r = s.importJson(await f.text());
    toast(r.ok ? { tone: "ok", title: tr("ui.pages_settings.importedSettings", { applied: r.applied }) } : { tone: "error", title: tr("ui.pages_settings.importFailed"), body: r.error });
  };

  const backupRef = useRef<HTMLInputElement>(null);
  const backUp = () => {
    const settings = (JSON.parse(exportSettings()) as { settings: Record<string, unknown> }).settings;
    const b = makeBackup(settings, useProfiles.getState().profiles, useBench.getState().results);
    downloadText(`otx-gng-backup-${b.createdAt.slice(0, 10)}.json`, JSON.stringify(b, null, 2));
  };
  const restore = async (f: File | undefined) => {
    if (!f) return;
    try {
      const b = await readBackup(await f.text(), (exes) => backend.vetApps(exes));
      const r = s.importJson(JSON.stringify({ settings: b.settings }));
      for (const [id, p] of Object.entries(b.profiles)) useProfiles.getState().put(id, p);
      useBench.setState((st) => ({ results: { ...st.results, ...b.evidence } }));
      toast({
        tone: b.notes.length ? "warn" : "ok",
        title: tr("ui.pages_settings.backupRestored", { settings: r.applied, profiles: Object.keys(b.profiles).length, results: Object.keys(b.evidence).length }),
        body: b.notes.slice(0, 4).join(" ") || undefined,
      });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_settings.importFailed"), body: String((e as Error).message ?? e) });
    }
  };
  const go = useUi((x) => x.go);
  const elsewhere: [string, PageId, string?][] = [
    ["ui.pages_settings.whereSessions", "sessions"],
    ["ui.pages_settings.wherePresets", "boost"],
    ["ui.pages_settings.whereSensors", "usage"],
    ["ui.pages_settings.whereRam", "boost"],
  ];

  return (
    <div>
      <PageHeader
        title={t("settings.title")}
        actions={
          <>
            <GlassSelect
              label={t("settings.language")}
              value={s.language}
              onChange={(v) => {
                s.set("language", v);
                // Text built when the code loaded (lists, constants) is rebuilt by reloading.
                setTimeout(() => window.location.reload(), 50);
              }}
              options={[
                { value: "en-US", label: tr("ui.pages_settings.englishEnUs") },
                // The layout-test locale is for development builds (and stays reachable if chosen).
                ...(import.meta.env.DEV || s.language === "pseudo" ? [{ value: "pseudo" as const, label: tr("ui.pages_settings.pseudoLocale") }] : []),
              ]}
            />
            <GlassSelect
              label={t("settings.windowSize")}
              value={s.windowSize}
              onChange={(v) => s.set("windowSize", v)}
              options={[
                { value: "1280x720", label: "1280 × 720" },
                { value: "1440x810", label: "1440 × 810" },
                { value: "1600x900", label: "1600 × 900" },
                { value: "1920x1080", label: "1920 × 1080" },
              ]}
            />
          </>
        }
      />

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
        <div className="space-y-5">
          <Panel title={t("settings.appBehavior")}>
            <ToggleRow label={t("settings.launchOnStartup")} hint={t("settings.launchOnStartupHint")} checked={s.launchOnStartup} onChange={(v) => s.set("launchOnStartup", v)} />
            <Divider />
            <ToggleRow label={t("settings.minimizeToTray")} hint={t("settings.minimizeToTrayHint")} checked={s.minimizeToTray} onChange={(v) => s.set("minimizeToTray", v)} />
          </Panel>

          <Panel title={t("settings.notifications")}>
            <ToggleRow label={t("settings.alertOnStart")} checked={s.alertOnSessionStart} onChange={(v) => s.set("alertOnSessionStart", v)} />
            <Divider />
            <ToggleRow label={t("settings.serverUnavailable")} badge={<GlassBadge tone="recommended">{t("common.recommended")}</GlassBadge>} checked={s.serverUnavailableAlerts} onChange={(v) => s.set("serverUnavailableAlerts", v)} />
            <Divider />
            <ToggleRow label={tr("ui.pages_settings.holdToasts")} hint={tr("ui.pages_settings.holdToastsHint")} checked={s.holdToastsInGame} onChange={(v) => s.set("holdToastsInGame", v)} />
          </Panel>

          <Panel title={tr("ui.pages_settings.elsewhere")}>
            <ul className="space-y-1.5">
              {elsewhere.map(([key, page]) => (
                <li key={key} className="flex items-center justify-between gap-3 text-[13px] text-t2">
                  <span>{tr(key)}</span>
                  <GlassButton size="sm" onClick={() => go(page)}>
                    {tr("ui.pages_settings.open")}
                  </GlassButton>
                </li>
              ))}
            </ul>
          </Panel>

          <Panel title={t("settings.optimization")}>
            <ToggleRow label={tr("ui.pages_settings.startGameModeAutomatically")} hint={tr("ui.pages_settings.whenAGameFromYour")} checked={s.autoGameMode} onChange={(v) => s.set("autoGameMode", v)} />
            <Divider />
            <ToggleRow label={t("settings.realtime")} help={t("settings.realtimeHint")} badge={<GlassBadge tone="beta">{t("common.beta")}</GlassBadge>} checked={s.realtimeOptimization} onChange={(v) => s.set("realtimeOptimization", v)} />
            <Divider />
            <ToggleRow label={t("settings.smart")} help={t("settings.smartHint")} badge={<GlassBadge tone="recommended">{t("common.recommended")}</GlassBadge>} checked={s.smartOptimization} onChange={(v) => s.set("smartOptimization", v)} />
            <Divider />
            <ToggleRow
              label={t("settings.dualRoutes")}
              help={t("settings.dualRoutesHint")}
              hint={t("settings.dualRoutesDisabled")}
              badge={<GlassBadge tone="recommended">{t("common.recommended")}</GlassBadge>}
              checked={s.dualRoutes}
              onChange={(v) => s.set("dualRoutes", v)}
              disabled
            />
            <Divider />
            <Row label={t("settings.accuracy")} help={t("settings.accuracyHint")}>
              <GlassSegmented label={t("settings.accuracy")} size="sm" value={s.accuracy} onChange={(v) => s.set("accuracy", v)} options={[{ value: "low", label: tr("ui.pages_settings.low") }, { value: "medium", label: tr("ui.pages_settings.medium") }, { value: "high", label: tr("ui.pages_settings.high") }]} />
            </Row>
          </Panel>

          <Panel title={t("settings.advanced")}>
            <ToggleRow label={t("settings.hardware")} help={t("settings.hardwareHint")} checked={s.hardwareMonitoring} onChange={(v) => s.set("hardwareMonitoring", v)} />
            <Divider />
            <ShortcutRow label={t("settings.shortcut")} hint={undefined} keyName="restartShortcut" onKey="restartShortcutOn" capturing={capturing} setCapturing={setCapturing} failures={failures} />
            <Divider />
            <ShortcutRow label={t("settings.restoreShortcut")} hint={t("settings.restoreShortcutHint")} keyName="restoreShortcut" onKey="restoreShortcutOn" capturing={capturing} setCapturing={setCapturing} failures={failures} />
            <Divider />
            <Row label={t("settings.benchShortcut")} hint={capturing === "benchShortcut" ? t("settings.shortcutHint") : t("settings.benchShortcutHint")}>
              <GlassButton size="sm" icon={<Keyboard size={14} />} onClick={() => setCapturing("benchShortcut")} aria-live="polite">
                {capturing === "benchShortcut" ? tr("ui.pages_settings.pressKeys") : s.benchShortcut}
              </GlassButton>
            </Row>
            <Divider />
            <Row label={t("settings.redirection")} help={t("settings.redirectionHint")}>
              <GlassSelect
                label={t("settings.redirection")}
                value={s.redirectionMethod}
                onChange={(v) => s.set("redirectionMethod", v)}
                options={[
                  { value: "auto", label: tr("ui.pages_settings.automatic") },
                  { value: "firewall-qos", label: tr("ui.pages_settings.firewallQosOnlyNoDriver") },
                  { value: "wireguard", label: tr("ui.pages_settings.wireguardTunnelTier2") },
                ]}
              />
            </Row>
            <Divider />
            <Row label={t("settings.winNet")} hint={t("settings.winNetHint")}>
              <GlassButton size="sm" kind="destructive" onClick={() => setResetOpen(true)}>
                {t("settings.resetNet")}
              </GlassButton>
            </Row>
          </Panel>
        </div>

        <div className="space-y-5">
          <Panel title={t("settings.hud")} help={t("settings.hudHelp")}>
            <p className="mb-3 text-[13px] text-t2">{t("settings.hudIntro")}</p>
            <Row label={t("settings.hudStyle")}>
              <GlassSegmented label={t("settings.hudStyle")} size="sm" value={s.hudStyle} onChange={(v) => s.set("hudStyle", v)} options={[{ value: "minimal", label: tr("ui.pages_settings.minimal") }, { value: "neon", label: tr("ui.pages_settings.neon") }]} />
            </Row>
            <Divider />
            <Row label={t("settings.hudCorner")}>
              <GlassSelect
                label={t("settings.hudCorner")}
                value={s.hudCorner}
                onChange={(v) => s.set("hudCorner", v)}
                options={[
                  { value: "topLeft", label: tr("ui.pages_settings.topLeft") },
                  { value: "topRight", label: tr("ui.pages_settings.topRight") },
                  { value: "bottomLeft", label: tr("ui.pages_settings.bottomLeft") },
                  { value: "bottomRight", label: tr("ui.pages_settings.bottomRight") },
                ]}
              />
            </Row>
            <Divider />
            <ShortcutRow label={t("settings.hudShortcut")} hint={t("settings.hudShortcutHint")} keyName="hudShortcut" onKey="hudShortcutOn" capturing={capturing} setCapturing={setCapturing} failures={failures} />
            <HudPreview style={s.hudStyle} corner={s.hudCorner} />
            <p className="mt-3 text-[12px] text-t2">{t("settings.hudFullscreen")}</p>
          </Panel>

          <Panel title={t("settings.appearance")}>
            <Row label={t("settings.glassQuality")} help={t("settings.glassQualityHint")} hint={tr("ui.pages_settings.now", { glass: glass, GPUgpuTier: s.glassQuality === "auto" ? ` (GPU: ${gpuTier})` : "" })}>
              <GlassSegmented label={t("settings.glassQuality")} size="sm" value={s.glassQuality} onChange={(v) => s.set("glassQuality", v)} options={[{ value: "auto", label: tr("ui.pages_settings.auto") }, { value: "full", label: tr("ui.pages_settings.full") }, { value: "lite", label: tr("ui.pages_settings.lite") }, { value: "off", label: tr("ui.pages_settings.off") }]} />
            </Row>
            <Divider />
            <Row label={t("settings.reduceTransparency")} hint={tr("ui.pages_settings.systemFollowsTheWindowsTransparency")}>
              <GlassSegmented label={t("settings.reduceTransparency")} size="sm" value={s.reduceTransparency} onChange={(v) => s.set("reduceTransparency", v)} options={[{ value: "system", label: tr("ui.pages_settings.system") }, { value: "on", label: tr("ui.pages_settings.on") }, { value: "off", label: tr("ui.pages_settings.off") }]} />
            </Row>
            <Divider />
            <Row label={t("settings.reduceMotion")} hint={tr("ui.pages_settings.systemFollowsTheWindowsAnimation")}>
              <GlassSegmented label={t("settings.reduceMotion")} size="sm" value={s.reduceMotion} onChange={(v) => s.set("reduceMotion", v)} options={[{ value: "system", label: tr("ui.pages_settings.system") }, { value: "on", label: tr("ui.pages_settings.on") }, { value: "off", label: tr("ui.pages_settings.off") }]} />
            </Row>
            <Divider />
            <Row label={t("settings.accent")}>
              <div className="flex gap-2" role="radiogroup" aria-label={t("settings.accent")}>
                {ACCENTS.map((a) => (
                  <button
                    key={a.value}
                    type="button"
                    role="radio"
                    aria-checked={s.accent === a.value}
                    aria-label={tr(`ui.pages_settings.accent_${a.value}`)}
                    onClick={() => s.set("accent", a.value)}
                    className="h-7 w-7 rounded-full transition-transform hover:scale-110"
                    style={{ background: `rgb(${a.rgb})`, boxShadow: s.accent === a.value ? `0 0 0 2px var(--bg-0), 0 0 0 4px rgb(${a.rgb}), 0 0 16px rgb(${a.rgb})` : "inset 0 0 0 1px rgb(255 255 255 / .3)" }}
                  />
                ))}
              </div>
            </Row>
            <Divider />
            <Row label={t("settings.uiScale")}>
              <div className="w-56">
                <GlassSlider label={t("settings.uiScale")} min={1} max={2} step={0.1} value={s.uiScale} onChange={(v) => s.set("uiScale", Math.round(v * 10) / 10)} format={(v) => `${Math.round(v * 100)}%`} />
              </div>
            </Row>
            <Divider />
            <ToggleRow label={t("settings.sounds")} hint={tr("ui.pages_settings.offByDefault")} checked={s.uiSounds} onChange={(v) => s.set("uiSounds", v)} />
          </Panel>

          <div id="settings-core" className="scroll-mt-28" />
          <Panel title={t("settings.core")} help={t("settings.coreHelp")} right={<CoreBadge core={core} />}>
            <CoreDetails core={core} system={system} />
          </Panel>

          <Panel title={t("settings.compat")}>
            <div id="settings-compat" className="scroll-mt-28" />
            {system ? (
              <ul className="space-y-2">
                {system.info.antiCheats.map((a) => (
                  <li key={a.service} className="flex items-center justify-between gap-3">
                    <span className="text-t1">
                      {a.name} <span className="num text-[12px] text-t2">({a.service})</span>
                    </span>
                    <GlassBadge tone={a.running ? "warn" : "neutral"}>{a.running ? tr("ui.pages_settings.runningDriverModulesOff") : tr("ui.pages_settings.installedNotRunning")}</GlassBadge>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-t2">{tr("ui.pages_settings.detecting")}</p>
            )}
            <p className="mt-3 text-[13px] text-t2">
              {tr("ui.pages_settings.otxGngNeverInjectsInto")}
            </p>
          </Panel>

          <PrivacyPanel />

          <DiagnosticsPanel />

          <NetworkNames />

          <Panel title={t("settings.backups")}>
            <div className="flex flex-wrap gap-2">
              <GlassButton size="sm" icon={<Download size={14} />} onClick={() => downloadText("otx-gng-settings.json", exportSettings())}>
                {t("settings.export")}
              </GlassButton>
              <GlassButton size="sm" icon={<Upload size={14} />} onClick={() => fileRef.current?.click()}>
                {t("settings.import")}
              </GlassButton>
              <input ref={fileRef} type="file" accept="application/json,.json" hidden onChange={(e) => void onImport(e.target.files?.[0]).finally(() => (e.target.value = ""))} />
              <GlassButton size="sm" icon={<Download size={14} />} onClick={backUp}>
                {tr("ui.pages_settings.backUpAll")}
              </GlassButton>
              <GlassButton size="sm" icon={<Upload size={14} />} onClick={() => backupRef.current?.click()}>
                {tr("ui.pages_settings.restoreBackup")}
              </GlassButton>
              <input ref={backupRef} type="file" accept="application/json,.json" hidden onChange={(e) => void restore(e.target.files?.[0]).finally(() => (e.target.value = ""))} />
              <GlassButton size="sm" kind="destructive" icon={<RotateCcw size={14} />} onClick={() => setRevertOpen(true)}>
                {t("settings.revertAll")}
              </GlassButton>
            </div>
            <p className="mt-3 text-[13px] text-t2">{tr("ui.pages_settings.backupNote")}</p>
            <p className="mt-2 text-[13px] text-t2">{tr("ui.pages_settings.theAuditLogAndSystem")}</p>
          </Panel>

          <Panel title={t("settings.updates")}>
            <Row label={t("settings.channel")}>
              <GlassSegmented label={t("settings.channel")} size="sm" value={s.updateChannel} onChange={(v) => s.set("updateChannel", v)} options={[{ value: "stable", label: tr("ui.pages_settings.stable") }, { value: "beta", label: tr("ui.pages_settings.beta") }]} />
            </Row>
            <GlassButton size="sm" onClick={() => toast({ tone: "info", title: tr("ui.pages_settings.youAreOnTheDevelopment"), body: tr("ui.pages_settings.signedUpdatesFromGithubReleases") })}>
              {t("settings.checkUpdates")}
            </GlassButton>
          </Panel>

          <Panel title={t("settings.about")}>
            <div id="settings-about" className="scroll-mt-28" />
            <div className="flex items-center gap-4">
              <img src="/logo.svg" alt="" className="h-14 w-14" />
              <div>
                <div className="font-head text-2xl font-bold">OTX.GNG</div>
                <div className="text-t2">{t("brand.line")}</div>
                <div className="num text-[13px] text-t2">{tr("ui.pages_settings.version")}{" "}{APP_VERSION}{" "}{tr("ui.pages_settings.gpl30OrLater")}</div>
              </div>
            </div>
            <p className="mt-3 text-[13px] text-t2">{tr("ui.pages_settings.openSourceLicensesForEvery")}</p>
            <p className="mt-2 text-[13px] text-t2">
              {tr("ui.pages_settings.networkNamesWhenDownloaded")}{" "}<DbIpCredit />{tr("ui.pages_settings.licensedUnder")}<CcByLink />.
            </p>
          </Panel>

          {!isTauri() && <Panel title={t("settings.dev")}>
            <div id="settings-dev" className="scroll-mt-28" />
            <Row label={t("settings.simulateGame")} hint={t("settings.simulateGameHint")}>
              <GlassToggle label={t("settings.simulateGame")} checked={s.simulateGameId !== null} onChange={(v) => s.set("simulateGameId", v ? "valorant" : null)} />
            </Row>
          </Panel>}
        </div>
      </div>

      <GlassModal
        open={resetOpen}
        onClose={() => setResetOpen(false)}
        title={tr("ui.pages_settings.resetWindowsNetworkSettings")}
        footer={
          <>
            <GlassButton onClick={() => setResetOpen(false)}>{tr("ui.pages_settings.cancel")}</GlassButton>
            <GlassButton
              kind="destructive"
              onClick={() => {
                setResetOpen(false);
                toast({ tone: "info", title: tr("ui.pages_settings.previewOnly"), body: tr("ui.pages_settings.theCoreServicePerformsThe") });
              }}
            >
              {tr("ui.pages_settings.reset")}
            </GlassButton>
          </>
        }
      >
        {tr("ui.pages_settings.thisResetsTheTcpIp")}
      </GlassModal>

      <GlassModal
        open={revertOpen}
        onClose={() => setRevertOpen(false)}
        title={tr("ui.pages_settings.revertEverything")}
        footer={
          <>
            <GlassButton onClick={() => setRevertOpen(false)}>{tr("ui.pages_settings.cancel")}</GlassButton>
            <GlassButton
              kind="destructive"
              onClick={() => {
                setRevertOpen(false);
                void revertEverything();
              }}
            >
              {tr("ui.pages_settings.revertEverything2")}
            </GlassButton>
          </>
        }
      >
        {tr("ui.pages_settings.everyChangeOtxGngMade")}
      </GlassModal>
    </div>
  );
}

function CoreDetails({ core, system }: { core: CoreConnection | null; system: SystemSnapshot | null }) {
  const st = core?.status;
  return (
    <div className="space-y-2 text-[13px] text-t2">
      {st ? (
        <ul className="space-y-1">
          <li>
            {tr("ui.pages_settings.version")}{" "}<span className="num text-t1">{st.coreVersion}</span>{" "}{tr("ui.pages_settings.protocol")}{" "}{st.protocol} · {st.mode === "service" ? tr("ui.pages_settings.windowsService") : tr("ui.pages_settings.developerConsole")}
            {st.elevated ? "" : tr("ui.pages_settings.notElevated")}
          </li>
          <li>{tr("ui.pages_settings.safeMode")}{" "}{st.safeMode ? tr("ui.pages_settings.onPrivilegedModulesDisabled") : "off"}{" "}{tr("ui.pages_settings.dryRun")}{" "}{st.dryRun ? "on" : "off"}</li>
          {st.recoveredChanges > 0 && <li className="text-warn">{tr("ui.pages_settings.theWatchdogUndid")}{" "}{st.recoveredChanges}{" "}{tr("ui.pages_settings.temporaryChangeSLeftFrom")}</li>}
        </ul>
      ) : null}
      {st ? (
        <CoreCost />
      ) : (
        <p>
          {core?.link === "notRunning"
            ? tr("ui.pages_settings.theCoreServiceIsNot")
            : core?.link === "needsRepair"
              ? tr("ui.pages_settings.otxNeedsToBeRepaired")
              : core?.message ?? tr("ui.pages_settings.checking")}
          {core?.link === "needsRepair" && (
            <button type="button" className="ml-2 text-t1 underline underline-offset-2 hover:text-t1" onClick={() => void backend.restartApp()}>
              {tr("ui.pages_settings.restartOtxGng")}
            </button>
          )}
        </p>
      )}
      {system && (
        <p>
          {tr("ui.pages_settings.hardwareFacts")}{" "}{system.source === "core" ? tr("ui.pages_settings.fromTheCoreService") : system.source === "local" ? tr("ui.pages_settings.detectedByTheAppCore") : tr("ui.pages_settings.previewData")}.
        </p>
      )}
    </div>
  );
}

/** What the Core itself costs (Step 2). Refreshed every 5 s while this page is open. */
function CoreCost() {
  const [m, setM] = useState<CoreMetrics | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const load = () =>
      void backend
        .getCoreMetrics()
        .then((x) => {
          setM(x);
          setFailed(false);
        })
        .catch(() => setFailed(true));
    load();
    const h = setInterval(load, 5000);
    return () => clearInterval(h);
  }, []);
  if (failed) return <p>{tr("ui.pages_settings.theCoreDidNotReport")}</p>;
  if (!m) return <p>{tr("ui.pages_settings.readingTheCoreSOwn")}</p>;
  const mb = (b: number) => (b / 1_048_576).toFixed(1);
  return (
    <ul className="space-y-1" aria-label={tr("ui.pages_settings.coreServiceResourceUse")}>
      <li>
        {tr("ui.pages_settings.cpu")}{" "}<span className="num text-t1">{m.cpuAvgPctOfCore.toFixed(3)}%</span>{" "}{tr("ui.pages_settings.ofOneCoreOnAverage")}{(m.cpuTimeMs / 1000).toFixed(1)}{" "}{tr("ui.pages_settings.sCpuOver")}{" "}
        {Math.round(m.uptimeS / 60)}{" "}{tr("ui.pages_settings.min")}
      </li>
      <li>
        {tr("ui.pages_settings.memory")}{" "}<span className="num text-t1">{mb(m.privateBytes)} MB</span>{" "}{tr("ui.pages_settings.private")}{" "}{mb(m.workingSetBytes)}{" "}{tr("ui.pages_settings.mbWorkingSet")}
      </li>
      <li>{tr("ui.pages_settings.lastBackgroundSample")}{" "}{m.lastSampleUs == null ? tr("ui.pages_settings.noneYetNoGameSession") : <span className="num text-t1">{(m.lastSampleUs / 1000).toFixed(2)} ms</span>}</li>
      {m.etw.map((e) => (
        <li key={e.name}>
          {e.name}: {e.running ? "running" : tr("ui.pages_settings.offStartsOnlyWhenNeeded")}
          {e.running && (e.eventsLost > 0 || e.buffersLost > 0) ? (
            <span className="text-warn">
              {" "}
              · {e.eventsLost}{" "}{tr("ui.pages_settings.eventsAnd")}{" "}{e.buffersLost}{" "}{tr("ui.pages_settings.buffersLostNumbersMayBe")}
            </span>
          ) : e.running ? (
            tr("ui.pages_settings.noEventsLost")
          ) : null}
        </li>
      ))}
    </ul>
  );
}
