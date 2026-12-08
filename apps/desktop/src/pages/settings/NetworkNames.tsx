// Settings → Network names: DB-IP Lite, downloaded only when asked (Step 11.9, D-v3-19).

import { tr } from "../../i18n";
import "../../i18n/ui/pages_settings_networkNames";
import { Download, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../../backend";
import type { GeoStatus } from "../../backend/types";
import { Panel } from "../../components/ui";
import { GlassBadge, GlassButton } from "../../design-system";

/** The attribution DB-IP asks for, with its link (CC BY 4.0). */
export function DbIpCredit() {
  return (
    <a
      className="underline underline-offset-2 hover:text-t1"
      href="https://db-ip.com"
      target="_blank"
      rel="noreferrer noopener"
    >
      {tr("ui.pages_settings_networkNames.ipGeolocationByDbIp")}
    </a>
  );
}

/** Link to the licence DB-IP's data is under (CC BY 4.0 asks for one). */
export function CcByLink() {
  return (
    <a
      className="underline underline-offset-2 hover:text-t1"
      href="https://creativecommons.org/licenses/by/4.0/"
      target="_blank"
      rel="noreferrer noopener"
    >
      {tr("ui.pages_settings_networkNames.ccBy40")}
    </a>
  );
}

export function NetworkNames() {
  const [st, setSt] = useState<GeoStatus | null>(null);
  const [busy, setBusy] = useState<"download" | "remove" | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(
    () =>
      void backend
        .getGeoStatus()
        .then(setSt)
        .catch(() => setSt(null)),
    [],
  );

  const run = async (what: "download" | "remove") => {
    setBusy(what);
    setError(null);
    try {
      setSt(
        what === "download"
          ? await backend.downloadGeo()
          : await backend.removeGeo(),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };
  const built = st?.builtUnix
    ? new Date(st.builtUnix * 1000).toLocaleDateString(undefined, {
        year: "numeric",
        month: "long",
      })
    : null;
  const mb = st ? `about ${st.downloadMb.toFixed(0)} MB` : "about 17 MB";

  return (
    <Panel
      title={tr("ui.pages_settings_networkNames.networkNames")}
      help={tr("ui.pages_settings_networkNames.countryAndNetworkAsnNames")}
    >
      <div className="flex flex-wrap items-center gap-2">
        {st?.installed ? (
          <GlassBadge tone="ok">
            {tr("ui.pages_settings_networkNames.installed")}{built ? ` · ${built}` : ""}
          </GlassBadge>
        ) : (
          <GlassBadge tone="neutral">{tr("ui.pages_settings_networkNames.notDownloaded")}</GlassBadge>
        )}
        {st?.stale && (
          <GlassBadge tone="warn">{tr("ui.pages_settings_networkNames.aNewerMonthIsProbably")}</GlassBadge>
        )}
      </div>
      <p className="mt-3 text-[13px] text-t2">
        {st?.installed
          ? tr("ui.pages_settings_networkNames.usesMbOnDiskAddresses", { v: (st.sizeBytes / 1048576).toFixed(0) })
          : tr("ui.pages_settings_networkNames.downloadsTwoFilesFromDownload", { mb: mb })}
      </p>
      <p className="mt-2 text-[13px] text-t2">
        {tr("ui.pages_settings_networkNames.dbIpUpdatesTheData")}
      </p>
      <div className="mt-3 flex flex-wrap gap-2">
        <GlassButton
          size="sm"
          icon={<Download size={14} />}
          loading={busy === "download"}
          disabled={busy !== null}
          onClick={() => void run("download")}
        >
          {st?.installed ? tr("ui.pages_settings_networkNames.update", { mb: mb }) : tr("ui.pages_settings_networkNames.download", { mb: mb })}
        </GlassButton>
        {st?.installed && (
          <GlassButton
            size="sm"
            kind="ghost"
            icon={<Trash2 size={14} />}
            loading={busy === "remove"}
            disabled={busy !== null}
            onClick={() => void run("remove")}
          >
            {tr("ui.pages_settings_networkNames.remove")}
          </GlassButton>
        )}
      </div>
      {error && <p className="mt-2 text-[13px] text-warn">{error}</p>}
      <p className="mt-3 text-[13px] text-t2">
        <DbIpCredit />{tr("ui.pages_settings_networkNames.licensedUnder")}<CcByLink />.
      </p>
    </Panel>
  );
}
