import { LifeBuoy, Plus, ShieldCheck, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { RuleAction, ShapeCheck, ShaperRule } from "../backend/types";
import { PageHeader, Panel, Row } from "../components/ui";
import {
  Glass,
  GlassBadge,
  GlassButton,
  GlassModal,
  GlassSegmented,
  GlassToggle,
} from "../design-system";
import { restoreInternet, setFocus } from "../lib/actions";
import { useLive } from "../store/live";
import { useShaper } from "../store/shaper";

type Template = "esports" | "streaming" | "downloads";

const rule = (
  app: string,
  action: RuleAction,
  upKbps?: number,
): ShaperRule => ({
  id: `t-${app.toLowerCase()}`,
  app,
  action,
  upKbps,
  priority: "normal",
  onlyWhileGaming: false,
  essential: false,
});

/** Starting points; each replaces your non-essential rules. Download limits aren't possible without a driver. */
const SHAPER_TEMPLATES: Record<
  Template,
  { text: string; rules: ShaperRule[] }
> = {
  esports: {
    text: "Strictest: cloud sync is blocked and launcher uploads are limited while Focus mode is on (launchers are left alone while a game runs).",
    rules: [
      rule("OneDrive.exe", "block"),
      rule("Dropbox.exe", "block"),
      rule("GoogleDriveFS.exe", "block"),
      rule("steam.exe", "limit", 500),
      rule("EpicGamesLauncher.exe", "limit", 500),
    ],
  },
  streaming: {
    text: "Keeps upload room for your stream: cloud sync uploads are limited. Streaming apps such as OBS are never limited.",
    rules: [
      rule("OneDrive.exe", "limit", 1000),
      rule("Dropbox.exe", "limit", 1000),
      rule("GoogleDriveFS.exe", "limit", 1000),
    ],
  },
  downloads: {
    text: "Lightest: launchers are left alone so downloads continue; only cloud sync uploads are limited.",
    rules: [
      rule("OneDrive.exe", "limit", 2000),
      rule("Dropbox.exe", "limit", 2000),
    ],
  },
};

export function TrafficShaper() {
  const [rules, setRules] = useState<ShaperRule[]>([]);
  const [focus, setFocusState] = useState(false);
  const [template, setTemplate] = useState<Template>("esports");
  const [edit, setEdit] = useState<ShaperRule | null>(null);
  const [busy, setBusy] = useState(false);
  const [checks, setChecks] = useState<ShapeCheck[]>([]);
  const [editCheck, setEditCheck] = useState<ShapeCheck | null>(null);
  const game = useLive((s) => s.runningGame?.exe ?? null);

  const load = () => void backend.getRules().then(setRules);
  useEffect(load, []);
  useEffect(() => {
    void backend
      .shapeVet(
        rules.map((r) => r.app),
        game,
      )
      .then(setChecks)
      .catch(() => setChecks([]));
  }, [rules, game]);
  const editApp = edit?.app ?? "";
  useEffect(() => {
    if (!editApp) {
      setEditCheck(null);
      return;
    }
    const h = setTimeout(
      () =>
        void backend
          .shapeVet([editApp], null)
          .then((c) => setEditCheck(c[0] ?? null)),
      200,
    );
    return () => clearTimeout(h);
  }, [editApp]);

  const applyTemplate = async () => {
    const keep = rules.filter((r) => r.essential || r.action === "allow");
    useShaper
      .getState()
      .setRules([
        ...keep,
        ...SHAPER_TEMPLATES[template].rules.filter(
          (t) => !keep.some((k) => k.app.toLowerCase() === t.app.toLowerCase()),
        ),
      ]);
    load();
    if (focus) await setFocus(true);
  };

  const toggleFocus = async (on: boolean) => {
    setBusy(true);
    await setFocus(on);
    setFocusState(on);
    setBusy(false);
  };

  return (
    <div>
      <PageHeader
        title="Traffic Shaper"
        subtitle="Keep your connection for the game. Blocking uses Windows Firewall rules; limits use Windows Policy-based QoS. No driver is needed."
        tier={0}
        actions={
          <GlassButton kind="destructive" icon={<LifeBuoy size={16} />} onClick={() => void restoreInternet().then(() => setFocusState(false))}>
            Restore normal internet
          </GlassButton>
        }
      />

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1fr_1.4fr]">
        <Glass className={`p-6 ${focus ? "edge-pulse" : ""}`} variant={focus ? "tinted" : "regular"} tint="30 242 160" style={{ ["--hud" as string]: "var(--rgb-green)" }}>
          <div className="flex items-start justify-between gap-4">
            <div>
              <h2 className="font-head text-3xl font-bold">Focus mode</h2>
              <p className="mt-1 text-t2">
                Applies the rules on the right: blocks and upload limits for the
                apps you chose. The game, its launcher while it runs,
                anti-cheat, voice chat, streaming apps and Windows networking
                are never blocked or limited.
              </p>
            </div>
            <GlassToggle label="Focus mode" checked={focus} loading={busy} onChange={(v) => void toggleFocus(v)} />
          </div>
          <div className="mt-5">
            <div className="mb-2 text-[13px] text-t2">Template</div>
            <GlassSegmented<Template>
              label="Focus template"
              value={template}
              onChange={setTemplate}
              options={[
                { value: "esports", label: "Esports" },
                { value: "streaming", label: "Streaming" },
                { value: "downloads", label: "Downloads-friendly" },
              ]}
            />
            <p className="mt-2 text-[13px] text-t2">
              {SHAPER_TEMPLATES[template].text}
            </p>
            <GlassButton
              size="sm"
              className="mt-2"
              onClick={() => void applyTemplate()}
            >
              Use this template
            </GlassButton>
          </div>
          <div className="mt-5 rounded-[14px] bg-white/[0.04] p-4 text-[13px] text-t2">
            <div className="mb-1 flex items-center gap-2 font-medium text-t1">
              <ShieldCheck size={15} aria-hidden /> Safety
            </div>
            DNS, DHCP, time sync, Windows security services and anti-cheat are
            never blocked, and svchost.exe is never blocked as a whole. A rule
            for the game you're playing, or for a launcher while a game runs, is
            paused until the game closes. Focus mode rules stay, also across
            restarts, until you turn Focus mode off, press Restore normal internet
            or use Revert everything.
          </div>
        </Glass>

        <Panel
          title="Rules"
          help="What Focus mode blocks or limits. Each rule is checked against the safeguards; a rule that can't apply says why."
          right={
            <GlassButton
              size="sm"
              icon={<Plus size={14} />}
              onClick={() =>
                setEdit({
                  id: `r-${Date.now()}`,
                  app: "",
                  action: "limit",
                  upKbps: 1000,
                  priority: "normal",
                  onlyWhileGaming: false,
                  essential: false,
                })
              }
            >
              Add rule
            </GlassButton>
          }
        >
          <ul className="divide-y divide-white/[0.06]">
            {rules.map((r, i) => (
              <li key={r.id} className="flex items-center gap-3 py-3">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="num text-t1">{r.app}</span>
                    <GlassBadge
                      tone={
                        r.action === "block"
                          ? "danger"
                          : r.action === "limit"
                            ? "warn"
                            : "ok"
                      }
                    >
                      {r.action}
                    </GlassBadge>
                    {r.essential && (
                      <GlassBadge tone="info">Essential</GlassBadge>
                    )}
                    {r.action === "limit" && (
                      <GlassBadge tone="warn">Experimental</GlassBadge>
                    )}
                    {r.action !== "allow" && checks[i]?.kind === "never" && (
                      <GlassBadge tone="danger">Never shaped</GlassBadge>
                    )}
                    {r.action !== "allow" &&
                      checks[i]?.kind === "suspended" && (
                        <GlassBadge tone="neutral">
                          Paused while you play
                        </GlassBadge>
                      )}
                  </div>
                  <div className="mt-0.5 text-[13px] text-t2">
                    {r.action === "limit" &&
                      `Upload ≤ ${r.upKbps ?? 1000} kbps (Windows Policy-based QoS; if Windows ignores the policy, nothing is limited)`}
                    {r.action === "block" &&
                      "Blocked by a Windows Firewall rule (group OTX.GNG)"}
                    {r.action === "allow" && "Full network (no rule is needed)"}
                  </div>
                  {r.action !== "allow" &&
                    checks[i] &&
                    checks[i].kind !== "allowed" && (
                      <div className="mt-0.5 text-[13px] text-warn">
                        {checks[i].kind === "never"
                          ? "This rule is skipped: "
                          : "Not applied right now: "}
                        {checks[i].why}.
                      </div>
                    )}
                </div>
                <GlassButton size="sm" kind="ghost" onClick={() => setEdit(r)}>
                  Edit
                </GlassButton>
                {!r.essential && (
                  <button type="button" aria-label={`Delete rule for ${r.app}`} className="inline-flex h-8 w-8 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1" onClick={() => void backend.deleteRule(r.id).then(load)}>
                    <Trash2 size={15} aria-hidden />
                  </button>
                )}
              </li>
            ))}
          </ul>
          <p className="mt-4 text-[13px] text-t2">
            Without a driver, Windows can only limit what an app sends (upload).
            Download limits are Not available: they need a packet driver, and
            OTX.GNG never installs drivers.
          </p>
        </Panel>
      </div>

      <GlassModal
        open={edit !== null}
        onClose={() => setEdit(null)}
        title={edit?.app ? `Rule for ${edit.app}` : "New rule"}
        footer={
          <>
            <GlassButton onClick={() => setEdit(null)}>Cancel</GlassButton>
            <GlassButton
              kind="primary"
              disabled={
                !edit ||
                !/^[\w .()-]+\.exe$/i.test(edit.app) ||
                (edit.action !== "allow" && editCheck?.kind === "never")
              }
              onClick={() => {
                if (!edit) return;
                void backend.saveRule(edit).then(() => {
                  setEdit(null);
                  load();
                });
              }}
            >
              Save
            </GlassButton>
          </>
        }
      >
        {edit && (
          <div>
            <Row label="App (exe name)">
              <input className="otx-input num w-60" value={edit.app} onChange={(e) => setEdit({ ...edit, app: e.target.value })} aria-label="App exe name" placeholder="example.exe" />
            </Row>
            <Row label="Action">
              <GlassSegmented<RuleAction> label="Rule action" size="sm" value={edit.action} onChange={(v) => setEdit({ ...edit, action: v })} options={[{ value: "allow", label: "Allow" }, { value: "limit", label: "Limit" }, { value: "block", label: "Block" }]} />
            </Row>
            {edit.action === "limit" && (
              <>
                <Row label="Upload limit (kbps)">
                  <input className="otx-input num w-32" type="number" min={64} value={edit.upKbps ?? 0} onChange={(e) => setEdit({ ...edit, upKbps: Math.max(0, Number(e.target.value)) })} aria-label="Upload limit" />
                </Row>
              </>
            )}
            {edit.action !== "allow" && editCheck?.kind === "never" && (
              <p className="mt-3 text-[13px] text-warn">
                {edit.app} is never blocked or limited: {editCheck.why}.
              </p>
            )}
            {edit.action !== "allow" && editCheck?.kind === "suspended" && (
              <p className="mt-3 text-[13px] text-t2">
                While a game runs, this rule waits: {editCheck.why}.
              </p>
            )}
            <p className="mt-3 text-[13px] text-t2">
              Download limits and DSCP priority are Not available in this
              version. Download limits need a packet driver, which OTX.GNG never
              installs. DSCP priority marks packets, but it only helps if your
              router honours DSCP, and most home routers don't.
            </p>
          </div>
        )}
      </GlassModal>
    </div>
  );
}
