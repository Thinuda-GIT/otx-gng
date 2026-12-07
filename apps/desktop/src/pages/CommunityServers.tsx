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
      toast(s.rejected ? { tone: "warn", title: "List not updated", body: s.rejected } : { tone: "ok", title: `Using signed list v${s.version}` });
    } catch (e) {
      toast({ tone: "error", title: "List not updated", body: String(e) });
    } finally {
      setUpdating(false);
    }
  };

  const ping = async (id: string) => {
    setPinging(id);
    const ms = await backend.pingCommunity(id);
    setPinging(null);
    setItems((xs) => xs.map((x) => (x.id === id ? { ...x, pingMs: ms } : x)));
  };

  const addrOk = isValidRelayAddress(addr);
  const tokenOk = token.trim().length >= 16;
  const idOk = isValidClientId(clientId);

  return (
    <div>
      <PageHeader
        title="Community Servers"
        subtitle="Public DNS resolvers and community relays from a signed list on GitHub. Every entry is tested from your PC; a list with a bad signature, an expired list or an older one is rejected."
        tier={1}
      />
      <div className="grid grid-cols-1 gap-5 xl:grid-cols-[1.4fr_1fr]">
        <Panel title="Lists and relays" help="Ratings come only from your own measurements. There are no accounts and no cloud votes.">
          <ul className="divide-y divide-white/[0.06]">
            {items.map((c) => (
              <li key={c.id} className={`flex items-center gap-3 py-3 ${c.signatureOk ? "" : "opacity-60"}`}>
                <button
                  type="button"
                  aria-label={c.favorite ? `Remove ${c.name} from favorites` : `Add ${c.name} to favorites`}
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
                    {c.signatureOk ? (
                      <GlassBadge tone="ok">
                        <ShieldCheck size={12} aria-hidden /> Signature OK
                      </GlassBadge>
                    ) : (
                      <GlassBadge tone="danger">
                        <ShieldX size={12} aria-hidden /> Rejected
                      </GlassBadge>
                    )}
                  </div>
                  <div className="num truncate text-[12px] text-t2">
                    {c.address} · {c.region} · {c.source}
                  </div>
                </div>
                <span className="num w-16 text-right text-t1">{c.pingMs ? `${c.pingMs.toFixed(0)} ms` : "-"}</span>
                {c.kind === "relay" && (
                  <GlassButton size="sm" icon={<Radar size={14} />} disabled={!c.signatureOk} loading={pinging === c.id} onClick={() => void ping(c.id)}>
                    Test
                  </GlassButton>
                )}
              </li>
            ))}
          </ul>
          {status && (
            <div className="mt-4 flex flex-wrap items-center justify-between gap-3 text-[13px] text-t2">
              <span>
                {status.source === "downloaded" ? `Signed list v${status.version}` : `List bundled with this version (v${status.version})`}, valid until {dateOf(status.validUntil)}.
                {!status.keyConfigured && " Downloading newer lists turns on once the project publishes its signing key."}
                {status.rejected && <span className="block text-warn">{status.rejected}</span>}
              </span>
              <GlassButton size="sm" loading={updating} disabled={!status.keyConfigured} onClick={() => void update()}>
                Check for a newer list
              </GlassButton>
            </div>
          )}
          <p className="mt-2 text-[12px] text-t2">Checking downloads two small files from the official GitHub repository, only when you select the button.</p>
        </Panel>

        <div className="space-y-5">
          <Panel title="Add your own relay">
            <Row label="Address" hint={addr && !addrOk ? "Use host:port, for example relay.example.org:51820" : undefined}>
              <input className="otx-input num w-56" value={addr} onChange={(e) => setAddr(e.target.value)} placeholder="relay.example.org:51820" aria-label="Relay address" aria-invalid={addr !== "" && !addrOk} />
            </Row>
            <Row label="Client ID" hint={clientId && !idOk ? "A hexadecimal number, up to 16 digits." : "Given to you by the relay's host, with the token."}>
              <input className="otx-input num w-56" value={clientId} onChange={(e) => setClientId(e.target.value)} placeholder="1a2b3c" aria-label="Relay client ID" aria-invalid={clientId !== "" && !idOk} />
            </Row>
            <Row label="Access token" hint={token && !tokenOk ? "Tokens are at least 16 characters." : "Given to you by the relay's host."}>
              <input className="otx-input num w-56" type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} aria-label="Relay access token" aria-invalid={token !== "" && !tokenOk} />
            </Row>
            <div className="mt-3 flex justify-end">
              <GlassButton
                kind="primary"
                disabled={!addrOk || !tokenOk || !idOk}
                onClick={() => {
                  const relays = useSettings.getState().relays;
                  useSettings.getState().set("relays", [...relays, { id: `relay-${Date.now()}`, name: addr.split(":")[0]!, address: addr.trim(), clientId: clientId.trim().toLowerCase(), token: token.trim() }]);
                  toast({ tone: "ok", title: "Relay added", body: "Stored only on this PC. Use Test to measure its latency." });
                  void backend.getCommunity().then(setItems);
                  setAddr("");
                  setClientId("");
                  setToken("");
                }}
              >
                Add relay
              </GlassButton>
            </div>
          </Panel>
          <Panel title="Host a relay">
            <p className="text-t2">
              Anyone can run the open-source OTX Relay on a small server with Docker. Every request needs the player's token, traffic goes only to allow-listed game-server ranges, it is rate-limited, and traffic content is never logged. Its probe answers "Would a relay help?" with ICMP echoes only, never to private addresses.
            </p>
            <div className="mt-3">
              <GlassButton icon={<BookOpen size={16} />} onClick={() => toast({ tone: "info", title: "Guide: docs/RELAY_HOSTING.md", body: "In the OTX.GNG repository on GitHub: setup, tokens, allow-lists and security notes." })}>
                Read the hosting guide
              </GlassButton>
            </div>
          </Panel>
        </div>
      </div>
    </div>
  );
}
