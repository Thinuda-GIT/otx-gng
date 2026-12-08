// Settings → Updates (Step 17, D-v3-33): checks only when asked or with automatic checks on;
// installs only the update a check found (the version shown), never while a game runs (the app side refuses).

import { tr } from "../../i18n";
import "../../i18n/ui/pages_settings";
import "../../i18n/ui/pages_settings_updatesPanel";
import { Download, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { backend } from "../../backend";
import type { UpdateInfo, UpdateStatus } from "../../backend/types";
import { Panel, Row, ToggleRow } from "../../components/ui";
import { GlassBadge, GlassButton, GlassSegmented } from "../../design-system";
import { useSettings } from "../../store/settings";

export function UpdatesPanel() {
  const { t } = useTranslation();
  const s = useSettings();
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [busy, setBusy] = useState<"check" | "install" | null>(null);
  const [found, setFound] = useState<UpdateInfo | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);

  useEffect(
    () =>
      void backend
        .getUpdateStatus()
        .then((st) => {
          setStatus(st);
          if (st.pending) setFound(st.pending);
        })
        .catch(() => setStatus(null)),
    [],
  );

  const check = async () => {
    setBusy("check");
    setError(null);
    try {
      setFound(await backend.checkUpdate(s.updateChannel));
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(null);
    }
  };

  const install = async () => {
    setBusy("install");
    setError(null);
    try {
      if (found) await backend.installUpdate(found.version);
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
      setBusy(null);
    }
  };

  const configured = status?.configured === true;
  return (
    <Panel title={t("settings.updates")}>
      {!configured && (
        <div className="mb-3 flex flex-wrap items-start gap-2">
          <GlassBadge tone="neutral">{tr("ui.pages_settings_updatesPanel.notAvailable")}</GlassBadge>
          <p className="text-[13px] text-t2">{tr("ui.pages_settings_updatesPanel.noKey")}</p>
        </div>
      )}
      <Row label={t("settings.channel")}>
        <GlassSegmented
          label={t("settings.channel")}
          size="sm"
          value={s.updateChannel}
          onChange={(v) => {
            if (busy !== null) return; // a check or install for the current channel is running
            s.set("updateChannel", v);
            setFound(undefined);
          }}
          options={[
            { value: "stable", label: tr("ui.pages_settings.stable") },
            { value: "beta", label: tr("ui.pages_settings.beta") },
          ]}
        />
      </Row>
      <ToggleRow
        label={tr("ui.pages_settings_updatesPanel.autoCheck")}
        hint={tr("ui.pages_settings_updatesPanel.autoCheckHint")}
        checked={s.updateAutoCheck}
        disabled={!configured}
        onChange={(v) => s.set("updateAutoCheck", v)}
      />
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <GlassButton size="sm" icon={<RefreshCw size={14} />} loading={busy === "check"} disabled={!configured || busy !== null} onClick={() => void check()}>
          {busy === "check" ? tr("ui.pages_settings_updatesPanel.checking") : tr("ui.pages_settings_updatesPanel.checkNow")}
        </GlassButton>
        {found && (
          <GlassButton size="sm" kind="primary" icon={<Download size={14} />} loading={busy === "install"} disabled={busy !== null} onClick={() => void install()}>
            {tr("ui.pages_settings_updatesPanel.install", { version: found.version })}
          </GlassButton>
        )}
      </div>
      <div aria-live="polite">
        {found === null && status && (
          <p className="mt-2 text-[13px] text-t2">{tr("ui.pages_settings_updatesPanel.upToDate", { version: status.current })}</p>
        )}
        {found && (
          <div className="mt-2 text-[13px] text-t2">
            <p className="text-t1">{tr("ui.pages_settings_updatesPanel.available", { version: found.version })}</p>
            {found.notes && (
              <details className="mt-1">
                <summary className="cursor-pointer">{tr("ui.pages_settings_updatesPanel.notes")}</summary>
                <pre className="mt-1 max-h-48 overflow-auto whitespace-pre-wrap font-sans">{found.notes.slice(0, 4000)}</pre>
              </details>
            )}
            <p className="mt-1">{busy === "install" ? tr("ui.pages_settings_updatesPanel.installing") : tr("ui.pages_settings_updatesPanel.installNote")}</p>
          </div>
        )}
        {error && <p className="mt-2 text-[13px] text-warn">{error}</p>}
      </div>
    </Panel>
  );
}
