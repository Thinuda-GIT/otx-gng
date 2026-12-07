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
  steam: "Steam",
  epic: "Epic Games",
  riot: "Riot Client",
  gog: "GOG Galaxy",
  battlenet: "Battle.net",
  xbox: "Xbox / Microsoft Store",
  ea: "EA app",
  ubisoft: "Ubisoft Connect",
  rockstar: "Rockstar Games Launcher",
  amazon: "Amazon Games",
  itch: "itch.io",
  manual: "Added manually",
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
      toast({ tone: "ok", title: `Starting ${g.name}`, body: "Its profile applies when the game's process appears, and reverts when it closes." });
      logActivity(`Played ${g.name} from Library`);
      go("home");
    } catch (e) {
      toast({ tone: "error", title: `Could not start ${g.name}`, body: e instanceof Error ? e.message : String(e) });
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
      toast({ tone: "error", title: "Setting not changed", body: String(e) });
    }
  };

  const remove = async (g: Game) => {
    await backend.removeManualGame(g.id);
    setGames((xs) => xs.filter((x) => x.id !== g.id));
    setOpen(null);
    toast({ tone: "info", title: `${g.name} removed from the Library`, body: "Its files are untouched." });
  };

  return (
    <div>
      <PageHeader
        title="Library"
        subtitle="Games found by reading launcher data (read-only). Pictures come from your launchers' own caches; OTX.GNG ships and downloads no game art."
        tier={0}
        actions={
          <GlassButton icon={<Plus size={16} />} onClick={() => setAdding(true)}>
            Add game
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
                  title={`Open the ${g.name} profile`}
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
                  {g.sizeGB > 0 && ` · ${g.sizeGB.toFixed(1)} GB`}
                </div>
              </div>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {g.antiCheat && (
                <GlassBadge tone="neutral" title="OTX.GNG never touches this game's memory or files. Driver-based modules stay off while it runs.">
                  <ShieldAlert size={12} aria-hidden /> {g.antiCheat}
                </GlassBadge>
              )}
              {isStrict(g.profile, g.antiCheat) && (
                <GlassBadge tone="neutral" title="Strict policy: no CPU core changes; the Mini HUD stays off unless you allow it for this game.">
                  Strict policy
                </GlassBadge>
              )}
              {g.engine === "unreal" && <GlassBadge tone="beta">UE config tuner</GlassBadge>}
            </div>
            <div className="mt-auto flex items-center justify-between gap-3">
              <span className="text-[13px] text-t2">{g.canPlay ? (g.lastPlayed ? `Played ${timeAgo(g.lastPlayed)}` : "Never played") : g.launchNote}</span>
              <GlassButton
                kind="primary"
                size="sm"
                icon={<Play size={14} />}
                loading={launching === g.id}
                disabled={!g.canPlay}
                title={g.canPlay ? `Start ${g.name} through ${LAUNCHER[g.launcher]}` : (g.launchNote ?? undefined)}
                onClick={(e) => {
                  e.stopPropagation();
                  void play(g);
                }}
              >
                Play
              </GlassButton>
            </div>
          </Glass>
        ))}
      </div>

      <GlassModal open={open !== null} onClose={() => setOpen(null)} title={open ? `${open.name} profile` : ""} width={680}>
        {open && <ProfileEditor game={open} onChange={(p) => void saveProfile(open, p)} onRemove={open.launcher === "manual" ? () => void remove(open) : undefined} />}
      </GlassModal>
      <GlassModal open={adding} onClose={() => setAdding(false)} title="Add a game" width={560}>
        {adding && (
          <AddGame
            onAdded={(g) => {
              setGames((xs) => [...xs.filter((x) => x.id !== g.id), g]);
              setAdding(false);
              toast({ tone: "ok", title: `${g.name} added`, body: "Play starts its program directly, and its profile applies when it runs." });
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
        For games no launcher knows about. Paste the full path of the game's program (in File Explorer: Shift + right-click the .exe → Copy as path). Games from a
        launcher are found automatically and start through it, because their anti-cheat expects that.
      </p>
      <label className="mb-1 block text-[13px] text-t2" htmlFor="add-path">
        Program file
      </label>
      <input id="add-path" className="otx-input num mb-3 w-full" value={path} onChange={(e) => setPath(e.target.value)} placeholder="D:\Games\My Game\MyGame.exe" aria-invalid={error !== null} />
      <label className="mb-1 block text-[13px] text-t2" htmlFor="add-name">
        Name (optional)
      </label>
      <input id="add-name" className="otx-input mb-3 w-full" value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder="My Game" />
      {error && (
        <p className="mb-3 text-[13px] text-warn" role="alert">
          {error}
        </p>
      )}
      <GlassButton kind="primary" type="submit" loading={busy} disabled={!path.trim()}>
        Add to Library
      </GlassButton>
    </form>
  );
}

function CloseAppsEditor({ list, onChange }: { list: CloseRule[]; onChange: (l: CloseRule[]) => void }) {
  const [exe, setExe] = useState("");
  const ok = EXE_RE.test(exe.trim());
  return (
    <div className="py-2">
      <div className="mb-1 text-t1">Apps to close during play</div>
      <p className="mb-2 text-[12px] text-t2">Asked to close like clicking X, on top of PC Boost → Background's list. Protected apps, games and launchers are never closed.</p>
      <ul className="mb-2 flex flex-wrap gap-1.5" aria-label="Apps to close">
        {list.map((c) => (
          <li key={c.exe}>
            <GlassBadge tone="neutral">
              {c.exe}
              <button type="button" className="ml-1 text-t2 hover:text-t1" aria-label={`Don't close ${c.exe}`} onClick={() => onChange(list.filter((x) => x.exe !== c.exe))}>
                ×
              </button>
            </GlassBadge>
          </li>
        ))}
        {list.length === 0 && <li className="text-[12px] text-t2">None</li>}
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
        <input className="otx-input num w-56" value={exe} onChange={(e) => setExe(e.target.value)} placeholder="Spotify.exe" aria-label="App to close (program name)" aria-invalid={exe !== "" && !ok} />
        <GlassButton size="sm" type="submit" disabled={!ok}>
          Add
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
  const later = (step: string) => <GlassBadge tone="neutral" title={`Saved with the profile; OTX.GNG applies it from ${step}.`}>Applies from {step}</GlassBadge>;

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
      toast({ tone: r.notes.length ? "warn" : "ok", title: "Profile imported", body: r.notes.length ? r.notes.join(" ") : "Every setting was valid." });
    } catch (e) {
      toast({ tone: "error", title: "Profile not imported", body: e instanceof Error ? e.message : String(e) });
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
          label="Apply a template"
          value=""
          onChange={(v) => v && onChange(applyTemplate(p, v))}
          options={[{ value: "", label: "Apply a template…" }, ...(Object.keys(TEMPLATES) as TemplateId[]).map((t) => ({ value: t, label: TEMPLATES[t].label }))]}
        />
        <GlassButton size="sm" icon={<Download size={14} />} onClick={doExport}>
          Export
        </GlassButton>
        <GlassButton size="sm" icon={<Upload size={14} />} onClick={() => file.current?.click()}>
          Import
        </GlassButton>
        <input
          ref={file}
          type="file"
          accept=".json,application/json"
          className="hidden"
          aria-label="Profile file to import"
          onChange={(e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (f) void doImport(f);
          }}
        />
        {onRemove && (
          <GlassButton size="sm" icon={<Trash2 size={14} />} onClick={onRemove}>
            Remove from Library
          </GlassButton>
        )}
      </div>

      <h3 className="otx-section-title mt-2">Policy</h3>
      <Row
        label="Boost policy"
        hint={
          strict
            ? "Strict: no CPU core changes, and the Mini HUD stays off unless you allow it for this game."
            : "Automatic: strict for games with a kernel-level anti-cheat, normal otherwise."
        }
      >
        <GlassSelect label="Boost policy" value={p.boostPolicy} onChange={(v) => set("boostPolicy", v)} options={[{ value: "auto", label: "Automatic" }, { value: "strict", label: "Strict" }]} />
      </Row>
      <Divider />
      <ToggleRow
        label="Allow the Mini HUD"
        hint="An external window over the game; it never injects into it."
        badge={later("the Mini HUD update (Step 13)")}
        checked={p.miniHud}
        onChange={(v) => (v && strict ? setHudNotice(true) : set("miniHud", v))}
      />
      {hudNotice && (
        <div className="my-2 rounded-[12px] border border-white/10 p-3 text-[13px]" role="alertdialog" aria-label="Mini HUD notice">
          <p className="mb-2">
            {game.antiCheat ?? "This game's anti-cheat"} watches for windows drawn over the game. The Mini HUD is a normal, separate window and reads nothing from the
            game, but no one can promise every anti-cheat accepts it. Allow it for {game.name}?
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
              Allow for this game
            </GlassButton>
            <GlassButton size="sm" onClick={() => setHudNotice(false)}>
              Keep it off
            </GlassButton>
          </div>
        </div>
      )}

      <h3 className="otx-section-title mt-4">When the game starts</h3>
      <Row label="Tweak preset">
        <GlassSelect label="Tweak preset" value={p.tweakPreset} onChange={(v) => set("tweakPreset", v)} options={[{ value: "default", label: "Windows defaults" }, { value: "high", label: "High performance" }, { value: "custom", label: "Custom" }]} />
      </Row>
      <Divider />
      <ToggleRow label="Clean RAM on launch" checked={p.ramCleanOnLaunch} onChange={(v) => set("ramCleanOnLaunch", v)} />
      {p.ramCleanOnLaunch && (
        <Row
          label="When"
          hint={
            p.ramCleanWhen === "always"
              ? "Every launch, even with plenty of free memory. Only gentle methods are used (Windows' file cache is never emptied), but trimmed apps reload their memory from disk when you switch back to them."
              : "Only when memory is low, by the RAM Cleaner's rules. With enough free memory, cleaning gains nothing."
          }
        >
          <GlassSelect label="Clean RAM when" value={p.ramCleanWhen} onChange={(v) => set("ramCleanWhen", v)} options={[{ value: "pressure", label: "When memory is low" }, { value: "always", label: "Always" }]} />
        </Row>
      )}
      <Divider />
      <Row label="CPU priority" hint="High at most. Realtime is never used: it can freeze input and audio.">
        <GlassSelect label="CPU priority" value={p.cpuPriority} onChange={(v) => set("cpuPriority", v)} options={[{ value: "normal", label: "Normal" }, { value: "above", label: "Above normal" }, { value: "high", label: "High" }]} />
      </Row>
      <Divider />
      <Row label="CPU cores" hint={strict ? "Off under the strict policy." : "Not applied in this version: Windows decides."} badge={<GlassBadge tone="neutral" title="Saved with the profile but not applied in this version: steering a game onto chosen cores (CPU Sets) needs proof on each PC that it helps, and can hurt on hybrid CPUs. Windows decides.">Held back</GlassBadge>} disabled={strict}>
        <GlassSelect
          label="CPU cores"
          value={strict ? "off" : p.cpuSets}
          onChange={(v) => set("cpuSets", v)}
          options={[{ value: "auto", label: "Automatic" }, { value: "performance-cores", label: "Prefer performance cores" }, { value: "off", label: "Windows decides" }]}
        />
      </Row>
      <Divider />
      <Row label="I/O priority" badge={<GlassBadge tone="neutral" title="Saved with the profile but not applied: Windows has no documented way for an app to raise another program's I/O priority, so OTX.GNG doesn't use the undocumented one.">Held back</GlassBadge>}>
        <GlassSelect label="I/O priority" value={p.ioPriority} onChange={(v) => set("ioPriority", v)} options={[{ value: "normal", label: "Normal" }, { value: "high", label: "High" }]} />
      </Row>
      <Divider />
      <Row label="Power mode" hint={p.powerMode === "auto" ? "Follows the tweak preset (best performance with High performance)." : undefined}>
        <GlassSelect label="Power mode" value={p.powerMode} onChange={(v) => set("powerMode", v)} options={[{ value: "auto", label: "Follow the preset" }, { value: "performance", label: "Best performance" }, { value: "leave", label: "Don't change" }]} />
      </Row>
      <Divider />
      <Row label="GPU preference" badge={<GlassBadge tone="beta">Beta</GlassBadge>}>
        <GlassSelect label="GPU preference" value={p.gpuPreference} onChange={(v) => set("gpuPreference", v)} options={[{ value: "default", label: "Let Windows decide" }, { value: "power-saving", label: "Power saving" }, { value: "high-performance", label: "High performance" }]} />
      </Row>
      <Divider />
      <ToggleRow label="Disable fullscreen optimizations" hint="Per-game Windows compatibility flag. Helps some older games; most modern games are fine either way." checked={p.disableFullscreenOptimizations} onChange={(v) => set("disableFullscreenOptimizations", v)} />

      <h3 className="otx-section-title mt-4">During play</h3>
      <Row label="Background apps calmed" hint={p.backgroundApps.join(", ") || "None"}>
        <span />
      </Row>
      <Divider />
      <CloseAppsEditor list={p.closeApps} onChange={(l) => set("closeApps", l)} />
      <Divider />
      <Row label="Pause services" hint="The services you chose in PC Boost → Background; started again when the game closes.">
        <GlassSelect label="Pause services" value={p.pauseServices} onChange={(v) => set("pauseServices", v)} options={[{ value: "default", label: "As in PC Boost" }, { value: "off", label: "Don't pause any" }]} />
      </Row>
      <Divider />
      <Row label="Record the session" hint="Frame times and what OTX.GNG changed, saved to Sessions.">
        <GlassSelect label="Record the session" value={p.recordSession} onChange={(v) => set("recordSession", v)} options={[{ value: "default", label: "As in Settings" }, { value: "on", label: "Always" }, { value: "off", label: "Never" }]} />
      </Row>

      <h3 className="otx-section-title mt-4">Network</h3>
      <Row label="Focus template" hint="Turns on Focus mode (your Traffic Shaper rules) while this game runs, and off when it closes.">
        <GlassSelect label="Focus template" value={p.focusTemplate} onChange={(v) => set("focusTemplate", v)} options={[{ value: "none", label: "Off" }, { value: "focus", label: "Focus mode" }]} />
      </Row>
      <Divider />
      <ToggleRow
        label="Pause internet for chosen apps"
        hint="Blocks the apps in Network Analyzer → Background for this session only (temporary firewall rules). Never the game, its launcher, voice chat or anti-cheat."
        checked={p.networkProfile !== "none"}
        onChange={(v) => set("networkProfile", v ? "focus" : "none")}
      />
      <Divider />
      <ToggleRow
        label="Wi-Fi game mode"
        hint="Asks Windows to pause background Wi-Fi scans and use media streaming mode while you play; both are put back when the game closes."
        badge={<GlassBadge tone="warn">Experimental</GlassBadge>}
        checked={p.wifiGameMode}
        onChange={(v) => set("wifiGameMode", v)}
      />

      <h3 className="otx-section-title mt-4">Notes</h3>
      <textarea
        className="otx-input min-h-[72px] w-full"
        aria-label="Notes"
        maxLength={2000}
        value={notes}
        onChange={(e) => setNotes(e.target.value)}
        onBlur={() => notes !== p.notes && set("notes", notes)}
        placeholder="Settings you use in this game, a crosshair code…"
      />
      {game.antiCheat && <p className="mt-3 text-[13px]">{game.antiCheat} detected: OTX.GNG never touches the game's memory or files, and optional driver modules stay off while it runs.</p>}
    </div>
  );
}
