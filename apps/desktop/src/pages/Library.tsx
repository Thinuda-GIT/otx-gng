import { tr } from "../i18n";
import "../i18n/ui/pages_library";
import { Download, Play, Plus, ShieldAlert, Trash2, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { backend } from "../backend";
import type { Game, GameProfile, Launcher } from "../backend/types";
import { Divider, PageHeader, Row, ToggleRow } from "../components/ui";
import { Glass, GlassBadge, GlassButton, GlassModal, GlassSelect } from "../design-system";
import { setGameTint } from "../lib/dom";
import { timeAgo } from "../lib/format";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";
import { cleanRamAuto } from "../lib/actions";
import { isTauri } from "../lib/tauri";
import { EXE_RE, type CloseRule } from "../lib/background";
import { applyTemplate, exportProfile, importProfile, isStrict, TEMPLATES, type TemplateId } from "../lib/profiles";

const LAUNCHER: Record<Launcher, string> = {
  steam: tr("ui.pages_library.steam"),
  epic: tr("ui.pages_library.epicGames"),
  riot: tr("ui.pages_library.riotClient"),
  gog: tr("ui.pages_library.gogGalaxy"),
  battlenet: "Battle.net",
  xbox: tr("ui.pages_library.xboxMicrosoftStore"),
  ea: tr("ui.pages_library.eaApp"),
  ubisoft: tr("ui.pages_library.ubisoftConnect"),
  rockstar: tr("ui.pages_library.rockstarGamesLauncher"),
  amazon: tr("ui.pages_library.amazonGames"),
  itch: "itch.io",
  manual: tr("ui.pages_library.addedManually"),
};

export function initials(name: string): string {
  return (
    name
      .split(/\s+/)
      .filter((w) => /^[\p{L}\p{N}]/u.test(w))
      .slice(0, 2)
      .map((w) => w[0]!.toUpperCase())
      .join("") || "?"
  );
}

/** The launcher's own cached picture, or a generated placeholder (gradient + initials). OTX.GNG
 *  ships no game art and downloads none. */
function GameArt({ game, size = 64 }: { game: Game; size?: number }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    if (!game.hasArt) return;
    let alive = true;
    void backend
      .getGameArt(game.id)
      .then((s) => alive && setSrc(s))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [game.id, game.hasArt]);
  const style = { width: size, height: size, borderRadius: Math.round(size / 3.5) };
  if (src) return <img src={src} alt="" aria-hidden className="shrink-0 object-cover" style={style} />;
  return (
    <div
      aria-hidden
      data-testid="art-placeholder"
      className="flex shrink-0 items-center justify-center font-head font-bold text-white"
      style={{ ...style, fontSize: size * 0.36, background: `linear-gradient(135deg, rgb(${game.tint} / 0.95), rgb(${game.tint} / 0.35))` }}
    >
      {initials(game.name)}
    </div>
  );
}

export function Library() {
  const [games, setGames] = useState<Game[]>([]);
  const [open, setOpen] = useState<Game | null>(null);
  const [adding, setAdding] = useState(false);
  const [launching, setLaunching] = useState<string | null>(null);
  const setSetting = useSettings((s) => s.set);
  const toast = useUi((s) => s.toast);
  const logActivity = useUi((s) => s.logActivity);
  const go = useUi((s) => s.go);

  useEffect(() => void backend.getGames().then(setGames), []);
  useEffect(() => () => setGameTint(null), []);

  const play = async (g: Game) => {
    setLaunching(g.id);
    try {
      // Before-launch cleaning follows the RAM Cleaner's pressure rules; "always" is applied by
      // Game Mode itself when the game's process appears.
      if (g.profile.ramCleanOnLaunch) await cleanRamAuto("boost").catch(() => undefined);
      await backend.launchGame(g.id);
      if (!isTauri()) setSetting("simulateGameId", g.id); // browser preview: pretend it started
      toast({ tone: "ok", title: tr("ui.pages_library.starting", { name: g.name }), body: tr("ui.pages_library.itsProfileAppliesWhenThe") });
      logActivity(tr("ui.pages_library.playedFromLibrary", { name: g.name }));
      go("home");
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_library.couldNotStart", { name: g.name }), body: e instanceof Error ? e.message : String(e) });
    } finally {
      setLaunching(null);
    }
  };

  const saveProfile = async (g: Game, p: GameProfile) => {
    try {
      await backend.updateGameProfile(g.id, p);
      setGames((xs) => xs.map((x) => (x.id === g.id ? { ...x, profile: p } : x)));
      setOpen({ ...g, profile: p });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_library.settingNotChanged"), body: String(e) });
    }
  };

  const remove = async (g: Game) => {
    await backend.removeManualGame(g.id);
    setGames((xs) => xs.filter((x) => x.id !== g.id));
    setOpen(null);
    toast({ tone: "info", title: tr("ui.pages_library.removedFromTheLibrary", { name: g.name }), body: tr("ui.pages_library.itsFilesAreUntouched") });
  };

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_library.library")}
        subtitle={tr("ui.pages_library.gamesFoundByReadingLauncher")}
        tier={0}
        actions={
          <GlassButton icon={<Plus size={16} />} onClick={() => setAdding(true)}>
            {tr("ui.pages_library.addGame")}
          </GlassButton>
        }
      />
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {games.map((g) => (
          <Glass
            key={g.id}
            className="group flex cursor-pointer flex-col gap-4 p-5 transition-transform hover:-translate-y-0.5"
            tint={g.tint}
            onMouseEnter={() => setGameTint(g.tint)}
            onFocus={() => setGameTint(g.tint)}
            // Mouse: the whole card opens the profile. Keyboard and screen readers use the name button,
            // so the card holds no nested interactive roles.
            onClick={() => setOpen(g)}
          >
            <div className="flex items-center gap-4">
              <GameArt game={g} />
              <div className="min-w-0 flex-1">
                <button
                  type="button"
                  aria-haspopup="dialog"
                  title={tr("ui.pages_library.openTheProfile", { name: g.name })}
                  onClick={(e) => {
                    e.stopPropagation();
                    setOpen(g);
                  }}
                  className="block max-w-full truncate text-left font-head text-xl font-bold hover:underline"
                >
                  {g.name}
                </button>
                <div className="text-[13px] text-t2">
                  {LAUNCHER[g.launcher]}
                  {g.sizeGB > 0 && tr("ui.pages_library.gb", { v: g.sizeGB.toFixed(1) })}
                </div>
              </div>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {g.antiCheat && (
                <GlassBadge tone="neutral" title={tr("ui.pages_library.otxGngNeverTouchesThis")}>
                  <ShieldAlert size={12} aria-hidden /> {g.antiCheat}
                </GlassBadge>
              )}
              {isStrict(g.profile, g.antiCheat) && (
                <GlassBadge tone="neutral" title={tr("ui.pages_library.strictPolicyNoCpuCore")}>
                  {tr("ui.pages_library.strictPolicy")}
                </GlassBadge>
              )}
              {g.engine === "unreal" && <GlassBadge tone="beta">{tr("ui.pages_library.ueConfigTuner")}</GlassBadge>}
            </div>
            <div className="mt-auto flex items-center justify-between gap-3">
              <span className="text-[13px] text-t2">{g.canPlay ? (g.lastPlayed ? tr("ui.pages_library.played", { lastPlayed: timeAgo(g.lastPlayed) }) : tr("ui.pages_library.neverPlayed")) : g.launchNote}</span>
              <GlassButton
                kind="primary"
                size="sm"
                icon={<Play size={14} />}
                loading={launching === g.id}
                disabled={!g.canPlay}
                title={g.canPlay ? tr("ui.pages_library.startThrough", { name: g.name, launcher: LAUNCHER[g.launcher] }) : (g.launchNote ?? undefined)}
                onClick={(e) => {
                  e.stopPropagation();
                  void play(g);
                }}
              >
                {tr("ui.pages_library.play")}
              </GlassButton>
            </div>
          </Glass>
        ))}
      </div>

      <GlassModal open={open !== null} onClose={() => setOpen(null)} title={open ? tr("ui.pages_library.profile", { name: open.name }) : ""} width={680}>
        {open && <ProfileEditor game={open} onChange={(p) => void saveProfile(open, p)} onRemove={open.launcher === "manual" ? () => void remove(open) : undefined} />}
      </GlassModal>
      <GlassModal open={adding} onClose={() => setAdding(false)} title={tr("ui.pages_library.addAGame")} width={560}>
        {adding && (
          <AddGame
            onAdded={(g) => {
              setGames((xs) => [...xs.filter((x) => x.id !== g.id), g]);
              setAdding(false);
              toast({ tone: "ok", title: tr("ui.pages_library.added", { name: g.name }), body: tr("ui.pages_library.playStartsItsProgramDirectly") });
            }}
          />
        )}
      </GlassModal>
    </div>
  );
}

function AddGame({ onAdded }: { onAdded: (g: Game) => void }) {
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      onAdded(await backend.addManualGame(path, name));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <p className="mb-3 text-[13px] text-t2">
        {tr("ui.pages_library.forGamesNoLauncherKnows")}
      </p>
      <label className="mb-1 block text-[13px] text-t2" htmlFor="add-path">
        {tr("ui.pages_library.programFile")}
      </label>
      <input id="add-path" className="otx-input num mb-3 w-full" value={path} onChange={(e) => setPath(e.target.value)} placeholder={tr("ui.pages_library.dGamesMyGameMygame")} aria-invalid={error !== null} />
      <label className="mb-1 block text-[13px] text-t2" htmlFor="add-name">
        {tr("ui.pages_library.nameOptional")}
      </label>
      <input id="add-name" className="otx-input mb-3 w-full" value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder={tr("ui.pages_library.myGame")} />
      {error && (
        <p className="mb-3 text-[13px] text-warn" role="alert">
          {error}
        </p>
      )}
      <GlassButton kind="primary" type="submit" loading={busy} disabled={!path.trim()}>
        {tr("ui.pages_library.addToLibrary")}
      </GlassButton>
    </form>
  );
}

function CloseAppsEditor({ list, onChange }: { list: CloseRule[]; onChange: (l: CloseRule[]) => void }) {
  const [exe, setExe] = useState("");
  const ok = EXE_RE.test(exe.trim());
  return (
    <div className="py-2">
      <div className="mb-1 text-t1">{tr("ui.pages_library.appsToCloseDuringPlay")}</div>
      <p className="mb-2 text-[12px] text-t2">{tr("ui.pages_library.askedToCloseLikeClicking")}</p>
      <ul className="mb-2 flex flex-wrap gap-1.5" aria-label={tr("ui.pages_library.appsToClose")}>
        {list.map((c) => (
          <li key={c.exe}>
            <GlassBadge tone="neutral">
              {c.exe}
              <button type="button" className="ml-1 text-t2 hover:text-t1" aria-label={tr("ui.pages_library.donTClose", { exe: c.exe })} onClick={() => onChange(list.filter((x) => x.exe !== c.exe))}>
                ×
              </button>
            </GlassBadge>
          </li>
        ))}
        {list.length === 0 && <li className="text-[12px] text-t2">{tr("ui.pages_library.none")}</li>}
      </ul>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (!ok || list.some((c) => c.exe.toLowerCase() === exe.trim().toLowerCase())) return;
          onChange([...list, { exe: exe.trim(), force: false, relaunch: false }]);
          setExe("");
        }}
      >
        <input className="otx-input num w-56" value={exe} onChange={(e) => setExe(e.target.value)} placeholder="Spotify.exe" aria-label={tr("ui.pages_library.appToCloseProgramName")} aria-invalid={exe !== "" && !ok} />
        <GlassButton size="sm" type="submit" disabled={!ok}>
          {tr("ui.pages_library.add")}
        </GlassButton>
      </form>
    </div>
  );
}

function ProfileEditor({ game, onChange, onRemove }: { game: Game; onChange: (p: GameProfile) => void; onRemove?: () => void }) {
  const p = game.profile;
  const set = <K extends keyof GameProfile>(k: K, v: GameProfile[K]) => onChange({ ...p, [k]: v });
  const strict = isStrict(p, game.antiCheat);
  const [hudNotice, setHudNotice] = useState(false);
  const [notes, setNotes] = useState(p.notes);
  const file = useRef<HTMLInputElement>(null);
  const toast = useUi((s) => s.toast);

  const doExport = () => {
    const text = exportProfile(game.name, p);
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    a.download = `${game.name.replace(/[^\w -]+/g, "").trim() || "game"}.otx-profile.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  };
  const doImport = async (f: File) => {
    try {
      const r = await importProfile(await f.text(), (exes) => backend.vetApps(exes));
      onChange(r.profile);
      setNotes(r.profile.notes);
      toast({ tone: r.notes.length ? "warn" : "ok", title: tr("ui.pages_library.profileImported"), body: r.notes.length ? r.notes.join(" ") : tr("ui.pages_library.everySettingWasValid") });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_library.profileNotImported"), body: e instanceof Error ? e.message : String(e) });
    }
  };

  return (
    <div>
      <p className="mb-2 num text-[12px] text-t2">
        {game.installPath}
        {game.exe ? `\\${game.exe}` : ""}
      </p>
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <GlassSelect<TemplateId | "">
          label={tr("ui.pages_library.applyATemplate")}
          value=""
          onChange={(v) => v && onChange(applyTemplate(p, v))}
          options={[{ value: "", label: tr("ui.pages_library.applyATemplate2") }, ...(Object.keys(TEMPLATES) as TemplateId[]).map((t) => ({ value: t, label: TEMPLATES[t].label }))]}
        />
        <GlassButton size="sm" icon={<Download size={14} />} onClick={doExport}>
          {tr("ui.pages_library.export")}
        </GlassButton>
        <GlassButton size="sm" icon={<Upload size={14} />} onClick={() => file.current?.click()}>
          {tr("ui.pages_library.import")}
        </GlassButton>
        <input
          ref={file}
          type="file"
          accept=".json,application/json"
          className="hidden"
          aria-label={tr("ui.pages_library.profileFileToImport")}
          onChange={(e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (f) void doImport(f);
          }}
        />
        {onRemove && (
          <GlassButton size="sm" icon={<Trash2 size={14} />} onClick={onRemove}>
            {tr("ui.pages_library.removeFromLibrary")}
          </GlassButton>
        )}
      </div>

      <h3 className="otx-section-title mt-2">{tr("ui.pages_library.policy")}</h3>
      <Row
        label={tr("ui.pages_library.boostPolicy")}
        hint={
          strict
            ? tr("ui.pages_library.strictNoCpuCoreChanges")
            : tr("ui.pages_library.automaticStrictForGamesWith")
        }
      >
        <GlassSelect label={tr("ui.pages_library.boostPolicy")} value={p.boostPolicy} onChange={(v) => set("boostPolicy", v)} options={[{ value: "auto", label: tr("ui.pages_library.automatic") }, { value: "strict", label: tr("ui.pages_library.strict") }]} />
      </Row>
      <Divider />
      <ToggleRow
        label={tr("ui.pages_library.allowTheMiniHud")}
        hint={tr("ui.pages_library.anExternalWindowOverThe")}
        checked={p.miniHud}
        onChange={(v) => (v && strict ? setHudNotice(true) : set("miniHud", v))}
      />
      {hudNotice && (
        <div className="my-2 rounded-[12px] border border-white/10 p-3 text-[13px]" role="alertdialog" aria-label={tr("ui.pages_library.miniHudNotice")}>
          <p className="mb-2">
            {game.antiCheat ?? tr("ui.pages_library.thisGameSAntiCheat")}{" "}{tr("ui.pages_library.watchesForWindowsDrawnOver")}{" "}{game.name}?
          </p>
          <div className="flex gap-2">
            <GlassButton
              size="sm"
              kind="primary"
              onClick={() => {
                setHudNotice(false);
                set("miniHud", true);
              }}
            >
              {tr("ui.pages_library.allowForThisGame")}
            </GlassButton>
            <GlassButton size="sm" onClick={() => setHudNotice(false)}>
              {tr("ui.pages_library.keepItOff")}
            </GlassButton>
          </div>
        </div>
      )}

      <h3 className="otx-section-title mt-4">{tr("ui.pages_library.whenTheGameStarts")}</h3>
      <Row label={tr("ui.pages_library.tweakPreset")}>
        <GlassSelect label={tr("ui.pages_library.tweakPreset")} value={p.tweakPreset} onChange={(v) => set("tweakPreset", v)} options={[{ value: "default", label: tr("ui.pages_library.windowsDefaults") }, { value: "high", label: tr("ui.pages_library.highPerformance") }, { value: "custom", label: tr("ui.pages_library.custom") }]} />
      </Row>
      <Divider />
      <ToggleRow label={tr("ui.pages_library.cleanRamOnLaunch")} checked={p.ramCleanOnLaunch} onChange={(v) => set("ramCleanOnLaunch", v)} />
      {p.ramCleanOnLaunch && (
        <Row
          label={tr("ui.pages_library.when")}
          hint={
            p.ramCleanWhen === "always"
              ? tr("ui.pages_library.everyLaunchEvenWithPlenty")
              : tr("ui.pages_library.onlyWhenMemoryIsLow")
          }
        >
          <GlassSelect label={tr("ui.pages_library.cleanRamWhen")} value={p.ramCleanWhen} onChange={(v) => set("ramCleanWhen", v)} options={[{ value: "pressure", label: tr("ui.pages_library.whenMemoryIsLow") }, { value: "always", label: tr("ui.pages_library.always") }]} />
        </Row>
      )}
      <Divider />
      <Row label={tr("ui.pages_library.cpuPriority")} hint={tr("ui.pages_library.highAtMostRealtimeIs")}>
        <GlassSelect label={tr("ui.pages_library.cpuPriority")} value={p.cpuPriority} onChange={(v) => set("cpuPriority", v)} options={[{ value: "normal", label: tr("ui.pages_library.normal") }, { value: "above", label: tr("ui.pages_library.aboveNormal") }, { value: "high", label: tr("ui.pages_library.high") }]} />
      </Row>
      <Divider />
      <Row label={tr("ui.pages_library.cpuCores")} hint={strict ? tr("ui.pages_library.offUnderTheStrictPolicy") : tr("ui.pages_library.notAppliedInThisVersion")} badge={<GlassBadge tone="neutral" title={tr("ui.pages_library.savedWithTheProfileBut")}>{tr("ui.pages_library.heldBack")}</GlassBadge>} disabled={strict}>
        <GlassSelect
          label={tr("ui.pages_library.cpuCores")}
          value={strict ? "off" : p.cpuSets}
          onChange={(v) => set("cpuSets", v)}
          options={[{ value: "auto", label: tr("ui.pages_library.automatic") }, { value: "performance-cores", label: tr("ui.pages_library.preferPerformanceCores") }, { value: "off", label: tr("ui.pages_library.windowsDecides") }]}
        />
      </Row>
      <Divider />
      <Row label={tr("ui.pages_library.iOPriority")} badge={<GlassBadge tone="neutral" title={tr("ui.pages_library.savedWithTheProfileBut2")}>{tr("ui.pages_library.heldBack")}</GlassBadge>}>
        <GlassSelect label={tr("ui.pages_library.iOPriority")} value={p.ioPriority} onChange={(v) => set("ioPriority", v)} options={[{ value: "normal", label: tr("ui.pages_library.normal") }, { value: "high", label: tr("ui.pages_library.high") }]} />
      </Row>
      <Divider />
      <Row label={tr("ui.pages_library.powerMode")} hint={p.powerMode === "auto" ? tr("ui.pages_library.followsTheTweakPresetBest") : undefined}>
        <GlassSelect label={tr("ui.pages_library.powerMode")} value={p.powerMode} onChange={(v) => set("powerMode", v)} options={[{ value: "auto", label: tr("ui.pages_library.followThePreset") }, { value: "performance", label: tr("ui.pages_library.bestPerformance") }, { value: "leave", label: tr("ui.pages_library.donTChange") }]} />
      </Row>
      <Divider />
      <Row label={tr("ui.pages_library.gpuPreference")} badge={<GlassBadge tone="beta">{tr("ui.pages_library.beta")}</GlassBadge>}>
        <GlassSelect label={tr("ui.pages_library.gpuPreference")} value={p.gpuPreference} onChange={(v) => set("gpuPreference", v)} options={[{ value: "default", label: tr("ui.pages_library.letWindowsDecide") }, { value: "power-saving", label: tr("ui.pages_library.powerSaving") }, { value: "high-performance", label: tr("ui.pages_library.highPerformance") }]} />
      </Row>
      <Divider />
      <ToggleRow label={tr("ui.pages_library.disableFullscreenOptimizations")} hint={tr("ui.pages_library.perGameWindowsCompatibilityFlag")} checked={p.disableFullscreenOptimizations} onChange={(v) => set("disableFullscreenOptimizations", v)} />

      <h3 className="otx-section-title mt-4">{tr("ui.pages_library.duringPlay")}</h3>
      <Row label={tr("ui.pages_library.backgroundAppsCalmed")} hint={p.backgroundApps.join(", ") || tr("ui.pages_library.none")}>
        <span />
      </Row>
      <Divider />
      <CloseAppsEditor list={p.closeApps} onChange={(l) => set("closeApps", l)} />
      <Divider />
      <Row label={tr("ui.pages_library.pauseServices")} hint={tr("ui.pages_library.theServicesYouChoseIn")}>
        <GlassSelect label={tr("ui.pages_library.pauseServices")} value={p.pauseServices} onChange={(v) => set("pauseServices", v)} options={[{ value: "default", label: tr("ui.pages_library.asInPcBoost") }, { value: "off", label: tr("ui.pages_library.donTPauseAny") }]} />
      </Row>
      <Divider />
      <Row label={tr("ui.pages_library.recordTheSession")} hint={tr("ui.pages_library.frameTimesAndWhatOtx")}>
        <GlassSelect label={tr("ui.pages_library.recordTheSession")} value={p.recordSession} onChange={(v) => set("recordSession", v)} options={[{ value: "default", label: tr("ui.pages_library.asInSettings") }, { value: "on", label: tr("ui.pages_library.always") }, { value: "off", label: tr("ui.pages_library.never") }]} />
      </Row>

      <h3 className="otx-section-title mt-4">{tr("ui.pages_library.network")}</h3>
      <Row label={tr("ui.pages_library.focusTemplate")} hint={tr("ui.pages_library.turnsOnFocusModeYour")}>
        <GlassSelect label={tr("ui.pages_library.focusTemplate")} value={p.focusTemplate} onChange={(v) => set("focusTemplate", v)} options={[{ value: "none", label: tr("ui.pages_library.off") }, { value: "focus", label: tr("ui.pages_library.focusMode") }]} />
      </Row>
      <Divider />
      <ToggleRow
        label={tr("ui.pages_library.pauseInternetForChosenApps")}
        hint={tr("ui.pages_library.blocksTheAppsInNetwork")}
        checked={p.networkProfile !== "none"}
        onChange={(v) => set("networkProfile", v ? "focus" : "none")}
      />
      <Divider />
      <ToggleRow
        label={tr("ui.pages_library.wiFiGameMode")}
        hint={tr("ui.pages_library.asksWindowsToPauseBackground")}
        badge={<GlassBadge tone="warn">{tr("ui.pages_library.experimental")}</GlassBadge>}
        checked={p.wifiGameMode}
        onChange={(v) => set("wifiGameMode", v)}
      />

      <h3 className="otx-section-title mt-4">{tr("ui.pages_library.notes")}</h3>
      <textarea
        className="otx-input min-h-[72px] w-full"
        aria-label={tr("ui.pages_library.notes")}
        maxLength={2000}
        value={notes}
        onChange={(e) => setNotes(e.target.value)}
        onBlur={() => notes !== p.notes && set("notes", notes)}
        placeholder={tr("ui.pages_library.settingsYouUseInThis")}
      />
      {game.antiCheat && <p className="mt-3 text-[13px]">{game.antiCheat}{" "}{tr("ui.pages_library.detectedOtxGngNeverTouches")}</p>}
    </div>
  );
}
