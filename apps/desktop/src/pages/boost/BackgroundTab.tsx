/** PC Boost → Background apps & services (MASTER_PROMPT 8.5): what Game Mode calms, closes
 *  or keeps untouched, and which curated services it pauses. Everything here only acts during
 *  a Game Mode session and is undone when it ends. */
import { tr } from "../../i18n";
import "../../i18n/ui/pages_boost_backgroundTab";
import { ExternalLink, Plus } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../../backend";
import type { ProcessGroup } from "../../backend/types";
import { Panel } from "../../components/ui";
import { EvidenceBadge, GlassBadge, GlassButton, GlassSelect, GlassToggle, GlassTooltip } from "../../design-system";
import { choose, EXE_RE, PROTECTED_CATEGORIES, treatmentOf, TREATMENT_VIEW, type Treatment } from "../../lib/background";
import { DEFAULT_PROFILE, useProfiles } from "../../store/profiles";
import { useSettings } from "../../store/settings";
import { useUi } from "../../store/ui";

interface Knowledge {
  name: string;
  category: string;
  publisher?: string;
}
interface Pausable {
  name: string;
  displayName: string;
  why: string;
  source: string;
  verified: boolean;
}

const CHOICES: { value: Exclude<Treatment, "protected">; label: string }[] = [
  { value: "calm", label: TREATMENT_VIEW.calm.label },
  { value: "close", label: TREATMENT_VIEW.close.label },
  { value: "keep", label: TREATMENT_VIEW.keep.label },
  { value: "leave", label: TREATMENT_VIEW.leave.label },
];

const CATEGORY_LABEL: Record<string, string> = {
  background: tr("ui.pages_boost_backgroundTab.backgroundApp"),
  browser: tr("ui.pages_boost_backgroundTab.browser"),
  launcher: tr("ui.pages_boost_backgroundTab.gameLauncher"),
  updater: tr("ui.pages_boost_backgroundTab.updater"),
  game: tr("ui.pages_boost_backgroundTab.game"),
  voice: tr("ui.pages_boost_backgroundTab.voiceChat"),
  streaming: tr("ui.pages_boost_backgroundTab.streamingCapture"),
  peripheral: tr("ui.pages_boost_backgroundTab.mouseKeyboardController"),
  audio: tr("ui.pages_boost_backgroundTab.audio"),
  accessibility: tr("ui.pages_boost_backgroundTab.accessibility"),
  security: tr("ui.pages_boost_backgroundTab.security"),
  anticheat: tr("ui.pages_boost_backgroundTab.antiCheat"),
  system: tr("ui.pages_boost_backgroundTab.windows"),
};

export function BackgroundTab() {
  const s = useSettings();
  const toast = useUi((u) => u.toast);
  const profiles = useProfiles();
  const calm = profiles.get("default").backgroundApps;
  const [kb, setKb] = useState<Record<string, Knowledge>>({});
  const [services, setServices] = useState<Pausable[]>([]);
  const [running, setRunning] = useState<ProcessGroup[]>([]);
  const [add, setAdd] = useState("");

  useEffect(() => {
    void import("../../../../../data/processes.json").then((m) => setKb((m.default as { processes: Record<string, Knowledge> }).processes));
    void import("../../../../../data/services_pausable.json").then((m) => setServices((m.default as { services: Pausable[] }).services));
    void backend
      .getProcesses()
      .then((ps) => setRunning(ps.filter((p) => p.sessionId !== 0 && p.category !== "game" && !/^otx[.-]/i.test(p.exe))))
      .catch(() => setRunning([]));
  }, []);

  const rows = useMemo(() => {
    const byExe = new Map<string, { exe: string; prot: boolean; category: string; running: boolean }>();
    const put = (exe: string, prot: boolean, category: string, isRunning: boolean) => {
      const k = exe.toLowerCase();
      const prev = byExe.get(k);
      byExe.set(k, { exe: prev?.exe ?? exe, prot: prot || (prev?.prot ?? false), category: prev?.category ?? category, running: isRunning || (prev?.running ?? false) });
    };
    const known = (exe: string) => kb[exe.toLowerCase()];
    for (const exe of [...calm, ...s.keepUntouched, ...s.closeDuringPlay.map((c) => c.exe)]) {
      const k = known(exe);
      put(exe, PROTECTED_CATEGORIES.has(k?.category ?? ""), k?.category ?? "background", false);
    }
    for (const p of running) {
      const k = known(p.exe);
      put(p.exe, p.protected || PROTECTED_CATEGORIES.has(k?.category ?? ""), k?.category ?? p.category, true);
    }
    const order: Treatment[] = ["close", "calm", "keep", "leave", "protected"];
    return [...byExe.values()]
      .map((r) => ({ ...r, t: treatmentOf(r.exe, { protected: r.prot, keep: s.keepUntouched, close: s.closeDuringPlay, calm }) }))
      .sort((a, b) => order.indexOf(a.t) - order.indexOf(b.t) || Number(b.running) - Number(a.running) || a.exe.localeCompare(b.exe));
  }, [calm, s.keepUntouched, s.closeDuringPlay, running, kb]);

  const apply = (exe: string, t: Exclude<Treatment, "protected">) => {
    const next = choose(exe, t, { keep: s.keepUntouched, close: s.closeDuringPlay, calm });
    profiles.put("default", { ...profiles.get("default"), backgroundApps: next.calm });
    s.set("closeDuringPlay", next.close);
    if (next.keep.length !== s.keepUntouched.length || next.keep.some((k, i) => k !== s.keepUntouched[i])) {
      s.set("keepUntouched", next.keep);
      void backend
        .setKeepUntouched(next.keep)
        .then((stored) => !stored && toast({ tone: "info", title: tr("ui.pages_boost_backgroundTab.savedInOtxGng"), body: tr("ui.pages_boost_backgroundTab.theCoreServiceIsnT") }))
        .catch((e: unknown) => toast({ tone: "error", title: tr("ui.pages_boost_backgroundTab.couldnTSaveTheList"), body: String(e) }));
    }
  };

  const setRule = (exe: string, key: "force" | "relaunch", v: boolean) =>
    s.set(
      "closeDuringPlay",
      s.closeDuringPlay.map((c) => (c.exe.toLowerCase() === exe.toLowerCase() ? { ...c, [key]: v } : c)),
    );

  const addApp = () => {
    const exe = add.trim();
    if (!EXE_RE.test(exe)) {
      toast({ tone: "error", title: tr("ui.pages_boost_backgroundTab.typeAProgramName"), body: tr("ui.pages_boost_backgroundTab.forExampleSpotifyExe") });
      return;
    }
    apply(exe, "calm");
    setAdd("");
  };

  const toggleService = (name: string, on: boolean) => s.set("pauseServices", on ? [...s.pauseServices, name] : s.pauseServices.filter((n) => n !== name));

  return (
    <div className="space-y-5">
      <p className="text-[13px] text-t2">
        {tr("ui.pages_boost_backgroundTab.whatGameModeDoesTo")}
      </p>

      <Panel
        title={tr("ui.pages_boost_backgroundTab.appsDuringPlay")}
        right={<GlassTooltip text={tr("ui.pages_boost_backgroundTab.yourChoicesApplyToEvery")} />}
      >
        <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_boost_backgroundTab.appsDuringPlay")}>
          {rows.map((r) => {
            const rule = s.closeDuringPlay.find((c) => c.exe.toLowerCase() === r.exe.toLowerCase());
            const k = kb[r.exe.toLowerCase()];
            return (
              <li key={r.exe.toLowerCase()} aria-label={r.exe} className="flex flex-wrap items-center gap-x-4 gap-y-2 py-2.5">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate font-medium text-t1">{k?.name ?? r.exe}</span>
                    {r.running && <GlassBadge tone="info">{tr("ui.pages_boost_backgroundTab.running")}</GlassBadge>}
                  </div>
                  <div className="truncate text-[12px] text-t2">
                    {r.exe} · {CATEGORY_LABEL[r.category] ?? tr("ui.pages_boost_backgroundTab.app")}
                  </div>
                </div>
                {r.t === "close" && rule && (
                  <div className="flex items-center gap-4 text-[13px] text-t2">
                    <label className="flex items-center gap-2" title={tr("ui.pages_boost_backgroundTab.endItIfItDoesn")}>
                      <input type="checkbox" className="otx-check" checked={rule.force} onChange={(e) => setRule(r.exe, "force", e.target.checked)} />
                      {tr("ui.pages_boost_backgroundTab.force")}
                    </label>
                    <label className="flex items-center gap-2">
                      <input type="checkbox" className="otx-check" checked={rule.relaunch} onChange={(e) => setRule(r.exe, "relaunch", e.target.checked)} />
                      {tr("ui.pages_boost_backgroundTab.reopenAfter")}
                    </label>
                  </div>
                )}
                {r.t === "protected" ? (
                  <span className="w-[200px] text-right text-[13px] text-t2" title={TREATMENT_VIEW.protected.hint}>
                    {tr("ui.pages_boost_backgroundTab.protectedNeverTouched")}
                  </span>
                ) : (
                  <GlassSelect<Exclude<Treatment, "protected">> className="w-[200px]" label={tr("ui.pages_boost_backgroundTab.duringPlay", { exe: r.exe })} value={r.t} options={CHOICES} onChange={(v) => apply(r.exe, v)} />
                )}
              </li>
            );
          })}
        </ul>
        <form
          className="mt-3 flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            addApp();
          }}
        >
          <input
            aria-label={tr("ui.pages_boost_backgroundTab.programNameToAdd")}
            placeholder={tr("ui.pages_boost_backgroundTab.addAnAppEG")}
            value={add}
            onChange={(e) => setAdd(e.target.value)}
            className="glass h-10 flex-1 rounded-[14px] bg-transparent px-4 text-sm text-t1 placeholder:text-t2"
          />
          <GlassButton type="submit" kind="secondary" icon={<Plus size={14} aria-hidden />}>
            {tr("ui.pages_boost_backgroundTab.add")}
          </GlassButton>
        </form>
        <p className="mt-3 text-[12px] text-t2">
          {tr("ui.pages_boost_backgroundTab.closeDuringPlayAsksThe")}{" "}
          {DEFAULT_PROFILE.backgroundApps.join(", ")}{" "}{tr("ui.pages_boost_backgroundTab.areCalmed")}
        </p>
      </Panel>

      <Panel
        title={tr("ui.pages_boost_backgroundTab.pauseServicesDuringPlay")}
        right={
          <div className="flex items-center gap-2">
            <EvidenceBadge evidence="community" />
            <GlassTooltip text={tr("ui.pages_boost_backgroundTab.aShortCheckedListThe")} />
          </div>
        }
      >
        <ul className="divide-y divide-white/[0.06]" aria-label={tr("ui.pages_boost_backgroundTab.servicesToPause")}>
          {services.map((v) => (
            <li key={v.name} className="flex items-center gap-4 py-2.5">
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="font-medium text-t1">{v.displayName}</span>
                  {!v.verified && (
                    <GlassBadge tone="neutral" title={tr("ui.pages_boost_backgroundTab.nameAndSignerTakenFrom")}>
                      {tr("ui.pages_boost_backgroundTab.notYetCheckedOnA")}
                    </GlassBadge>
                  )}
                </div>
                <div className="text-[12px] text-t2">
                  {v.why}{" "}
                  <a className="inline-flex items-center gap-0.5 underline underline-offset-2 hover:text-t1" href={v.source} target="_blank" rel="noreferrer noopener">
                    {tr("ui.pages_boost_backgroundTab.source")}{" "}<ExternalLink size={11} aria-hidden />
                  </a>
                </div>
              </div>
              <GlassToggle label={tr("ui.pages_boost_backgroundTab.pauseDuringPlay", { displayName: v.displayName })} checked={s.pauseServices.includes(v.name)} onChange={(on) => toggleService(v.name, on)} />
            </li>
          ))}
        </ul>
        <p className="mt-3 text-[12px] text-t2">{tr("ui.pages_boost_backgroundTab.offByDefaultPausingAn")}</p>
      </Panel>
    </div>
  );
}
