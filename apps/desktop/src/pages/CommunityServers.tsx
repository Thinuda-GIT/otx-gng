import { tr } from "../i18n";
import "../i18n/ui/pages_communityServers";
import { BookOpen, Radar, ShieldCheck, ShieldX, Star } from "lucide-react";
import { useEffect, useState } from "react";
import { backend } from "../backend";
import type { CommunityEntry, CommunityStatus } from "../backend/types";
import { PageHeader, Panel, Row } from "../components/ui";
import { GlassBadge, GlassButton, TierBadge } from "../design-system";
import { useUi } from "../store/ui";
import { useSettings } from "../store/settings";

/** host:port, where host is a DNS name or IPv4 address and port is 1-65535. */
export function isValidRelayAddress(s: string): boolean {
  const m = /^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*):(\d{1,5})$/i.exec(s.trim());
  if (!m) return false;
  const port = Number(m[5]);
  return port >= 1 && port <= 65535;
}

/** The client ID a relay's host gives each player (hex, up to 16 digits). */
export function isValidClientId(s: string): boolean {
  return /^[0-9a-f]{1,16}$/i.test(s.trim());
}

const dateOf = (unix: number) => new Date(unix * 1000).toISOString().slice(0, 10);

export function CommunityServers() {
  const [items, setItems] = useState<CommunityEntry[]>([]);
  const [status, setStatus] = useState<CommunityStatus | null>(null);
  const [updating, setUpdating] = useState(false);
  const [clientId, setClientId] = useState("");
  const [pinging, setPinging] = useState<string | null>(null);
  const [addr, setAddr] = useState("");
  const [token, setToken] = useState("");
  const toast = useUi((s) => s.toast);
  const allowed = useSettings((s) => s.communityLists);

  useEffect(() => {
    void backend.getCommunity().then(setItems);
    void backend.getCommunityStatus().then(setStatus);
  }, []);

  const update = async () => {
    setUpdating(true);
    try {
      const s = await backend.updateCommunityList();
      setStatus(s);
      setItems(await backend.getCommunity());
      toast(s.rejected ? { tone: "warn", title: tr("ui.pages_communityServers.listNotUpdated"), body: s.rejected } : { tone: "ok", title: tr("ui.pages_communityServers.usingSignedListV", { version: s.version }) });
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_communityServers.listNotUpdated"), body: String(e) });
    } finally {
      setUpdating(false);
    }
  };

  const ping = async (id: string) => {
    setPinging(id);
    try {
      const ms = await backend.pingCommunity(id);
      setItems((xs) => xs.map((x) => (x.id === id ? { ...x, pingMs: ms } : x)));
    } catch (e) {
      toast({ tone: "error", title: tr("ui.pages_communityServers.testFailed"), body: String(e) });
    } finally {
      setPinging(null);
    }
  };

  const addrOk = isValidRelayAddress(addr);
  const tokenOk = token.trim().length >= 16;
  const idOk = isValidClientId(clientId);

  return (
    <div>
      <PageHeader
        title={tr("ui.pages_communityServers.communityServers")}
        subtitle={tr("ui.pages_communityServers.publicDnsResolversAndCommunity")}
        tier={1}
      />
      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.4fr_1fr]">
        <Panel title={tr("ui.pages_communityServers.listsAndRelays")} help={tr("ui.pages_communityServers.ratingsComeOnlyFromYour")}>
          <ul className="divide-y divide-white/[0.06]">
            {items.map((c) => (
              <li key={c.id} className={`flex items-center gap-3 py-3 ${c.signatureOk ? "" : "opacity-60"}`}>
                <button
                  type="button"
                  aria-label={c.favorite ? tr("ui.pages_communityServers.removeFromFavorites", { name: c.name }) : tr("ui.pages_communityServers.addToFavorites", { name: c.name })}
                  aria-pressed={c.favorite}
                  disabled={!c.signatureOk}
                  onClick={() => setItems((xs) => xs.map((x) => (x.id === c.id ? { ...x, favorite: !x.favorite } : x)))}
                  className="text-t2 hover:text-warn disabled:cursor-not-allowed"
                >
                  <Star size={18} fill={c.favorite ? "currentColor" : "none"} className={c.favorite ? "text-warn" : ""} aria-hidden />
                </button>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2 text-t1">
                    {c.name}
                    {c.kind === "relay" ? <TierBadge tier={2} /> : <TierBadge tier={1} />}
                    {!c.signatureOk ? null : c.origin === "signed" ? (
                      <GlassBadge tone="ok">
                        <ShieldCheck size={12} aria-hidden />{" "}{tr("ui.pages_communityServers.signatureOk")}
                      </GlassBadge>
                    ) : (
                      <GlassBadge tone="info">{c.origin === "yours" ? tr("ui.pages_communityServers.addedByYou") : tr("ui.pages_communityServers.bundledWithTheApp")}</GlassBadge>
                    )}
                    {c.signatureOk ? null : (
                      <GlassBadge tone="danger">
                        <ShieldX size={12} aria-hidden />{" "}{tr("ui.pages_communityServers.rejected")}
                      </GlassBadge>
                    )}
                  </div>
                  <div className="num truncate text-[12px] text-t2">
                    {c.address} · {c.region} · {c.source}
                  </div>
                </div>
                <span className="num w-16 text-right text-t1">{c.pingMs ? tr("ui.pages_communityServers.ms", { v: c.pingMs.toFixed(0) }) : "-"}</span>
                {c.kind === "relay" && (
                  <GlassButton
                    size="sm"
                    icon={<Radar size={14} />}
                    disabled={!c.signatureOk || !c.testable}
                    title={c.testable ? undefined : tr("ui.pages_communityServers.needsCredentials")}
                    loading={pinging === c.id}
                    onClick={() => void ping(c.id)}
                  >
                    {tr("ui.pages_communityServers.test")}
                  </GlassButton>
                )}
              </li>
            ))}
          </ul>
          {status && (
            <div className="mt-4 flex flex-wrap items-center justify-between gap-3 text-[13px] text-t2">
              <span>
                {status.source === "downloaded" ? tr("ui.pages_communityServers.signedListV", { version: status.version }) : tr("ui.pages_communityServers.listBundledWithThisVersion", { version: status.version })}{tr("ui.pages_communityServers.validUntil")}{" "}{dateOf(status.validUntil)}.
                {status.validUntil * 1000 < Date.now() && <span className="block text-warn">{tr("ui.pages_communityServers.bundledExpired")}</span>}
                {!status.keyConfigured && tr("ui.pages_communityServers.downloadingNewerListsTurnsOn")}
                {status.rejected && <span className="block text-warn">{status.rejected}</span>}
              </span>
              <GlassButton size="sm" loading={updating} disabled={!status.keyConfigured || !allowed} title={allowed ? undefined : tr("ui.pages_communityServers.turnOnInPrivacy")} onClick={() => void update()}>
                {tr("ui.pages_communityServers.checkForANewerList")}
              </GlassButton>
            </div>
          )}
          <p className="mt-2 text-[12px] text-t2">{tr("ui.pages_communityServers.checkingDownloadsTwoSmallFiles")}</p>
        </Panel>

        <div className="space-y-5">
          <Panel title={tr("ui.pages_communityServers.addYourOwnRelay")}>
            <Row label={tr("ui.pages_communityServers.address")} hint={addr && !addrOk ? tr("ui.pages_communityServers.useHostPortForExample") : undefined}>
              <input className="otx-input num w-56" value={addr} onChange={(e) => setAddr(e.target.value)} placeholder={tr("ui.pages_communityServers.relayExampleOrg51820")} aria-label={tr("ui.pages_communityServers.relayAddress")} aria-invalid={addr !== "" && !addrOk} />
            </Row>
            <Row label={tr("ui.pages_communityServers.clientId")} hint={clientId && !idOk ? tr("ui.pages_communityServers.aHexadecimalNumberUpTo") : tr("ui.pages_communityServers.givenToYouByThe")}>
              <input className="otx-input num w-56" value={clientId} onChange={(e) => setClientId(e.target.value)} placeholder="1a2b3c" aria-label={tr("ui.pages_communityServers.relayClientId")} aria-invalid={clientId !== "" && !idOk} />
            </Row>
            <Row label={tr("ui.pages_communityServers.accessToken")} hint={token && !tokenOk ? tr("ui.pages_communityServers.tokensAreAtLeast16") : tr("ui.pages_communityServers.givenToYouByThe2")}>
              <input className="otx-input num w-56" type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} aria-label={tr("ui.pages_communityServers.relayAccessToken")} aria-invalid={token !== "" && !tokenOk} />
            </Row>
            <div className="mt-3 flex justify-end">
              <GlassButton
                kind="primary"
                disabled={!addrOk || !tokenOk || !idOk}
                onClick={() => {
                  const relays = useSettings.getState().relays;
                  useSettings.getState().set("relays", [...relays, { id: `relay-${Date.now()}`, name: addr.split(":")[0]!, address: addr.trim(), clientId: clientId.trim().toLowerCase(), token: token.trim() }]);
                  toast({ tone: "ok", title: tr("ui.pages_communityServers.relayAdded"), body: tr("ui.pages_communityServers.storedOnlyOnThisPc") });
                  void backend.getCommunity().then(setItems);
                  setAddr("");
                  setClientId("");
                  setToken("");
                }}
              >
                {tr("ui.pages_communityServers.addRelay")}
              </GlassButton>
            </div>
          </Panel>
          <Panel title={tr("ui.pages_communityServers.hostARelay")}>
            <p className="text-t2">
              {tr("ui.pages_communityServers.anyoneCanRunTheOpen")}
            </p>
            <div className="mt-3">
              <GlassButton icon={<BookOpen size={16} />} onClick={() => toast({ tone: "info", title: tr("ui.pages_communityServers.guideDocsRelayHostingMd"), body: tr("ui.pages_communityServers.inTheOtxGngRepository") })}>
                {tr("ui.pages_communityServers.readTheHostingGuide")}
              </GlassButton>
            </div>
          </Panel>
        </div>
      </div>
    </div>
  );
}
