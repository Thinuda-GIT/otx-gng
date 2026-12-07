// Settings → Network names: DB-IP Lite, downloaded only when asked (Step 11.9, D-v3-19).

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
      IP Geolocation by DB-IP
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
      title="Network names"
      help="Country and network (ASN) names for addresses in Connections and Route Lab, looked up on this PC from DB-IP's free databases."
    >
      <div className="flex flex-wrap items-center gap-2">
        {st?.installed ? (
          <GlassBadge tone="ok">
            Installed{built ? ` · ${built}` : ""}
          </GlassBadge>
        ) : (
          <GlassBadge tone="neutral">Not downloaded</GlassBadge>
        )}
        {st?.stale && (
          <GlassBadge tone="warn">A newer month is probably out</GlassBadge>
        )}
      </div>
      <p className="mt-3 text-[13px] text-t2">
        {st?.installed
          ? `Uses ${(st.sizeBytes / 1048576).toFixed(0)} MB on disk. Addresses are looked up on this PC; nothing is sent anywhere.`
          : `Downloads two files from download.db-ip.com (${mb} in total) only when you press the button. After that, addresses are looked up on this PC; nothing is sent anywhere. Without them, Connections and Route Lab show addresses only.`}
      </p>
      <p className="mt-2 text-[13px] text-t2">
        DB-IP updates the data monthly. OTX.GNG never updates it by itself: when
        it's over a month old, press Update here.
      </p>
      <div className="mt-3 flex flex-wrap gap-2">
        <GlassButton
          size="sm"
          icon={<Download size={14} />}
          loading={busy === "download"}
          disabled={busy !== null}
          onClick={() => void run("download")}
        >
          {st?.installed ? `Update (${mb})` : `Download (${mb})`}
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
            Remove
          </GlassButton>
        )}
      </div>
      {error && <p className="mt-2 text-[13px] text-warn">{error}</p>}
      <p className="mt-3 text-[13px] text-t2">
        <DbIpCredit />. Licensed under CC BY 4.0.
      </p>
    </Panel>
  );
}
