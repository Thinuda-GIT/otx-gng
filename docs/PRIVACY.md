# Privacy

OTX.GNG — Built and performed by Thinuda.

- **No account, no ads, no telemetry.** There is no OTX.GNG server and nothing to switch on: the app
  has nowhere to send usage data. (Versions up to 0.2 showed a "share anonymous usage statistics"
  switch that did nothing; 0.3 removed it.)
- **Everything stays on your PC:** system facts, process lists, network counters, settings,
  game profiles, relay tokens and the change journal. The settings the tray needs after an autostart
  (automation and enabled hotkeys) are kept in `%LOCALAPPDATA%\OTX.GNG`; notifications are shown by Windows
  on this PC only.

## Every network request OTX.GNG can make

Settings → Privacy shows the same list. "Only when you click" means the request is part of
something you start; nothing in that group happens on its own. Optional automatic requests have a
switch and are **off by default**.

| Request | When | Goes to |
|---|---|---|
| **Update check** | Only when you click Settings → Check for updates. Never automatic in this version. | github.com |
| **Network names database** | Only when you press Download or Update in Settings → Network names: two files, about 17 MB. Lookups then happen on this PC; no address is sent. | download.db-ip.com |
| **Community server list** | Only when you select "Check for a newer list", and only with its switch on in Settings → Privacy (off by default): `servers.v1.json` and its signature. | raw.githubusercontent.com |
| **Game art** | Never: the Library shows art your launchers already keep on this PC, or a placeholder. | — |
| **Live ping to the game** | Automatic while the window is open and a game is connected: one small ICMP echo a second to that game's server. | the game's server |
| **Live ping when no game runs** | Automatic, only with its switch on (off by default): one small ICMP echo a second to 1.1.1.1. | 1.1.1.1 (Cloudflare) |
| **Relay test** | Only when you press Test: three small authenticated UDP pings. | relays you added |
| **"Would a relay help?"** | Only when you ask in Connections: your relay sends up to 4 ICMP echoes to the server you analysed. The relay sees that server's address. | your relay |
| **DNS benchmark** | Only when you run it: DNS queries for random names under `example.com`. | the resolvers you test |
| **Bufferbloat test** | Only when you run it: about 25 MB down and 10 MB up, plus pings to your target. | speed.cloudflare.com |
| **Route analysis** | Only when you run it: ICMP probes toward your target. | your target and routers on the way |
| **Mini HUD ping** | Automatic, only for games you allowed the HUD for: one ICMP echo a second while the game runs and the HUD isn't hidden. | the game's server or your first hop |
| **Benchmark Lab ping** | During network test runs only: one ICMP echo a second. | the game's server or your first hop |
| **Look up online** | Only when you click it in the Usage Monitor: your browser opens with the program's file name only. | your browser's search |
| **Save crash reports** | Never sent. With this switch on (off by default), a crash leaves a redacted text file on this PC (newest 5 kept). | — |

Wi-Fi Doctor reads Windows' own list of nearby networks; it starts no scan and sends nothing.

## Diagnostics and backups

- **Diagnostics export** (Settings → Diagnostics) is made only when you ask and saved where you
  choose; nothing is sent. Before saving you see every file in it. User and PC names are replaced
  by `<user>` and `<pc>`, profile folders by `C:\Users\<user>`, public IP addresses by
  `<public-ip>` (on by default; you can keep them), and tokens, passwords and keys are removed from
  the settings.
- **Backups** (Settings → Backups) hold settings, game profiles and Benchmark Lab results. Relay
  tokens are never written to a backup.
- **Exported session reports and settings** contain no user name, paths, hardware serials or IP
  addresses.
