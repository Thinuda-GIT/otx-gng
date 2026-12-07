import { tr } from "../i18n";
import "../i18n/ui/pages_pcBoost";
import {
  AlertTriangle,
  ArrowDownWideNarrow,
  Cpu,
  Eraser,
  ExternalLink,
  FileCog,
  Gamepad2,
  Gauge,
  Globe,
  HardDrive,
  Keyboard,
  Layers,
  MemoryStick,
  Mouse,
  MousePointerClick,
  Network,
  Plus,
  Power,
  RefreshCw,
  Rocket,
  Search,
  SlidersHorizontal,
  Timer,
  Trash2,
  Trophy,
  Video,
  Wifi,
  Zap,
  type LucideIcon,
} from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import { backend } from "../backend";
import { TWEAK_CARDS, type TweakCard as TweakCardData } from "../backend/cards";
import { PRESET_VIEW, presetTargets, qualifiesOnlyWhatWorks } from "../lib/presets";
import type { DnsResult, DnsServer, ProcessGroup, RamCleanResult, RamMethod, RamStatus, Tweak, TweakPreset } from "../backend/types";
import { Divider, Empty, PageHeader, Panel, Row, Stat, ToggleRow } from "../components/ui";
import { ConfirmDialog, Glass, GlassBadge, TweakCard, GlassButton, GlassGauge, GlassModal, GlassSegmented, GlassSlider, GlassToggle, GlassTooltip } from "../design-system";
import { formatGB, isValidIPv4, timeAgo } from "../lib/format";
import { LEVEL_VIEW, manualSmartMethods } from "../lib/ramPolicy";
import { personal } from "../lib/benchProtocol";
import { useBench } from "../store/bench";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const ICONS: Record<string, LucideIcon> = {
  FileCog, Cpu, MousePointerClick, Keyboard, Gauge, Rocket, ArrowDownWideNarrow, Wifi, Video, Layers,
  HardDrive, MemoryStick, Search, Zap, Gamepad2, Mouse, Network, SlidersHorizontal, Timer,
};

type Tab = "tweaks" | "startup" | "background" | "ram" | "dns";

const StartupTab = lazy(() => import("./boost/StartupTab").then((m) => ({ default: m.StartupTab })));
const BackgroundTab = lazy(() => import("./boost/BackgroundTab").then((m) => ({ default: m.BackgroundTab })));

export function PcBoost() {
  const tab = (useUi((s) => s.subTab.boost) as Tab | undefined) ?? "tweaks";
  const setSubTab = useUi((s) => s.setSubTab);
  return (
    <div>
      <PageHeader title={tr("ui.pages_pcBoost.pcBoost")} subtitle={tr("ui.pages_pcBoost.systemTweaksStartupAndBackground")} tier={0} />
      <div className="mb-6">
        <GlassSegmented<Tab>
          role="tabs"
          label={tr("ui.pages_pcBoost.pcBoostSections")}
          value={tab}
          onChange={(v) => setSubTab("boost", v)}
          options={[
            { value: "tweaks", label: tr("ui.pages_pcBoost.systemTweaks"), icon: <SlidersHorizontal size={16} /> },
            { value: "startup", label: tr("ui.pages_pcBoost.startup"), icon: <Power size={16} /> },
            { value: "background", label: tr("ui.pages_pcBoost.background"), icon: <Layers size={16} /> },
            { value: "ram", label: tr("ui.pages_pcBoost.ramCleaner"), icon: <MemoryStick size={16} /> },
            { value: "dns", label: tr("ui.pages_pcBoost.dnsOptimizer"), icon: <Globe size={16} /> },
          ]}
        />
      </div>
      {tab === "tweaks" && <SystemTweaks />}
      {tab === "startup" && (
        <Suspense fallback={<div className="h-40 text-t2">{tr("ui.pages_pcBoost.loading")}</div>}>
          <StartupTab />
        </Suspense>
      )}
      {tab === "background" && (
        <Suspense fallback={<div className="h-40 text-t2">{tr("ui.pages_pcBoost.loading")}</div>}>
          <BackgroundTab />
        </Suspense>
      )}
      {tab === "ram" && <RamCleaner />}
      {tab === "dns" && <DnsOptimizer />}
    </div>
  );
}

/* ======================= System Tweaks ======================= */

const SCOPE_LABEL = { session: tr("ui.pages_pcBoost.onlyWhileAGameSession"), persistent: tr("ui.pages_pcBoost.staysUntilYouUndoIt"), repair: tr("ui.pages_pcBoost.repairKept"), user_choice: tr("ui.pages_pcBoost.yourChoiceKept") } as const;

function SystemTweaks() {
  const [tweaks, setTweaks] = useState<Tweak[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [preset, setPreset] = useState<TweakPreset>("custom");
  const [ask, setAsk] = useState<{ preset: Exclude<TweakPreset, "custom">; changes: string[] } | null>(null);
  const [sheet, setSheet] = useState<Tweak | null>(null);
  const [preview, setPreview] = useState<{ title: string; changes: string[] } | null>(null);
  const dryRun = useSettings((s) => s.dryRun);
  const preferred = useSettings((s) => s.preferredPreset);
  const presetOffered = useSettings((s) => s.presetOffered);
  const setSetting = useSettings((s) => s.set);
  const toast = useUi((s) => s.toast);
  const go = useUi((s) => s.go);
  const logActivity = useUi((s) => s.logActivity);

  const load = () => void backend.getTweaks().then(setTweaks);
  useEffect(load, []);

  const toggle = async (t: Tweak, on: boolean) => {
    setBusy(t.id);
    const r = await backend.setTweak(t.id, on, dryRun);
    setBusy(null);
    if (!r.ok) {
      toast({ tone: "error", title: tr("ui.pages_pcBoost.couldNotChange", { title: t.title }), body: r.error });
      return;
    }
    if (dryRun) {
      setPreview({ title: tr("ui.pages_pcBoost.dryRun", { onapplyrevert: on ? "apply" : "revert", title: t.title }), changes: r.changes });
      return;
    }
    setPreset("custom");
    logActivity(`${on ? "Applied" : "Reverted"}: ${t.title}`);
    if (t.requiresReboot) toast({ tone: "info", title: tr("ui.pages_pcBoost.rebootRequired"), body: tr("ui.pages_pcBoost.takesEffectAfterARestart", { title: t.title }) });
    load();
  };

  /** Every preset shows what it would change (a dry run) and asks first. */
  const choosePreset = async (p: TweakPreset) => {
    if (p === "custom") {
      setPreset(p);
      return;
    }
    setBusy("preset");
    const r = await backend.applyPreset(p, true);
    setBusy(null);
    setAsk({ preset: p, changes: r.changes });
  };

  const applyPreset = async (p: Exclude<TweakPreset, "custom">) => {
    setAsk(null);
    setSetting("presetOffered", true);
    if (dryRun) {
      setPreview({ title: tr("ui.pages_pcBoost.dryRunPreset", { label: PRESET_VIEW[p].label }), changes: (await backend.applyPreset(p, true)).changes });
      return;
    }
    setBusy("preset");
    const r = await backend.applyPreset(p, false);
    setBusy(null);
    setPreset(p);
    if (!r.ok) toast({ tone: "warn", title: tr("ui.pages_pcBoost.someTweaksDidnTApply"), body: r.error });
    else toast({ tone: "ok", title: tr("ui.pages_pcBoost.applied", { label: PRESET_VIEW[p].label }), body: r.changes.length === 0 ? tr("ui.pages_pcBoost.nothingNeededToChange") : tr("ui.pages_pcBoost.valuesChangedEachOneIs", { length: r.changes.length }) });
    logActivity(tr("ui.pages_pcBoost.presetApplied", { label: PRESET_VIEW[p].label }));
    load();
  };

  const grouped = useMemo(() => {
    const order: Tweak["group"][] = ["game", "system", "input", "power", "network"];
    const names = { game: tr("ui.pages_pcBoost.games"), system: tr("ui.pages_pcBoost.system"), input: tr("ui.pages_pcBoost.input"), power: tr("ui.pages_pcBoost.power"), network: tr("ui.pages_pcBoost.network") };
    // Switchable tweaks first; held-back ones after them.
    const sorted = [...tweaks].sort((a, b) => Number(b.supported) - Number(a.supported));
    return order.map((g) => ({ id: g, name: names[g], items: sorted.filter((t) => t.group === g) })).filter((g) => g.items.length);
  }, [tweaks]);
  const owwCount = useMemo(() => presetTargets("onlyWhatWorks", tweaks).size, [tweaks]);
  const benchResults = useBench((x) => x.results);
  const sysInfo = useLive((x) => x.system?.info ?? null);

  return (
    <div>
      {!presetOffered && preferred !== "custom" && preferred !== "default" && (
        <Glass className="mb-4 flex flex-wrap items-center gap-3 p-4" variant="clear" role="note">
          <span className="flex-1 text-t1">
            {tr("ui.pages_pcBoost.inTheFirstRunWizard")}{" "}<b>{PRESET_VIEW[preferred].label}</b>{tr("ui.pages_pcBoost.nothingHasBeenAppliedYet")}
          </span>
          <GlassButton size="sm" kind="primary" onClick={() => void choosePreset(preferred)} disabled={busy !== null}>
            {tr("ui.pages_pcBoost.reviewAndApply")}
          </GlassButton>
          <GlassButton size="sm" kind="ghost" onClick={() => setSetting("presetOffered", true)}>
            {tr("ui.pages_pcBoost.notNow")}
          </GlassButton>
        </Glass>
      )}
      <Glass className="mb-5 flex flex-wrap items-center justify-between gap-4 p-4" variant="clear">
        <div className="flex flex-wrap items-center gap-3">
          <span className="font-medium text-t1">{tr("ui.pages_pcBoost.preset")}</span>
          <GlassSegmented<TweakPreset>
            label={tr("ui.pages_pcBoost.tweakPreset")}
            value={preset}
            onChange={(v) => void choosePreset(v)}
            options={[
              { value: "default", label: tr("ui.pages_pcBoost.default") },
              { value: "onlyWhatWorks", label: tr("ui.pages_pcBoost.onlyWhatWorks", { owwCount: owwCount }) },
              { value: "high", label: tr("ui.pages_pcBoost.highPerformance") },
              { value: "custom", label: tr("ui.pages_pcBoost.custom") },
            ]}
          />
          <GlassTooltip text={tr("ui.pages_pcBoost.recommendedCustomIsWhateverYou", { label: PRESET_VIEW.default.label, help: PRESET_VIEW.default.help, label2: PRESET_VIEW.onlyWhatWorks.label, help2: PRESET_VIEW.onlyWhatWorks.help, label3: PRESET_VIEW.high.label, help3: PRESET_VIEW.high.help })} />
        </div>
        <label className="flex items-center gap-3">
          <span className="text-t1">{tr("ui.pages_pcBoost.dryRun2")}</span>
          <GlassTooltip text={tr("ui.pages_pcBoost.showsExactlyWhatWouldChange")} />
          <GlassToggle label={tr("ui.pages_pcBoost.dryRun2")} checked={dryRun} onChange={(v) => setSetting("dryRun", v)} />
        </label>
      </Glass>

      {grouped.map((g) => (
        <section key={g.id} className="mb-6" aria-label={g.name}>
          <h2 className="otx-section-title mb-3">{g.name}</h2>
          <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
            {g.items.map((t) => {
              const Icon = ICONS[t.icon] ?? SlidersHorizontal;
              const card = TWEAK_CARDS.find((c) => c.id === t.id);
              const warn = t.notRecommendedIf.some((r) => r.matches);
              return (
                <TweakCard
                  key={t.id}
                  icon={<Icon size={20} aria-hidden />}
                  name={t.title}
                  description={t.description}
                  risk={t.risk}
                  evidence={t.evidence}
                  helpsWhen={card?.helpsWhen ?? []}
                  doesNotHelpWhen={card?.doesNotHelpWhen ?? []}
                  sideEffects={card?.sideEffects ?? []}
                  restart={card?.restart ?? (t.requiresReboot ? "reboot" : "none")}
                  heldBack={t.supported ? undefined : (t.unsupportedReason ?? tr("ui.pages_pcBoost.notAvailableOnThisPc"))}
                  state={busy === t.id ? "pending" : t.enabled ? "applied" : "off"}
                  disabled={busy === "preset"}
                  onToggle={(v) => void toggle(t, v)}
                  onTest={card ? () => go("benchmark", `ab:${t.id}`) : undefined}
                  personal={personal(benchResults[t.id], sysInfo)}
                  badges={
                    <>
                      {t.beta && <GlassBadge tone="beta">{tr("ui.pages_pcBoost.experimental")}</GlassBadge>}
                      {qualifiesOnlyWhatWorks(t) && <GlassBadge tone="recommended">{tr("ui.pages_pcBoost.onlyWhatWorks2")}</GlassBadge>}
                      {t.supported && (t.notRecommendedIf.length > 0 || t.conflictNote) && (
                        <button type="button" onClick={() => setSheet(t)} className={`inline-flex items-center gap-1 text-[12px] underline-offset-2 hover:underline ${warn ? "text-warn" : "text-t2"}`}>
                          {warn && <AlertTriangle size={12} aria-hidden />}
                          {warn ? tr("ui.pages_pcBoost.notRecommendedForThisPc") : tr("ui.pages_pcBoost.notRecommendedIf")}
                        </button>
                      )}
                    </>
                  }
                  details={card && <CardDetails card={card} />}
                />
              );
            })}
          </div>
        </section>
      ))}

      <p className="text-[13px] text-t2">
        {tr("ui.pages_pcBoost.neverIncludedTurningOffDefender")}
      </p>

      <ConfirmDialog
        open={ask !== null}
        title={ask ? tr("ui.pages_pcBoost.apply", { label: PRESET_VIEW[ask.preset].label }) : ""}
        intro={ask ? `${PRESET_VIEW[ask.preset].help}${ask.changes.length === 0 ? " Nothing needs to change on this PC." : ""}` : undefined}
        changes={ask?.changes ?? []}
        confirmLabel={dryRun ? tr("ui.pages_pcBoost.runDry") : tr("ui.pages_pcBoost.apply2")}
        onConfirm={() => ask && void applyPreset(ask.preset)}
        onCancel={() => setAsk(null)}
      />

      <GlassModal open={sheet !== null} onClose={() => setSheet(null)} title={sheet?.title ?? ""}>
        {sheet && (
          <div className="space-y-4">
            {sheet.notRecommendedIf.length > 0 && (
              <div>
                <div className="mb-2 font-medium text-t1">{tr("ui.pages_pcBoost.notRecommendedIfCheckedAgainst")}</div>
                <ul className="space-y-2">
                  {sheet.notRecommendedIf.map((r) => (
                    <li key={r.label} className="flex items-center gap-2">
                      <GlassBadge tone={r.matches ? "warn" : "ok"}>{r.matches ? tr("ui.pages_pcBoost.appliesToThisPc") : tr("ui.pages_pcBoost.notThisPc")}</GlassBadge>
                      <span className="text-t1">{r.label}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {sheet.conflictNote && (
              <div>
                <div className="mb-1 font-medium text-t1">{tr("ui.pages_pcBoost.knownConflictAndHowIt")}</div>
                <p>{sheet.conflictNote}</p>
              </div>
            )}
          </div>
        )}
      </GlassModal>

      <GlassModal open={preview !== null} onClose={() => setPreview(null)} title={preview?.title ?? ""} footer={<GlassButton onClick={() => setPreview(null)}>{tr("ui.pages_pcBoost.close")}</GlassButton>}>
        {preview && (preview.changes.length === 0 ? <p>{tr("ui.pages_pcBoost.nothingWouldChange")}</p> : <ul className="num list-disc space-y-1.5 pl-5 text-[13px] text-t1">{preview.changes.map((c, i) => <li key={i}>{c}</li>)}</ul>)}
        <p className="mt-4 text-[13px]">{tr("ui.pages_pcBoost.nothingWasChangedTurnOff")}</p>
      </GlassModal>
    </div>
  );
}

/** The Part 5 fields beyond the three lists: problem, mechanism, scope, how to measure, sources. */
function CardDetails({ card }: { card: TweakCardData }) {
  return (
    <dl className="grid gap-3 border-t border-white/[0.06] pt-3 md:grid-cols-2">
      <div>
        <dt className="font-medium text-t1">{tr("ui.pages_pcBoost.theProblemItAddresses")}</dt>
        <dd>{card.problem}</dd>
      </div>
      <div>
        <dt className="font-medium text-t1">{tr("ui.pages_pcBoost.whatItChanges")}</dt>
        <dd>
          {card.mechanism.summary}
          {card.mechanism.changes.length > 0 && (
            <ul className="num mt-1 list-disc space-y-0.5 pl-4 text-[12px]">
              {card.mechanism.changes.map((c) => (
                <li key={c} className="break-all">
                  {c}
                </li>
              ))}
            </ul>
          )}
        </dd>
      </div>
      <div>
        <dt className="font-medium text-t1">{tr("ui.pages_pcBoost.scope")}</dt>
        <dd>
          {SCOPE_LABEL[card.scope]}
          {card.preconditions.length > 0 && <>{" "}{tr("ui.pages_pcBoost.needs")}{" "}{card.preconditions.join("; ")}</>}
        </dd>
      </div>
      <div>
        <dt className="font-medium text-t1">{tr("ui.pages_pcBoost.howToTellIfIt")}{card.successMetric.measure})</dt>
        <dd>{card.successMetric.testPlan}</dd>
      </div>
      {card.sources.length > 0 && (
        <div className="md:col-span-2">
          <dt className="font-medium text-t1">{tr("ui.pages_pcBoost.sources")}</dt>
          <dd className="flex flex-wrap gap-x-4 gap-y-1">
            {card.sources.map((u) => (
              <a key={u} href={u} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 underline underline-offset-2 hover:text-t1">
                {new URL(u).hostname.replace(/^www\./, "")}
                <ExternalLink size={11} aria-hidden />
              </a>
            ))}
          </dd>
        </div>
      )}
    </dl>
  );
}

/* ======================= RAM Cleaner ======================= */

/** `smart` says when Smart mode uses the method: under pressure, only when Critical, or never. */
const METHODS: { id: RamMethod; label: string; help: string; smart: "pressure" | "critical" | "never" }[] = [
  { id: "memoryPriority", label: tr("ui.pages_pcBoost.lowerMemoryPriorityOfBackground"), help: tr("ui.pages_pcBoost.windowsTrimsLowPriorityPages"), smart: "pressure" },
  { id: "trimWorkingSets", label: tr("ui.pages_pcBoost.trimWorkingSetsOfBackground"), help: tr("ui.pages_pcBoost.movesIdlePagesOfBackground"), smart: "pressure" },
  { id: "flushModified", label: tr("ui.pages_pcBoost.flushTheModifiedPageList"), help: tr("ui.pages_pcBoost.writesChangedPagesToDisk"), smart: "pressure" },
  { id: "purgeLowPriorityStandby", label: tr("ui.pages_pcBoost.purgeLowPriorityStandbyMemory"), help: tr("ui.pages_pcBoost.dropsOnlyTheLeastUseful"), smart: "critical" },
  { id: "purgeStandby", label: tr("ui.pages_pcBoost.purgeTheWholeStandbyList"), help: tr("ui.pages_pcBoost.emptiesAllCachedFileData"), smart: "critical" },
  { id: "trimFileCache", label: tr("ui.pages_pcBoost.trimTheSystemFileCache"), help: tr("ui.pages_pcBoost.shrinksTheCacheWindowsKeeps"), smart: "never" },
];

function RamCleaner() {
  const s = useSettings();
  const toast = useUi((x) => x.toast);
  const logActivity = useUi((x) => x.logActivity);
  const [status, setStatus] = useState<RamStatus | null>(null);
  const [history, setHistory] = useState<RamCleanResult[]>([]);
  const [manual, setManual] = useState<RamMethod[]>(["memoryPriority", "trimWorkingSets"]);
  const [cleaning, setCleaning] = useState(false);
  const [picker, setPicker] = useState(false);
  const [healthyAsk, setHealthyAsk] = useState(false);

  const refresh = () => {
    void backend.getRamStatus().then(setStatus);
    void backend.getRamHistory().then(setHistory);
  };
  useEffect(() => {
    refresh();
    const h = setInterval(() => void backend.getRamStatus().then(setStatus), 2000);
    return () => clearInterval(h);
  }, []);

  const level = status?.status ?? "healthy";
  const methods = s.ramSmartMode ? manualSmartMethods(level) : manual;

  const clean = async (confirmed = false) => {
    // A manual Clean always does what the user asked, but on healthy memory it explains first.
    if (!confirmed && level === "healthy") {
      setHealthyAsk(true);
      return;
    }
    setHealthyAsk(false);
    setCleaning(true);
    const r = await backend.cleanRam(methods, "manual");
    setCleaning(false);
    toast({
      tone: r.freedMB > 0 ? "ok" : "info",
      title: r.freedMB > 0 ? tr("ui.pages_pcBoost.mbMoreMemoryAvailable", { freedMB: r.freedMB }) : tr("ui.pages_pcBoost.noMeasurableChange"),
      body: tr("ui.pages_pcBoost.measuredAvailableMemory", { availableBeforeMB: formatGB(r.availableBeforeMB), availableAfterMB: formatGB(r.availableAfterMB) }),
    });
    logActivity(tr("ui.pages_pcBoost.ramCleanedMb", { freedMB: r.freedMB }));
    refresh();
  };

  const usedPct = status ? (status.usedMB / status.totalMB) * 100 : 0;
  const view = LEVEL_VIEW[level];

  return (
    <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1fr_1.1fr]">
      <div className="space-y-5">
        <Panel title={tr("ui.pages_pcBoost.memory")} help={tr("ui.pages_pcBoost.usedInUseByApps")}>
          {status ? (
            <div className="flex flex-col items-center gap-6 sm:flex-row">
              <GlassGauge value={usedPct} color={level === "critical" ? "var(--rgb-red)" : level === "pressure" ? "var(--rgb-amber)" : "var(--rgb-green)"} label={tr("ui.pages_pcBoost.used")} />
              <div className="grid flex-1 grid-cols-3 gap-4">
                <Stat label={tr("ui.pages_pcBoost.used2")} value={formatGB(status.usedMB)} />
                <Stat label={tr("ui.pages_pcBoost.free")} value={formatGB(status.availableMB)} color="var(--accent-green)" />
                <Stat label={tr("ui.pages_pcBoost.total")} value={formatGB(status.totalMB, 0)} />
                <div className="col-span-3">
                  <div className="flex items-center gap-2">
                    <GlassBadge tone={view.tone}>{view.label}</GlassBadge>
                    <span className="text-[13px] text-t2">{status.reason}</span>
                  </div>
                  {status.hardFaultsPerSec !== null && (
                    <div className="num mt-1 text-[13px] text-t2">{tr("ui.pages_pcBoost.hardFaults")}{" "}{Math.round(status.hardFaultsPerSec)}/s (reads from disk because memory was paged out)</div>
                  )}
                  <div className="mt-3">
                    <GlassButton kind="primary" size="lg" icon={<Eraser size={18} />} loading={cleaning} onClick={() => void clean()}>
                      {tr("ui.pages_pcBoost.clean")}
                    </GlassButton>
                  </div>
                </div>
              </div>
            </div>
          ) : (
            <div className="h-40 text-t2">{tr("ui.pages_pcBoost.measuring")}</div>
          )}
          <p className="mt-4 text-[13px] text-t2">
            {tr("ui.pages_pcBoost.honestNoteSpareMemoryIs")}
          </p>
        </Panel>

        <Panel title={tr("ui.pages_pcBoost.cleaningMethods")}>
          <ToggleRow label={tr("ui.pages_pcBoost.smartMode")} badge={<GlassBadge tone="recommended">{tr("ui.pages_pcBoost.recommended")}</GlassBadge>} hint={tr("ui.pages_pcBoost.automaticCleanupsOnlyWhenMemory")} checked={s.ramSmartMode} onChange={(v) => s.set("ramSmartMode", v)} />
          <Divider />
          <ul className="mt-3 space-y-2.5">
            {METHODS.map((m) => {
              const checked = s.ramSmartMode ? m.smart !== "never" : manual.includes(m.id);
              return (
                <li key={m.id} className="flex items-center gap-3">
                  <input
                    id={`m-${m.id}`}
                    type="checkbox"
                    className="otx-check"
                    checked={checked}
                    disabled={s.ramSmartMode}
                    onChange={(e) => setManual((xs) => (e.target.checked ? [...xs, m.id] : xs.filter((x) => x !== m.id)))}
                  />
                  <label htmlFor={`m-${m.id}`} className="flex-1 text-t1">
                    {m.label}
                    {s.ramSmartMode && m.smart === "critical" && <span className="ml-2 text-[12px] text-t2">{tr("ui.pages_pcBoost.onlyWhenCritical")}</span>}
                  </label>
                  <GlassTooltip text={m.help} />
                </li>
              );
            })}
          </ul>
          <p className="mt-4 text-[13px] text-t2">{tr("ui.pages_pcBoost.neverTouchedTheGameProtected")}</p>
        </Panel>
      </div>

      <div className="space-y-5">
        <Panel title={tr("ui.pages_pcBoost.routine")}>
          <ToggleRow label={tr("ui.pages_pcBoost.automateCleanups")} checked={s.ramAutoClean} onChange={(v) => s.set("ramAutoClean", v)} />
          <div className={`space-y-1 pl-1 ${s.ramAutoClean ? "" : "pointer-events-none opacity-50"}`} aria-disabled={!s.ramAutoClean}>
            <CheckRow label={tr("ui.pages_pcBoost.whenAGameStartsAnd")} checked={s.ramOnGameStart} onChange={(v) => s.set("ramOnGameStart", v)} />
            <CheckRow label={tr("ui.pages_pcBoost.whenMemoryTurnsUnderPressure")} checked={s.ramOnStatus} onChange={(v) => s.set("ramOnStatus", v)} />
            <div className="flex items-center gap-3 py-1.5">
              <input id="ram-sched" type="checkbox" className="otx-check" checked={s.ramScheduleOn} onChange={(e) => s.set("ramScheduleOn", e.target.checked)} />
              <label htmlFor="ram-sched" className="text-t1">
                {tr("ui.pages_pcBoost.every")}
              </label>
              <div className="w-56">
                <GlassSlider label={tr("ui.pages_pcBoost.hoursBetweenCleanups")} min={1} max={24} value={s.ramEveryHours} onChange={(v) => s.set("ramEveryHours", v)} format={(v) => `${v} h`} disabled={!s.ramScheduleOn} />
              </div>
            </div>
            {s.ramScheduleOn && (
              <p className="flex items-start gap-2 text-[13px] text-warn" role="note">
                <AlertTriangle size={14} className="mt-0.5 shrink-0" aria-hidden />
                {tr("ui.pages_pcBoost.timedCleanupsRunEvenWhen")}
              </p>
            )}
          </div>
          <p className="mt-3 text-[13px] text-t2">
            {tr("ui.pages_pcBoost.beforeLaunchCleaningIsGuaranteed")}
          </p>
        </Panel>

        <Panel
          title={tr("ui.pages_pcBoost.keepYourEssentialAppsUntouched")}
          right={
            <GlassButton size="sm" icon={<Plus size={14} />} onClick={() => setPicker(true)}>
              {tr("ui.pages_pcBoost.addApp")}
            </GlassButton>
          }
        >
          {s.ramAllowList.length === 0 ? (
            <Empty>{tr("ui.pages_pcBoost.noAppsOnTheAllow")}</Empty>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {s.ramAllowList.map((a) => (
                <li key={a} className="glass glass--clear flex h-9 items-center gap-2 pl-3 pr-1.5" style={{ ["--radius" as string]: "999px" }}>
                  <span className="num text-[13px]">{a}</span>
                  <button type="button" aria-label={tr("ui.pages_pcBoost.remove", { a: a })} onClick={() => s.set("ramAllowList", s.ramAllowList.filter((x) => x !== a))} className="inline-flex h-6 w-6 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1">
                    <Trash2 size={13} aria-hidden />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Panel>

        <Panel title={tr("ui.pages_pcBoost.history")}>
          {history.length === 0 ? (
            <Empty>{tr("ui.pages_pcBoost.noCleanupsYet")}</Empty>
          ) : (
            <ul className="divide-y divide-white/[0.06]">
              {history.slice(0, 8).map((h) => (
                <li key={h.id} className="flex items-center justify-between py-2 text-sm">
                  <span className="num text-t1">
                    {formatGB(h.availableBeforeMB)} → {formatGB(h.availableAfterMB)}{" "}{tr("ui.pages_pcBoost.available")}{h.freedMB >= 0 ? "+" : ""}
                    {h.freedMB}{" "}{tr("ui.pages_pcBoost.mb")}
                  </span>
                  <span className="text-t2">
                    {h.trigger} · {timeAgo(h.at)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      </div>

      <ConfirmDialog
        open={healthyAsk}
        title={tr("ui.pages_pcBoost.memoryIsHealthy")}
        intro="Windows is using spare memory as a cache for files you used recently, which makes them open faster. Cleaning now throws that cache away, so things may feel slower for a while as Windows reads them from disk again."
        changes={methods.map((m) => METHODS.find((x) => x.id === m)?.label ?? m)}
        confirmLabel={tr("ui.pages_pcBoost.cleanAnyway")}
        onConfirm={() => void clean(true)}
        onCancel={() => setHealthyAsk(false)}
      />

      <ProcessPicker
        open={picker}
        onClose={() => setPicker(false)}
        onPick={(exe) => {
          if (!s.ramAllowList.includes(exe)) s.set("ramAllowList", [...s.ramAllowList, exe]);
          setPicker(false);
        }}
      />
    </div>
  );
}

function CheckRow({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  const id = `cr-${label.replace(/\W+/g, "-")}`;
  return (
    <div className="flex items-center gap-3 py-1.5">
      <input id={id} type="checkbox" className="otx-check" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <label htmlFor={id} className="text-t1">
        {label}
      </label>
    </div>
  );
}

export function ProcessPicker({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (exe: string) => void }) {
  const [procs, setProcs] = useState<ProcessGroup[]>([]);
  const [q, setQ] = useState("");
  useEffect(() => {
    if (open) void backend.getProcesses().then(setProcs);
  }, [open]);
  const list = procs.filter((p) => !p.protected && (p.name + p.exe).toLowerCase().includes(q.toLowerCase()));
  return (
    <GlassModal open={open} onClose={onClose} title={tr("ui.pages_pcBoost.addAnApp")}>
      <input className="otx-input mb-3" type="search" placeholder={tr("ui.pages_pcBoost.filterRunningApps")} value={q} onChange={(e) => setQ(e.target.value)} aria-label={tr("ui.pages_pcBoost.filterRunningApps")} />
      <ul className="max-h-72 space-y-1 overflow-y-auto">
        {list.map((p) => (
          <li key={p.id}>
            <button type="button" onClick={() => onPick(p.exe)} className="flex w-full items-center justify-between rounded-[12px] px-3 py-2 text-left hover:bg-white/[0.07]">
              <span className="text-t1">{p.name}</span>
              <span className="num text-[13px] text-t2">{p.exe}</span>
            </button>
          </li>
        ))}
      </ul>
      <p className="mt-3 text-[13px]">{tr("ui.pages_pcBoost.aFilePickerForApps")}</p>
    </GlassModal>
  );
}

/* ======================= DNS Optimizer ======================= */

function DnsOptimizer() {
  const toast = useUi((x) => x.toast);
  const logActivity = useUi((x) => x.logActivity);
  const [servers, setServers] = useState<DnsServer[]>([]);
  const [results, setResults] = useState<DnsResult[]>([]);
  const [progress, setProgress] = useState<number | null>(null);
  const [updatedAt, setUpdatedAt] = useState<number | null>(null);
  const [active, setActive] = useState<string | null>(null);
  const [applying, setApplying] = useState<string | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const [newName, setNewName] = useState("");
  const [newIp, setNewIp] = useState("");

  useEffect(() => {
    void backend.getDnsServers().then(setServers);
    void backend.getActiveDns().then(setActive);
  }, []);

  const run = async () => {
    setProgress(0);
    const r = await backend.benchmarkDns((d, t) => setProgress(d / t));
    setResults(r);
    setUpdatedAt(Date.now());
    setProgress(null);
  };

  const ranked = useMemo(() => {
    const byId = new Map(results.map((r) => [r.serverId, r]));
    return servers
      .map((s) => ({ s, r: byId.get(s.id) }))
      .sort((a, b) => {
        const am = a.r && a.r.failures < a.r.samples ? a.r.medianMs : Infinity;
        const bm = b.r && b.r.failures < b.r.samples ? b.r.medianMs : Infinity;
        return am - bm;
      });
  }, [servers, results]);

  const fastest = ranked[0]?.r && ranked[0].r.failures < ranked[0].r.samples ? ranked[0].s.id : null;

  const choose = async (s: DnsServer) => {
    setApplying(s.id);
    await backend.applyDns(s.id);
    setApplying(null);
    setActive(s.id);
    toast({ tone: "ok", title: tr("ui.pages_pcBoost.dnsSetTo", { name: s.name }), body: tr("ui.pages_pcBoost.appliedToTheActiveAdapter") });
    logActivity(tr("ui.pages_pcBoost.dnsSetTo", { name: s.name }));
  };

  const ipValid = isValidIPv4(newIp);

  return (
    <div className="space-y-5">
      <p className="flex items-center gap-2 text-t1" role="note">
        <GlassBadge tone="info">{tr("ui.pages_pcBoost.whatItDoes")}</GlassBadge>
        {tr("ui.pages_pcBoost.fasterLookupsWhenConnectionsStart")}
      </p>
      <Glass className="flex flex-wrap items-center justify-between gap-4 p-4" variant="clear">
        <div className="text-t2">
          {tr("ui.pages_pcBoost.realDnsQueriesForUncached")}
          {updatedAt && <span className="ml-2 text-t1">{tr("ui.pages_pcBoost.updated")}{" "}{timeAgo(updatedAt)}</span>}
        </div>
        <div className="flex gap-2">
          <GlassButton size="sm" icon={<Plus size={14} />} onClick={() => setAddOpen(true)}>
            {tr("ui.pages_pcBoost.addServer")}
          </GlassButton>
          <GlassButton
            size="sm"
            kind="ghost"
            onClick={() =>
              void backend.resetDns().then(() => {
                setActive(null);
                toast({ tone: "ok", title: tr("ui.pages_pcBoost.windowsDefaultDnsRestored") });
              })
            }
          >
            {tr("ui.pages_pcBoost.resetWindowsDefault")}
          </GlassButton>
          <GlassButton kind="primary" size="sm" icon={<RefreshCw size={14} />} loading={progress !== null} onClick={() => void run()}>
            {tr("ui.pages_pcBoost.runBenchmark")}
          </GlassButton>
        </div>
      </Glass>

      {progress !== null && (
        <div className="otx-progress" role="progressbar" aria-valuenow={Math.round(progress * 100)} aria-valuemin={0} aria-valuemax={100}>
          <span style={{ width: `${progress * 100}%` }} />
        </div>
      )}

      <Glass className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-white/[0.08] text-left text-[12px] uppercase tracking-wider text-t2">
              <th className="px-5 py-3 font-semibold">#</th>
              <th className="py-3 font-semibold">{tr("ui.pages_pcBoost.server")}</th>
              <th className="py-3 font-semibold">{tr("ui.pages_pcBoost.addresses")}</th>
              <th className="py-3 text-right font-semibold">{tr("ui.pages_pcBoost.median")}</th>
              <th className="py-3 text-right font-semibold">{tr("ui.pages_pcBoost.jitter")}</th>
              <th className="py-3 text-right font-semibold">{tr("ui.pages_pcBoost.failures")}</th>
              <th className="px-5 py-3" />
            </tr>
          </thead>
          <tbody>
            {ranked.map(({ s, r }, i) => {
              const failed = r && r.failures >= r.samples;
              return (
                <tr key={s.id} className="border-b border-white/[0.05] last:border-0 hover:bg-white/[0.035]">
                  <td className="num px-5 py-3 text-t2">{r ? i + 1 : "-"}</td>
                  <td className="py-3">
                    <div className="flex flex-wrap items-center gap-1.5 text-t1">
                      {s.name}
                      {s.id === fastest && (
                        <GlassBadge tone="ok">
                          <Trophy size={11} aria-hidden />{" "}{tr("ui.pages_pcBoost.fastest")}
                        </GlassBadge>
                      )}
                      {s.filtering && <GlassBadge tone="info" title={tr("ui.pages_pcBoost.blocksAdAndTrackerDomains")}>{tr("ui.pages_pcBoost.filtering")}</GlassBadge>}
                      {s.custom && <GlassBadge tone="neutral">{tr("ui.pages_pcBoost.custom")}</GlassBadge>}
                      {active === s.id && <GlassBadge tone="ok">{tr("ui.pages_pcBoost.inUse")}</GlassBadge>}
                    </div>
                  </td>
                  <td className="num py-3 text-[13px] text-t2">{s.v4.join(", ")}</td>
                  <td className="num py-3 text-right text-t1">{r ? (failed ? "-" : tr("ui.pages_pcBoost.ms", { v: r.medianMs.toFixed(0) })) : "-"}</td>
                  <td className="num py-3 text-right text-t2">{r && !failed ? tr("ui.pages_pcBoost.ms", { v: r.jitterMs.toFixed(0) }) : "-"}</td>
                  <td className={`num py-3 text-right ${r && r.failures ? "text-warn" : "text-t2"}`}>{r ? `${r.failures}/${r.samples}` : "-"}</td>
                  <td className="px-5 py-3 text-right">
                    {!s.isp && (
                      <GlassButton size="sm" kind={active === s.id ? "ghost" : "secondary"} disabled={active === s.id || failed} loading={applying === s.id} onClick={() => void choose(s)}>
                        {active === s.id ? tr("ui.pages_pcBoost.chosen") : tr("ui.pages_pcBoost.choose")}
                      </GlassButton>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Glass>

      <p className="text-[13px] text-t2">
        {tr("ui.pages_pcBoost.dnsSpeedAffectsHowFast")}
      </p>

      <GlassModal
        open={addOpen}
        onClose={() => setAddOpen(false)}
        title={tr("ui.pages_pcBoost.addADnsServer")}
        footer={
          <>
            <GlassButton onClick={() => setAddOpen(false)}>{tr("ui.pages_pcBoost.cancel")}</GlassButton>
            <GlassButton
              kind="primary"
              disabled={!ipValid || !newName.trim()}
              onClick={() =>
                void backend.addDnsServer(newName.trim(), [newIp.trim()]).then((srv) => {
                  setServers((xs) => [...xs, srv]);
                  setAddOpen(false);
                  setNewName("");
                  setNewIp("");
                })
              }
            >
              {tr("ui.pages_pcBoost.add")}
            </GlassButton>
          </>
        }
      >
        <div className="space-y-3">
          <Row label={tr("ui.pages_pcBoost.name")}>
            <input className="otx-input w-64" value={newName} onChange={(e) => setNewName(e.target.value)} aria-label={tr("ui.pages_pcBoost.serverName")} />
          </Row>
          <Row label={tr("ui.pages_pcBoost.ipv4Address")} hint={newIp && !ipValid ? tr("ui.pages_pcBoost.enterAnAddressLike1") : undefined}>
            <input className="otx-input num w-64" value={newIp} onChange={(e) => setNewIp(e.target.value)} aria-label={tr("ui.pages_pcBoost.ipv4Address")} aria-invalid={newIp !== "" && !ipValid} />
          </Row>
        </div>
      </GlassModal>
    </div>
  );
}
