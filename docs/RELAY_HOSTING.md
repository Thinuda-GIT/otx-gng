# Hosting an OTX Relay (Tier 2, optional)

An OTX Relay forwards game traffic for players you give access to. It is a single small binary
(or one Docker container). It is **never an open proxy**:

- every request is authenticated with the player's own client ID and token (HMAC-SHA256): game
  packets, the latency ping, the health/version check and the probe. Anything else gets no reply
  at all. Control requests carry a signed timestamp: a copy recorded on the way and sent again (a
  replay), or one more than a minute away from the relay's clock, is dropped silently. A player
  over the limit gets at most one short "rate limited" reply a second. Replies are signed too, so
  nobody can fake a relay's answer. Keep the relay's clock synchronised (NTP);
- it only forwards to the game-server IP ranges you list in `allow.txt`;
- each player is rate-limited (default 2000 packets/s and 2 MB/s; pings and health checks 10 a
  second; probes 1 a second and one at a time; at most 32 probes run at once on the relay);
- the probe needs an unprivileged ICMP "ping socket" on Linux. Docker allows it by default; some
  container runtimes (Podman, Kubernetes) don't (`sysctl net.ipv4.ping_group_range` shows `1 0`).
  Then the relay answers probes with "unavailable" and the app says the estimate can't be made,
  instead of blaming the game server;
- packet contents are never logged or stored; only counters exist, in memory. The relay prints one
  line when it starts and nothing per player or per packet.

## What works today, and what does not

- **Works:** the relay server; authenticated forwarding; dual-path de-duplication (the first copy
  wins); the latency ping used by OTX.GNG's Community Servers page; the health/version check; the
  probe behind Connections → "Would a relay help?".
- **Not finished:** redirecting a game's traffic on Windows into the relay. That needs a network
  driver on the player's PC (WireGuard-NT or WinDivert), which must be bundled, code-signed and
  checked against each anti-cheat in a VM before it ships. Until then, OTX.GNG can measure relay
  latency but does not route games through relays.

## Run it

1. Create `relay-config/clients.txt`, one line per player: `<client id in hex> <token>`. Make each
   token random and at least 16 characters (for example from a password manager).
   ```
   1a2b3c4d  replace-with-a-long-random-token
   ```
2. Create `relay-config/allow.txt` with the game-server ranges this relay may reach, one IPv4 CIDR
   per line. Use ranges the game's publisher documents; do not allow `0.0.0.0/0`.
3. Start it:
   ```
   docker build -f crates/otx-relay/Dockerfile -t otx-relay .
   docker run -d --name otx-relay --restart unless-stopped -p 51888:51888/udp -v "$PWD/relay-config:/config:ro" otx-relay
   ```
   Or without Docker: `cargo run --release -p otx-relay -- --listen 0.0.0.0:51888 --clients clients.txt --allow allow.txt`.
4. Open UDP port 51888 in the server's firewall.
5. Give each player the address (`your.host:51888`), their client ID and their token. They add
   them in OTX.GNG → Community Servers.

To be listed in the community list for everyone, open a pull request that adds your relay to
`community/servers.v1.json` with your contact (an https page or an e-mail address) and region.
After review, the maintainer signs the new list; players still need a client ID and token from
you to use it.

## The probe ("Would a relay help?")

OTX.GNG asks the relay to ping the game server the player is analysing, so it can estimate
"player → relay → game server" against the direct path. The probe is deliberately narrow:

- **ICMP echo only**, at most 10 echoes per request, one request a second per token. No ports, and
  the payload is fixed by the relay, never chosen by the player.
- **Private and reserved addresses are refused** (10/8, 172.16/12, 192.168/16, 127/8, 169.254/16,
  100.64/10, 0/8, 192.0.0/24, documentation and benchmarking ranges, multicast, 240/4), so it
  can't be used to look around the relay's own network.
- The target doesn't have to be in `allow.txt` (it is only pinged, never sent game traffic).
- If the game server ignores ICMP, OTX.GNG shows the estimate as unavailable.

On Linux the relay uses an unprivileged ICMP "ping socket", which needs the container's group in
`net.ipv4.ping_group_range`. Docker sets that range for containers by default; check with
`docker exec otx-relay cat /proc/sys/net/ipv4/ping_group_range` (it should not be `1 0`). If it
is, start the container with `--sysctl net.ipv4.ping_group_range="0 2147483647"`. No raw sockets
and no extra capabilities are needed.

## Security notes

- Keep `clients.txt` readable only by the relay (`chmod 600`); it holds every player's token.
  Remove a line and restart the relay to revoke a player.
- Run the container as its built-in unprivileged `relay` user (the default) with the config
  mounted read-only, as in the command above.
- Allow only the game's documented server ranges; never `0.0.0.0/0`.
- Keep the image updated (`docker build --pull`); `otx-relay --version` prints the version, and
  OTX.GNG can read it through the authenticated health check.
- Older OTX.GNG versions (v0.2) used an unauthenticated ping that this relay no longer answers.

## Free hosting and bandwidth (estimates, check current terms)

Typical competitive game traffic is about 100 kbit/s down + 60 kbit/s up per player, which is
about **72 MB per player-hour** the relay must send out. Dual-path roughly doubles the
client-to-relay leg.

| Host | Free egress | Player-hours per month (≈) |
|---|---|---|
| Oracle Cloud Always Free (ARM VM) | 10 TB/month | ≈ 139,000 (≈ 190 players around the clock) |
| Google Cloud e2-micro free tier | 1 GB/month | ≈ 14 (not usable) |
| A home PC on a fast connection | your upload | limited by your upload speed and ISP terms |

Free tiers change; Oracle asks for a card to verify identity (it is not charged on the free tier).
CPU is not the bottleneck: about 128 packets/s per player is trivial.

## Latency

A relay only helps when it gives a better path than your ISP's. Put it close to the game servers
(same city or data centre region) and compare in OTX.GNG: Community Servers → Test shows your
latency to the relay; Connections → Route analysis shows the direct path.
