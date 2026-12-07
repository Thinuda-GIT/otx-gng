/** Sessions (Step 5): every detected game run is recorded while OTX.GNG runs (window or tray).
 *  Match report, "What happened" (Appendix B correlation rule), compare, export, and the game
 *  detection marks. */
import { Download, History, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { backend } from "../backend";
import type { MatchRecord } from "../backend/generated/MatchRecord";
import type { MatchSummary } from "../backend/generated/MatchSummary";
import { PageHeader, Panel } from "../components/ui";
import { ConfirmDialog, EmptyState, GlassBadge, GlassButton, GlassToggle, LiveChart, StatTile, StatusBadge } from "../design-system";
import { compareSessions, sessionLabel } from "../lib/sessions";
import { VerdictCard } from "../components/VerdictCard";
import { timeAgo } from "../lib/format";
import { useLive } from "../store/live";
import { useSettings } from "../store/settings";
import { useUi } from "../store/ui";

const fmt = (v: number | null | undefined, d = 0) => (v === null || v === undefined ? null : v.toFixed(d));

export function Sessions() {
  const [list, setList] = useState<MatchSummary[] | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [rec, setRec] = useState<MatchRecord | null>(null);
  const [other, setOther] = useState<number | null>(null);
  const [otherRec, setOtherRec] = useState<MatchRecord | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const version = useLive((s) => s.sessionsVersion);
  const running = useLive((s) => s.runningGame);
  const recording = useSettings((s) => s.recordSessions);
  const toast = useUi((s) => s.toast);

  useEffect(() => {
    void backend.listSessions().then((l) => {
      setList(l);
      setSel((cur) => (cur !== null && l.some((x) => x.id === cur) ? cur : (l[0]?.id ?? null)));
    });
  }, [version]);

  useEffect(() => {
    setRec(null);
    setOther(null);
    if (sel !== null) void backend.getSession(sel).then(setRec);
  }, [sel]);

  useEffect(() => {
    setOtherRec(null);
    if (other !== null) void backend.getSession(other).then(setOtherRec);
  }, [other]);

  const sameGame = useMemo(() => (rec && list ? list.filter((x) => x.gameId === rec.summary.gameId && x.id !== rec.summary.id) : []), [rec, list]);

  const exportAs = async (format: "json" | "csv" | "html") => {
    if (sel === null) return;
    try {
      const where = await backend.exportSession(sel, format);
      toast({ tone: "ok", title: `Exported as ${format.toUpperCase()}`, body: where });
    } catch (e) {
      toast({ tone: "error", title: "Export failed", body: String(e) });
    }
  };

  const remove = async () => {
    setConfirmDelete(false);
    if (sel === null) return;
    await backend.deleteSession(sel);
    useLive.getState().bumpSessions();
  };

  return (
    <div>
      <PageHeader
        title="Sessions"
        subtitle="Every game run is recorded while OTX.GNG is running (window or tray). Nothing leaves this PC."
        actions={
          running && recording ? (
            <StatusBadge status="busy">Recording {running.exe}</StatusBadge>
          ) : !recording ? (
            <StatusBadge status="off">Recording is off</StatusBadge>
          ) : undefined
        }
      />

      {list === null ? (
        <p className="text-t2">Loading sessions…</p>
      ) : list.length === 0 ? (
        <EmptyState icon={<History size={22} aria-hidden />} title="No sessions yet">
          Play a game with OTX.GNG running and its report appears here when you close the game (runs shorter than 30 s are not saved).
        </EmptyState>
      ) : (
        <div className="grid gap-5 xl:grid-cols-[300px_minmax(0,1fr)]">
          <Panel title="Recent" pad={false} className="self-start">
            <ul className="max-h-[70vh] overflow-y-auto p-2" aria-label="Recorded sessions">
              {list.map((s) => (
                <li key={s.id}>
                  <button
                    type="button"
                    onClick={() => setSel(s.id)}
                    aria-current={s.id === sel ? "true" : undefined}
                    className={`w-full rounded-[12px] px-3 py-2 text-left transition-colors hover:bg-white/[0.06] ${s.id === sel ? "bg-white/[0.08]" : ""}`}
                  >
                    <span className="block truncate font-medium text-t1">{s.name}</span>
                    <span className="block text-[12px] text-t2">{sessionLabel(s)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </Panel>

          {rec ? (
            <Report
              rec={rec}
              sameGame={sameGame}
              other={other}
              setOther={setOther}
              otherRec={otherRec}
              onExport={(f) => void exportAs(f)}
              onDelete={() => setConfirmDelete(true)}
            />
          ) : (
            <p className="text-t2">Loading report…</p>
          )}
        </div>
      )}

      <Detection />

      <ConfirmDialog
        open={confirmDelete}
        title="Delete this session?"
        changes={rec ? [`${rec.summary.name}, ${timeAgo(rec.summary.startedMs)}`] : []}
        changesTitle="This report will be deleted for good:"
        confirmLabel="Delete"
        destructive
        onConfirm={() => void remove()}
        onCancel={() => setConfirmDelete(false)}
      />
    </div>
  );
}

function Report({
  rec,
  sameGame,
  other,
  setOther,
  otherRec,
  onExport,
  onDelete,
}: {
  rec: MatchRecord;
  sameGame: MatchSummary[];
  other: number | null;
  setOther: (id: number | null) => void;
  otherRec: MatchRecord | null;
  onExport: (f: "json" | "csv" | "html") => void;
  onDelete: () => void;
}) {
  const s = rec.summary;
  const cpu = rec.samples.map((x) => x.cpu);
  const gpu = rec.samples.map((x) => x.gpu ?? 0);
  // A lost reply keeps the previous value on the chart instead of a fake drop to 0 ms.
  let lastPing = 0;
  const ping = rec.samples.map((x) => (lastPing = x.pingMs ?? lastPing));
  const hasGpu = rec.samples.some((x) => x.gpu !== null);
  const hasPing = rec.samples.some((x) => x.pingMs !== null);
  const notEnough = "Not enough frames";

  return (
    <div className="min-w-0 space-y-5">
      <Panel
        title={s.name}
        right={
          <div className="flex flex-wrap gap-2">
            {(["html", "csv", "json"] as const).map((f) => (
              <GlassButton key={f} size="sm" icon={<Download size={14} aria-hidden />} onClick={() => onExport(f)}>
                {f.toUpperCase()}
              </GlassButton>
            ))}
            <GlassButton size="sm" kind="ghost" icon={<Trash2 size={14} aria-hidden />} onClick={onDelete}>
              Delete
            </GlassButton>
          </div>
        }
      >
        <p className="mb-4 text-[13px] text-t2">
          {s.exe} · {sessionLabel(s)} · {s.frames.toLocaleString()} frames after a 2 s warm-up
        </p>
        {s.frameNote && <p className="mb-4 text-[13px] text-warn">{s.frameNote}</p>}
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 2xl:grid-cols-6">
          <StatTile label="Average FPS" value={fmt(s.avgFps)} />
          <StatTile label="1% low" value={s.low1Fps === null ? null : fmt(s.low1Fps)} hint={s.low1Fps === null ? `${notEnough} (needs 1,000)` : undefined} />
          <StatTile label="0.1% low" value={s.low01Fps === null ? null : fmt(s.low01Fps)} hint={s.low01Fps === null ? `${notEnough} (needs 10,000)` : undefined} />
          <StatTile label="P99 frame time" value={fmt(s.p99Ms, 1)} unit="ms" />
          <StatTile label="Stutters" value={s.stutters} color="var(--danger)" />
          <StatTile
            label={s.pingTargetKind === "ispHop" ? "Ping (ISP hop)" : "Ping"}
            value={fmt(s.pingMedianMs)}
            unit="ms"
            color="var(--info)"
            hint={s.pingTargetKind === "ispHop" ? "The game server did not answer, so your first ISP hop was measured instead." : s.pingTarget ? `Game server ${s.pingTarget} (ICMP)` : "No server address was seen"}
          />
        </div>
      </Panel>

      {rec.verdict && (
        <Panel title="Bottleneck" help="Rules over the whole session; every threshold is listed under How we decided.">
          <VerdictCard verdict={rec.verdict} />
        </Panel>
      )}

      <Panel title="Frame times" help="Time between the game's own presents. Red lines are stutters: frames at least 2.5× the median and 5 ms above it.">
        <FrameChart points={rec.frameChart} stutters={rec.stutterMs} durationMs={s.durationMs} />
      </Panel>

      <div className="grid gap-5 lg:grid-cols-2">
        <Panel title="CPU and GPU">
          <LiveChart
            ariaLabel="CPU and GPU use over the session"
            max={100}
            series={[{ values: cpu, color: "var(--rgb-green)", fill: true, label: "CPU %" }, ...(hasGpu ? [{ values: gpu, color: "var(--rgb-cyan)", label: "GPU %" }] : [])]}
          />
        </Panel>
        <Panel title="Ping">
          {hasPing ? <LiveChart ariaLabel="Ping over the session" series={[{ values: ping, color: "var(--rgb-amber)", label: "ms" }]} /> : <p className="text-t2">No ping replies were recorded.</p>}
        </Panel>
      </div>

      <Panel title="What happened" help="Reported as likely related only when it happened within 1 s of at least 3 stutters and at least twice as often around stutters as overall. A hint, not proof.">
        {rec.whatHappened.length === 0 ? (
          <p className="text-t2">{s.stutters === 0 ? "No stutters in this session." : "Nothing in the background lined up with the stutters."}</p>
        ) : (
          <ul className="space-y-2">
            {rec.whatHappened.map((w) => (
              <li key={`${w.kind}:${w.process}`} className="flex items-start gap-3">
                <GlassBadge tone={w.likely ? "warn" : "neutral"}>{w.likely ? "Likely related" : "Coincidence?"}</GlassBadge>
                <span className="text-t1">{w.text}</span>
              </li>
            ))}
          </ul>
        )}
      </Panel>

      <div className="grid gap-5 lg:grid-cols-2">
        <Panel title="What OTX.GNG changed">
          {rec.changes.length === 0 ? (
            <p className="text-t2">Nothing. Game Mode was not used in this session.</p>
          ) : (
            <ul className="space-y-1 text-[13px] text-t1">
              {rec.changes.map((c) => (
                <li key={c}>• {c}</li>
              ))}
            </ul>
          )}
        </Panel>
        <Panel title="Background timeline">
          {rec.events.length === 0 ? (
            <p className="text-t2">Nothing busy in the background.</p>
          ) : (
            <ul className="max-h-56 space-y-1 overflow-y-auto text-[13px]" aria-label="Background events" tabIndex={0}>
              {rec.events.slice(0, 300).map((e, i) => (
                <li key={i} className="flex gap-3">
                  <span className="num w-14 shrink-0 text-right text-t2">{Math.round(e.tMs / 1000)} s</span>
                  <span className="text-t1">{e.process}</span>
                  <span className="truncate text-t2">{e.detail}</span>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      </div>

      <Panel
        title="Compare"
        right={
          <GlassButton size="sm" kind="ghost" onClick={() => useUi.getState().go("benchmark", `sessions:${s.gameId}`)}>
            Compare several in Benchmark Lab
          </GlassButton>
        }
      >
        {sameGame.length === 0 ? (
          <p className="text-t2">Play {s.name} again to compare two sessions.</p>
        ) : (
          <>
            <label className="mb-3 flex items-center gap-3 text-sm text-t2">
              Compare with
              <select className="otx-input max-w-xs" value={other ?? ""} onChange={(e) => setOther(e.target.value ? Number(e.target.value) : null)}>
                <option value="">Choose a session…</option>
                {sameGame.map((x) => (
                  <option key={x.id} value={x.id}>
                    {sessionLabel(x)}
                  </option>
                ))}
              </select>
            </label>
            {otherRec && (
              <>
                <p className="mb-3 text-[13px] text-warn">One session each — not a controlled test. Use Benchmark Lab for proof.</p>
                <table className="w-full text-sm" aria-label="Session comparison">
                  <thead>
                    <tr className="text-left text-t2">
                      <th className="py-1 font-medium">Metric</th>
                      <th className="py-1 text-right font-medium">This session</th>
                      <th className="py-1 text-right font-medium">Other</th>
                      <th className="py-1 text-right font-medium">Difference</th>
                    </tr>
                  </thead>
                  <tbody>
                    {compareSessions(s, otherRec.summary).map((r) => (
                      <tr key={r.label} className="border-t border-white/[0.06]">
                        <td className="py-1.5 text-t1">{r.label}</td>
                        <td className="num py-1.5 text-right">{r.a}</td>
                        <td className="num py-1.5 text-right">{r.b}</td>
                        <td className={`num py-1.5 text-right ${r.tone === "good" ? "text-ok" : r.tone === "bad" ? "text-live" : "text-t2"}`}>{r.diff}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </>
            )}
          </>
        )}
      </Panel>
    </div>
  );
}

/** Frame times with stutter markers (SVG; the canvas chart has no markers). */
function FrameChart({ points, stutters, durationMs }: { points: [number, number][]; stutters: number[]; durationMs: number }) {
  if (points.length === 0) return <p className="text-t2">No frame data.</p>;
  const w = 1000;
  const h = 180;
  const top = Math.min(200, Math.max(...points.map((p) => p[1]))) * 1.1;
  const x = (t: number) => (t / Math.max(1, durationMs)) * w;
  const y = (v: number) => h - (Math.min(v, top) / top) * h;
  const d = points.map((p, i) => `${i ? "L" : "M"}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join(" ");
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="h-[180px] w-full" preserveAspectRatio="none" role="img" aria-label={`Frame times; ${stutters.length} stutters marked`}>
      {stutters.map((t) => (
        <line key={t} x1={x(t)} x2={x(t)} y1={0} y2={h} stroke="rgb(var(--rgb-red))" strokeOpacity={0.45} vectorEffect="non-scaling-stroke" />
      ))}
      <path d={d} fill="none" stroke="rgb(var(--rgb-green))" strokeWidth={1.4} vectorEffect="non-scaling-stroke" />
      <text x={6} y={14} fill="var(--text-2)" fontSize={12}>
        {top.toFixed(0)} ms
      </text>
    </svg>
  );
}

/** "This is a game" / "Not a game" marks, and recording settings. */
function Detection() {
  const s = useSettings();
  const [exe, setExe] = useState("");
  const marks = Object.entries(s.userMarks).sort(([a], [b]) => a.localeCompare(b));
  const valid = /^[\w .()-]+\.exe$/i.test(exe.trim());
  const mark = (name: string, game: boolean | null) => {
    const next = { ...s.userMarks };
    if (game === null) delete next[name];
    else next[name] = game;
    s.set("userMarks", next);
  };
  return (
    <div className="mt-5 grid gap-5 lg:grid-cols-2">
      <Panel title="Game detection" help="OTX.GNG detects games from your library, a list of known games, and fullscreen apps that draw frames like a game. Browsers, video players, launchers, OBS and Discord are never treated as games. Your marks win over everything.">
        <form
          className="mb-3 flex flex-wrap gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (valid) {
              mark(exe.trim().toLowerCase(), true);
              setExe("");
            }
          }}
        >
          <input className="otx-input max-w-xs flex-1" aria-label="Program file name" placeholder="game.exe" value={exe} onChange={(e) => setExe(e.target.value)} />
          <GlassButton size="sm" type="submit" disabled={!valid}>
            This is a game
          </GlassButton>
          <GlassButton
            size="sm"
            kind="ghost"
            disabled={!valid}
            onClick={() => {
              mark(exe.trim().toLowerCase(), false);
              setExe("");
            }}
          >
            Not a game
          </GlassButton>
        </form>
        {marks.length === 0 ? (
          <p className="text-[13px] text-t2">No marks yet. You can also mark the running game on Home.</p>
        ) : (
          <ul className="space-y-1" aria-label="Your marks">
            {marks.map(([name, game]) => (
              <li key={name} className="flex items-center justify-between gap-3 text-sm">
                <span className="text-t1">{name}</span>
                <span className="flex items-center gap-2">
                  <GlassBadge tone={game ? "ok" : "neutral"}>{game ? "Game" : "Not a game"}</GlassBadge>
                  <GlassButton size="sm" kind="ghost" onClick={() => mark(name, null)}>
                    Remove
                  </GlassButton>
                </span>
              </li>
            ))}
          </ul>
        )}
      </Panel>
      <Panel title="Recording">
        <div className="space-y-4">
          <div className="flex items-start justify-between gap-6">
            <div>
              <div className="font-medium text-t1">Record game sessions</div>
              <div className="text-[13px] text-t2">Frame times, CPU, GPU, memory, disk, ping and background activity. Stored only on this PC.</div>
            </div>
            <GlassToggle label="Record game sessions" checked={s.recordSessions} onChange={(v) => s.set("recordSessions", v)} />
          </div>
          <div className="flex flex-wrap gap-4 text-sm text-t2">
            <label className="flex items-center gap-2">
              Keep the newest
              <input type="number" min={5} max={1000} className="otx-input w-20" value={s.sessionsMax} onChange={(e) => s.set("sessionsMax", Math.max(5, Math.min(1000, Number(e.target.value) || 100)))} />
              sessions
            </label>
            <label className="flex items-center gap-2">
              and at most
              <input type="number" min={20} max={5000} className="otx-input w-24" value={s.sessionsMaxMb} onChange={(e) => s.set("sessionsMaxMb", Math.max(20, Math.min(5000, Number(e.target.value) || 200)))} />
              MB
            </label>
          </div>
        </div>
      </Panel>
    </div>
  );
}
