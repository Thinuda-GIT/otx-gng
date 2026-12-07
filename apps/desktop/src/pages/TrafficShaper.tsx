import { tr } from "../i18n";
import "../i18n/ui/pages_trafficShaper";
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
    text: tr("ui.pages_trafficShaper.strictestCloudSyncIsBlocked"),
    rules: [
      rule("OneDrive.exe", "block"),
      rule("Dropbox.exe", "block"),
      rule("GoogleDriveFS.exe", "block"),
      rule("steam.exe", "limit", 500),
      rule("EpicGamesLauncher.exe", "limit", 500),
    ],
  },
  streaming: {
    text: tr("ui.pages_trafficShaper.keepsUploadRoomForYour"),
    rules: [
      rule("OneDrive.exe", "limit", 1000),
      rule("Dropbox.exe", "limit", 1000),
      rule("GoogleDriveFS.exe", "limit", 1000),
    ],
  },
  downloads: {
    text: tr("ui.pages_trafficShaper.lightestLaunchersAreLeftAlone"),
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
        title={tr("ui.pages_trafficShaper.trafficShaper")}
        subtitle={tr("ui.pages_trafficShaper.keepYourConnectionForThe")}
        tier={0}
        actions={
          <GlassButton kind="destructive" icon={<LifeBuoy size={16} />} onClick={() => void restoreInternet().then(() => setFocusState(false))}>
            {tr("ui.pages_trafficShaper.restoreNormalInternet")}
          </GlassButton>
        }
      />

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1fr_1.4fr]">
        <Glass className={`p-6 ${focus ? "edge-pulse" : ""}`} variant={focus ? "tinted" : "regular"} tint="30 242 160" style={{ ["--hud" as string]: "var(--rgb-green)" }}>
          <div className="flex items-start justify-between gap-4">
            <div>
              <h2 className="font-head text-3xl font-bold">{tr("ui.pages_trafficShaper.focusMode")}</h2>
              <p className="mt-1 text-t2">
                {tr("ui.pages_trafficShaper.appliesTheRulesOnThe")}
              </p>
            </div>
            <GlassToggle label={tr("ui.pages_trafficShaper.focusMode")} checked={focus} loading={busy} onChange={(v) => void toggleFocus(v)} />
          </div>
          <div className="mt-5">
            <div className="mb-2 text-[13px] text-t2">{tr("ui.pages_trafficShaper.template")}</div>
            <GlassSegmented<Template>
              label={tr("ui.pages_trafficShaper.focusTemplate")}
              value={template}
              onChange={setTemplate}
              options={[
                { value: "esports", label: tr("ui.pages_trafficShaper.esports") },
                { value: "streaming", label: tr("ui.pages_trafficShaper.streaming") },
                { value: "downloads", label: tr("ui.pages_trafficShaper.downloadsFriendly") },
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
              {tr("ui.pages_trafficShaper.useThisTemplate")}
            </GlassButton>
          </div>
          <div className="mt-5 rounded-[14px] bg-white/[0.04] p-4 text-[13px] text-t2">
            <div className="mb-1 flex items-center gap-2 font-medium text-t1">
              <ShieldCheck size={15} aria-hidden />{" "}{tr("ui.pages_trafficShaper.safety")}
            </div>
            {tr("ui.pages_trafficShaper.dnsDhcpTimeSyncWindows")}
          </div>
        </Glass>

        <Panel
          title={tr("ui.pages_trafficShaper.rules")}
          help={tr("ui.pages_trafficShaper.whatFocusModeBlocksOr")}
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
              {tr("ui.pages_trafficShaper.addRule")}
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
                      {tr(`ui.pages_trafficShaper.action_${r.action}`)}
                    </GlassBadge>
                    {r.essential && (
                      <GlassBadge tone="info">{tr("ui.pages_trafficShaper.essential")}</GlassBadge>
                    )}
                    {r.action === "limit" && (
                      <GlassBadge tone="warn">{tr("ui.pages_trafficShaper.experimental")}</GlassBadge>
                    )}
                    {r.action !== "allow" && checks[i]?.kind === "never" && (
                      <GlassBadge tone="danger">{tr("ui.pages_trafficShaper.neverShaped")}</GlassBadge>
                    )}
                    {r.action !== "allow" &&
                      checks[i]?.kind === "suspended" && (
                        <GlassBadge tone="neutral">
                          {tr("ui.pages_trafficShaper.pausedWhileYouPlay")}
                        </GlassBadge>
                      )}
                  </div>
                  <div className="mt-0.5 text-[13px] text-t2">
                    {r.action === "limit" &&
                      tr("ui.pages_trafficShaper.uploadKbpsWindowsPolicyBased", { upKbps1000: r.upKbps ?? 1000 })}
                    {r.action === "block" &&
                      tr("ui.pages_trafficShaper.blockedByAWindowsFirewall")}
                    {r.action === "allow" && tr("ui.pages_trafficShaper.fullNetworkNoRuleIs")}
                  </div>
                  {r.action !== "allow" &&
                    checks[i] &&
                    checks[i].kind !== "allowed" && (
                      <div className="mt-0.5 text-[13px] text-warn">
                        {checks[i].kind === "never"
                          ? tr("ui.pages_trafficShaper.thisRuleIsSkipped")
                          : tr("ui.pages_trafficShaper.notAppliedRightNow")}
                        {checks[i].why}.
                      </div>
                    )}
                </div>
                <GlassButton size="sm" kind="ghost" onClick={() => setEdit(r)}>
                  {tr("ui.pages_trafficShaper.edit")}
                </GlassButton>
                {!r.essential && (
                  <button type="button" aria-label={tr("ui.pages_trafficShaper.deleteRuleFor", { app: r.app })} className="inline-flex h-8 w-8 items-center justify-center rounded-full text-t2 hover:bg-white/10 hover:text-t1" onClick={() => void backend.deleteRule(r.id).then(load)}>
                    <Trash2 size={15} aria-hidden />
                  </button>
                )}
              </li>
            ))}
          </ul>
          <p className="mt-4 text-[13px] text-t2">
            {tr("ui.pages_trafficShaper.withoutADriverWindowsCan")}
          </p>
        </Panel>
      </div>

      <GlassModal
        open={edit !== null}
        onClose={() => setEdit(null)}
        title={edit?.app ? tr("ui.pages_trafficShaper.ruleFor", { app: edit.app }) : tr("ui.pages_trafficShaper.newRule")}
        footer={
          <>
            <GlassButton onClick={() => setEdit(null)}>{tr("ui.pages_trafficShaper.cancel")}</GlassButton>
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
              {tr("ui.pages_trafficShaper.save")}
            </GlassButton>
          </>
        }
      >
        {edit && (
          <div>
            <Row label={tr("ui.pages_trafficShaper.appExeName")}>
              <input className="otx-input num w-60" value={edit.app} onChange={(e) => setEdit({ ...edit, app: e.target.value })} aria-label={tr("ui.pages_trafficShaper.appExeName2")} placeholder="example.exe" />
            </Row>
            <Row label={tr("ui.pages_trafficShaper.action")}>
              <GlassSegmented<RuleAction> label={tr("ui.pages_trafficShaper.ruleAction")} size="sm" value={edit.action} onChange={(v) => setEdit({ ...edit, action: v })} options={[{ value: "allow", label: tr("ui.pages_trafficShaper.allow") }, { value: "limit", label: tr("ui.pages_trafficShaper.limit") }, { value: "block", label: tr("ui.pages_trafficShaper.block") }]} />
            </Row>
            {edit.action === "limit" && (
              <>
                <Row label={tr("ui.pages_trafficShaper.uploadLimitKbps")}>
                  <input className="otx-input num w-32" type="number" min={64} value={edit.upKbps ?? 0} onChange={(e) => setEdit({ ...edit, upKbps: Math.max(0, Number(e.target.value)) })} aria-label={tr("ui.pages_trafficShaper.uploadLimit")} />
                </Row>
              </>
            )}
            {edit.action !== "allow" && editCheck?.kind === "never" && (
              <p className="mt-3 text-[13px] text-warn">
                {edit.app}{" "}{tr("ui.pages_trafficShaper.isNeverBlockedOrLimited")}{" "}{editCheck.why}.
              </p>
            )}
            {edit.action !== "allow" && editCheck?.kind === "suspended" && (
              <p className="mt-3 text-[13px] text-t2">
                {tr("ui.pages_trafficShaper.whileAGameRunsThis")}{" "}{editCheck.why}.
              </p>
            )}
            <p className="mt-3 text-[13px] text-t2">
              {tr("ui.pages_trafficShaper.downloadLimitsAndDscpPriority")}
            </p>
          </div>
        )}
      </GlassModal>
    </div>
  );
}
