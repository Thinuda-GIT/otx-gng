/** First-run wizard: real hardware, what OTX.GNG will and will not touch, Core status, and the two
 *  questions the brief says to ASK (launch on startup, usage statistics). Nothing is changed on
 *  the PC by finishing the wizard; the only effect is the autostart entry if the user opts in. */
import { tr } from "../i18n";
import "../i18n/ui/shell_firstRun";
import { AnimatePresence, motion } from "motion/react";
import { Check, ChevronLeft, ChevronRight, ShieldCheck, X } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Glass, GlassBadge, GlassButton, GlassToggle, spring } from "../design-system";
import { formatGB } from "../lib/format";
import { recommend } from "../lib/recommend";
import { topFindings, type Finding } from "../lib/boostFlow";
import { healthFromSample } from "../lib/healthScore";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { CoreBadge } from "./CoreBadge";
import type { LinkKind } from "../backend/generated/LinkKind";

const LINK_LABEL: Record<LinkKind, string> = { ethernet: tr("ui.shell_firstRun.ethernet"), wifi: tr("ui.shell_firstRun.wiFi"), mobile: tr("ui.shell_firstRun.mobileBroadband"), ppp: tr("ui.shell_firstRun.pppDialUpDongleOr"), other: tr("ui.shell_firstRun.other") };

const STEPS = ["Welcome", tr("ui.shell_firstRun.yourPc"), tr("ui.shell_firstRun.quickCheck"), "Safety", "Preset", tr("ui.shell_firstRun.yourChoices")] as const;
type StepName = (typeof STEPS)[number];

type Preset = ReturnType<typeof useSettings.getState>["preferredPreset"];
const PRESETS: { id: Preset; name: string; text: string }[] = [
  { id: "onlyWhatWorks", name: tr("ui.shell_firstRun.onlyWhatWorksRecommended"), text: tr("ui.shell_firstRun.onlyTweaksWithDocumentedEvidence") },
  { id: "default", name: tr("ui.shell_firstRun.windowsDefaults"), text: tr("ui.shell_firstRun.keepWindowsAsItIs") },
  { id: "high", name: tr("ui.shell_firstRun.highPerformance"), text: tr("ui.shell_firstRun.addsCommunityTestedTweaksMarked") },
  { id: "custom", name: "Custom", text: tr("ui.shell_firstRun.startWithNothingAndPick") },
];

export function FirstRun({ open }: { open: boolean }) {
  const [step, setStep] = useState(0);
  const system = useLive((s) => s.system);
  const core = useLive((s) => s.core);
  const s = useSettings();

  const latest = useLive((l) => l.latest);
  // PC Boost then offers the chosen preset once (Step 8.1); people upgrading never saw the choice.
  const finish = () => {
    s.set("presetOffered", false);
    s.set("firstRunDone", true);
  };
  const rec = system ? recommend(system.info) : null;
  const at = (name: StepName) => STEPS[step] === name;
  // Computed once when the step opens; a wizard does not need a live ring.
  const [findings] = useState(() => (latest && system ? topFindings(healthFromSample(latest, system, false)) : null));

  return (
    <AnimatePresence>
      {open && (
        <motion.div className="absolute inset-0 z-[95] flex items-center justify-center p-6" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <div className="otx-scrim absolute inset-0" aria-hidden />
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-label={tr("ui.shell_firstRun.welcomeToOtxGng")}
            className="glass glass--thick relative flex max-h-[88%] w-full max-w-[760px] flex-col"
            style={{ ["--radius" as string]: "26px" }}
            initial={{ y: 30, scale: 0.97 }}
            animate={{ y: 0, scale: 1 }}
            transition={spring}
          >
            <div className="flex items-center gap-3 px-7 pt-6">
              <img src="/logo.svg" alt="" className="h-9 w-9" />
              <div className="flex-1">
                <div className="font-head text-xl font-bold">{tr("ui.shell_firstRun.otxGngSetup")}</div>
                <ol className="mt-1 flex gap-3 text-[12px]" aria-label={tr("ui.shell_firstRun.steps")}>
                  {STEPS.map((name, i) => (
                    <li key={name} className={i === step ? "text-t1" : "text-t2"} aria-current={i === step ? "step" : undefined}>
                      {i + 1}. {name}
                    </li>
                  ))}
                </ol>
              </div>
              <button type="button" onClick={finish} aria-label={tr("ui.shell_firstRun.skipSetup")} className="inline-flex h-8 w-8 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1">
                <X size={18} aria-hidden />
              </button>
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto px-7 py-5">
              {at("Welcome") && (
                <div className="space-y-4 text-t2">
                  <p className="text-base text-t1">{tr("ui.shell_firstRun.freeHonestGameBoostingEverything")}</p>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <List title={tr("ui.shell_firstRun.itMayChangeOnlyWhen")} items={[tr("ui.shell_firstRun.processPriorityAndEfficiencyMode"), tr("ui.shell_firstRun.memoryListsStandbyWorkingSets"), tr("ui.shell_firstRun.powerPlanWhileAGame"), tr("ui.shell_firstRun.firewallAndQosRulesTagged"), tr("ui.shell_firstRun.dnsAndNetworkAdapterSettings"), tr("ui.shell_firstRun.selectedWindowsSettingsYouSwitch")]} tone="ok" />
                    <List title={tr("ui.shell_firstRun.itNeverTouches")} items={[tr("ui.shell_firstRun.yourGamesMemoryOrFiles"), tr("ui.shell_firstRun.antiCheatSoftware"), tr("ui.shell_firstRun.defenderFirewallOnOffUac"), tr("ui.shell_firstRun.windowsUpdateOnlyPausedDuring"), tr("ui.shell_firstRun.yourPersonalFiles")]} tone="danger" />
                  </div>
                </div>
              )}

              {at("Your PC") && (
                <div>
                  {!system ? (
                    <p className="text-t2">{tr("ui.shell_firstRun.detectingYourHardware")}</p>
                  ) : (
                    <>
                      <div className="mb-3 flex items-center gap-2">
                        <GlassBadge tone={system.source === "mock" ? "warn" : "ok"}>
                          {system.source === "core" ? tr("ui.shell_firstRun.detectedByTheCoreService") : system.source === "local" ? tr("ui.shell_firstRun.detectedByTheApp") : tr("ui.shell_firstRun.previewDataBrowser")}
                        </GlassBadge>
                      </div>
                      <dl className="grid grid-cols-[150px_1fr] gap-x-4 gap-y-2.5 text-sm">
                        <Fact k={tr("ui.shell_firstRun.windows")} v={tr("ui.shell_firstRun.build", { name: system.info.os.name, displayVersion: system.info.os.displayVersion ?? "", build: system.info.os.build, ubr: system.info.os.ubr, edition: system.info.os.edition ? ` · ${system.info.os.edition}` : "" })} />
                        <Fact k="CPU" v={system.info.cpu.hybrid ? tr("ui.shell_firstRun.coresThreadsHybrid", { model: system.info.cpu.model, cores: system.info.cpu.cores, threads: system.info.cpu.threads, pCores: system.info.cpu.performanceCores, eCores: system.info.cpu.efficiencyCores }) : tr("ui.shell_firstRun.coresThreads", { model: system.info.cpu.model, cores: system.info.cpu.cores, threads: system.info.cpu.threads })} />
                        <Fact k={tr("ui.shell_firstRun.graphics")} v={system.info.gpus.length ? system.info.gpus.map((g) => `${g.name}${g.integrated ? " (integrated)" : ` (${formatGB(g.dedicatedVramMb, 0)})`}`).join(" · ") : tr("ui.shell_firstRun.notDetected")} />
                        <Fact k={tr("ui.shell_firstRun.memory")} v={system.info.ramMb ? formatGB(system.info.ramMb) : tr("ui.shell_firstRun.notDetected")} />
                        <Fact k={tr("ui.shell_firstRun.systemDisk")} v={system.info.disk ? `${system.info.disk.model} · ${system.info.disk.kind.toUpperCase()} (${system.info.disk.systemDrive})` : tr("ui.shell_firstRun.notDetected")} />
                        <Fact k={tr("ui.shell_firstRun.device")} v={`${system.info.power.formFactor === "laptop" ? "Laptop" : "Desktop"}${system.info.power.batteryPercent !== null ? ` · battery ${system.info.power.batteryPercent}%${system.info.power.onBattery ? " (on battery)" : " (plugged in)"}` : ""}`} />
                        <Fact k={tr("ui.shell_firstRun.network")} v={system.info.network ? tr("ui.shell_firstRun.mbpsLink", { kind: LINK_LABEL[system.info.network.kind], description: system.info.network.description, linkMbps: system.info.network.linkMbps }) : tr("ui.shell_firstRun.noConnectedAdapterWithInternet")} />
                        <Fact k={tr("ui.shell_firstRun.antiCheat")} v={system.info.antiCheats.length ? system.info.antiCheats.map((a) => `${a.name}${a.running ? " (running)" : ""}`).join(" · ") : tr("ui.shell_firstRun.noneDetected")} />
                      </dl>
                      {system.info.unavailable.length > 0 && (
                        <p className="mt-3 text-[13px] text-warn">{tr("ui.shell_firstRun.couldNotRead")}{" "}{system.info.unavailable.join("; ")}</p>
                      )}
                    </>
                  )}
                </div>
              )}

              {at("Safety") && (
                <div className="space-y-4 text-t2">
                  <div className="flex items-center gap-2">
                    <span className="text-t1">{tr("ui.shell_firstRun.coreService")}</span> <CoreBadge core={core} />
                  </div>
                  <p>
                    {tr("ui.shell_firstRun.theCoreIsASmall")}
                  </p>
                  <p className="flex items-start gap-2">
                    <ShieldCheck size={18} className="mt-0.5 shrink-0 text-ok" aria-hidden />
                    {tr("ui.shell_firstRun.beforeTheFirstSystemChange")}
                  </p>
                  <p className="text-[13px]">{tr("ui.shell_firstRun.gameScanningArrivesWithThe")}</p>
                </div>
              )}

              {at("Quick check") && (
                <QuickCheck findings={findings ?? (latest && system ? topFindings(healthFromSample(latest, system, false)) : null)} />
              )}

              {at("Preset") && (
                <div className="space-y-3">
                  <p className="text-t2">{tr("ui.shell_firstRun.whichTweaksShouldPcBoost")}</p>
                  <div role="radiogroup" aria-label={tr("ui.shell_firstRun.tweakPreset")} className="grid gap-2">
                    {PRESETS.map((p) => (
                      <label key={p.id} className={`glass flex cursor-pointer items-start gap-3 p-3 ${s.preferredPreset === p.id ? "ring-1 ring-[var(--rgb-cyan)]" : ""}`} style={{ ["--radius" as string]: "14px" }}>
                        <input type="radio" name="preset" className="mt-1" checked={s.preferredPreset === p.id} onChange={() => s.set("preferredPreset", p.id)} />
                        <span>
                          <span className="block font-medium text-t1">{p.name}</span>
                          <span className="block text-[13px] text-t2">{p.text}</span>
                        </span>
                      </label>
                    ))}
                  </div>
                  {rec && (
                    <Glass className="p-4" variant="clear" radius={16}>
                      <div className="mb-2 font-medium text-t1">
                        {tr("ui.shell_firstRun.suggestedTweakPreset")}{" "}<span className="text-ok">{rec.preset === "high" ? tr("ui.shell_firstRun.highPerformance") : tr("ui.shell_firstRun.windowsDefaults")}</span>
                      </div>
                      <ul className="space-y-1 text-[13px] text-t2">
                        {rec.reasons.map((r) => (
                          <li key={r}>• {r}</li>
                        ))}
                        {rec.cautions.map((r) => (
                          <li key={r} className="text-warn">
                            • {r}
                          </li>
                        ))}
                      </ul>
                      <p className="mt-2 text-[13px] text-t2">{tr("ui.shell_firstRun.basedOnYourHardwareNothing")}</p>
                    </Glass>
                  )}
                </div>
              )}

              {at("Your choices") && (
                <div className="space-y-5">
                  <Choice label={tr("ui.shell_firstRun.startOtxGngWithWindows")} hint={tr("ui.shell_firstRun.startsMinimizedToTheTray")} checked={s.launchOnStartup} onChange={(v) => s.set("launchOnStartup", v)} />
                  <div className="text-[13px] font-medium uppercase tracking-wide text-t2">{tr("ui.shell_firstRun.privacyEverythingIsOffUntil")}</div>
                  <p className="text-[13px] text-t2">{tr("ui.shell_firstRun.noTelemetry")}</p>
                  <Choice label={tr("ui.shell_firstRun.idlePing")} hint={tr("ui.shell_firstRun.idlePingHint")} checked={s.idlePing} onChange={(v) => s.set("idlePing", v)} />
                  <Choice label={tr("ui.shell_firstRun.downloadCommunityServerLists")} hint={tr("ui.shell_firstRun.laterVersionsCanFetchSigned")} checked={s.communityLists} onChange={(v) => s.set("communityLists", v)} />
                  <p className="text-[13px] text-t2">{tr("ui.shell_firstRun.relaysAreOnlyUsedIf")}</p>
                </div>
              )}
            </div>

            <div className="flex items-center justify-between border-t border-white/[0.07] px-7 py-4">
              <GlassButton kind="ghost" icon={<ChevronLeft size={16} />} disabled={step === 0} onClick={() => setStep((x) => x - 1)}>
                {tr("ui.shell_firstRun.back")}
              </GlassButton>
              {step < STEPS.length - 1 ? (
                <GlassButton kind="primary" onClick={() => setStep((x) => x + 1)}>
                  {tr("ui.shell_firstRun.next")}{" "}<ChevronRight size={16} aria-hidden />
                </GlassButton>
              ) : (
                <GlassButton kind="primary" icon={<Check size={16} />} onClick={finish}>
                  {tr("ui.shell_firstRun.finish")}
                </GlassButton>
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function Fact({ k, v }: { k: string; v: ReactNode }) {
  return (
    <>
      <dt className="text-t2">{k}</dt>
      <dd className="m-0 text-t1">{v}</dd>
    </>
  );
}

function List({ title, items, tone }: { title: string; items: string[]; tone: "ok" | "danger" }) {
  return (
    <Glass className="p-4" variant="clear" radius={16}>
      <div className={`mb-2 font-medium ${tone === "ok" ? "text-ok" : "text-live"}`}>{title}</div>
      <ul className="space-y-1 text-[13px]">
        {items.map((i) => (
          <li key={i}>• {i}</li>
        ))}
      </ul>
    </Glass>
  );
}

function Choice({ label, hint, checked, onChange }: { label: string; hint: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <div className="flex items-start justify-between gap-6">
      <div>
        <div className="font-medium text-t1">{label}</div>
        <div className="text-[13px] text-t2">{hint}</div>
      </div>
      <GlassToggle label={label} checked={checked} onChange={onChange} />
    </div>
  );
}

function QuickCheck({ findings }: { findings: Finding[] | null }) {
  if (!findings) return <p className="text-t2">{tr("ui.shell_firstRun.takingAFirstReading")}</p>;
  if (!findings.length) return <p className="text-t1">{tr("ui.shell_firstRun.nothingStandsOutYourPc")}</p>;
  return (
    <div className="space-y-3">
      <p className="text-t2">{tr("ui.shell_firstRun.aReadOnlyLookAt")}</p>
      <ul className="space-y-2" aria-label={tr("ui.shell_firstRun.topFindings")}>
        {findings.map((f) => (
          <li key={f.id} className="glass flex items-center justify-between gap-4 p-3" style={{ ["--radius" as string]: "14px" }}>
            <span>
              <span className="block font-medium text-t1">{f.label}</span>
              <span className="block text-[13px] text-t2">{f.value}</span>
            </span>
            <span className="text-[13px] text-t2">{tr("ui.shell_firstRun.fixLaterIn")}{" "}{f.go.text}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
