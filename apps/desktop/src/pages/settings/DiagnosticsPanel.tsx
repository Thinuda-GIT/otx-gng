import { tr } from "../../i18n";
import "../../i18n/ui/pages_settings_diagnosticsPanel";
import { FileArchive } from "lucide-react";
import { useState } from "react";
import { backend } from "../../backend";
import { Panel } from "../../components/ui";
import { GlassButton, GlassModal, GlassToggle } from "../../design-system";
import { APP_VERSION } from "../../shell/Sidebar";
import { buildDiagnostics, zip, type DiagFile, type DiagnosticsInputs } from "../../lib/diagnostics";
import { useCheckup } from "../../store/checkup";
import { exportSettings } from "../../store/settings";
import { useUi } from "../../store/ui";

/** Settings → Diagnostics (Step 16): a ZIP for bug reports, redacted, previewed before saving. */
export function DiagnosticsPanel() {
  const toast = useUi((s) => s.toast);
  const [inputs, setInputs] = useState<{ i: DiagnosticsInputs; user: string | null; pc: string | null } | null>(null);
  const [hideIps, setHideIps] = useState(true);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<string | null>(null);

  const gather = async () => {
    setBusy(true);
    try {
      const [ctx, system, conn, changes] = await Promise.all([
        backend.getDiagnosticsContext(),
        backend.getSystemInfo().catch(() => null),
        backend.getCoreConnection().catch(() => null),
        backend.getChanges().catch(() => null),
      ]);
      const settings = (JSON.parse(exportSettings()) as { settings: unknown }).settings;
      const activity = useUi.getState().activity.map((a) => `${new Date(a.at).toISOString()} ${a.text}`);
      if (ctx.lastCrash) activity.push("", tr("ui.pages_settings_diagnosticsPanel.lastCrash"), ctx.lastCrash);
      setInputs({
        user: ctx.userName,
        pc: ctx.computerName,
        i: {
          appVersion: APP_VERSION,
          coreVersion: conn?.status?.coreVersion ?? null,
          windowsBuild: system ? `${system.info.os.build}.${system.info.os.ubr}` : null,
          hardware: system?.info ?? null,
          coreLog: ctx.coreLog,
          coreLogNote: ctx.coreLogNote,
          journal: changes,
          settings,
          checkup: useCheckup.getState().last,
          activity,
          createdAt: new Date(),
        },
      });
      setOpen(null);
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_settings_diagnosticsPanel.failed"), body: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const files: DiagFile[] = inputs ? buildDiagnostics(inputs.i, { userName: inputs.user, computerName: inputs.pc, hidePublicIps: hideIps }) : [];

  const save = async () => {
    if (!inputs) return;
    // A fixed ASCII file name (the Rust side accepts only plain names).
    const name = `OTX.GNG diagnostics ${inputs.i.createdAt.toISOString().slice(0, 10)}.zip`;
    const bytes = zip(files, inputs.i.createdAt);
    if (bytes.length > 32 * 1024 * 1024) {
      toast({ tone: "error", title: tr("ui.pages_settings_diagnosticsPanel.failed"), body: tr("ui.pages_settings_diagnosticsPanel.tooLarge") });
      return;
    }
    try {
      const where = await backend.saveDiagnostics(name, bytes);
      toast({ tone: "ok", title: tr("ui.pages_settings_diagnosticsPanel.saved"), body: where });
      setInputs(null);
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_settings_diagnosticsPanel.failed"), body: String(e) });
    }
  };

  return (
    <Panel title={tr("ui.pages_settings_diagnosticsPanel.title")} help={tr("ui.pages_settings_diagnosticsPanel.help")}>
      <p className="mb-3 text-[13px] text-t2">{tr("ui.pages_settings_diagnosticsPanel.intro")}</p>
      <GlassButton size="sm" icon={<FileArchive size={14} />} loading={busy} onClick={() => void gather()}>
        {tr("ui.pages_settings_diagnosticsPanel.create")}
      </GlassButton>
      <GlassModal open={inputs !== null} onClose={() => setInputs(null)} title={tr("ui.pages_settings_diagnosticsPanel.previewTitle")}>
        <p className="mb-3 text-[13px] text-t2">{tr("ui.pages_settings_diagnosticsPanel.previewIntro")}</p>
        <label className="mb-3 flex items-center gap-2 text-[13px] text-t1">
          <GlassToggle label={tr("ui.pages_settings_diagnosticsPanel.hideIps")} checked={hideIps} onChange={setHideIps} />
          {tr("ui.pages_settings_diagnosticsPanel.hideIps")}
        </label>
        <ul className="max-h-[50vh] space-y-1 overflow-auto" aria-label={tr("ui.pages_settings_diagnosticsPanel.files")}>
          {files.map((f) => (
            <li key={f.name}>
              <button type="button" id={`diag-${f.name}`} className="num w-full text-left text-[13px] text-t1 hover:text-accent" aria-expanded={open === f.name} onClick={() => setOpen(open === f.name ? null : f.name)}>
                {f.name} <span className="text-t2">({new TextEncoder().encode(f.text).length.toLocaleString()} B)</span>
              </button>
              {open === f.name && (
                <pre className="num mt-1 max-h-64 overflow-auto whitespace-pre-wrap rounded-md bg-black/30 p-2 text-[11px] text-t2" tabIndex={0} aria-labelledby={`diag-${f.name}`}>
                  {f.text}
                </pre>
              )}
            </li>
          ))}
        </ul>
        <div className="mt-4 flex justify-end gap-2">
          <GlassButton size="sm" onClick={() => setInputs(null)}>
            {tr("ui.pages_settings_diagnosticsPanel.cancel")}
          </GlassButton>
          <GlassButton size="sm" kind="primary" onClick={() => void save()}>
            {tr("ui.pages_settings_diagnosticsPanel.save")}
          </GlassButton>
        </div>
      </GlassModal>
    </Panel>
  );
}
