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
| **WebView2 runtime (installer only)** | Only while installing, and only if Windows lacks the WebView2 runtime: the installer downloads Microsoft's bootstrapper, which installs it. The app itself never does this. | Microsoft (go.microsoft.com) |
| **Update check** | When you press Check for updates in Settings → Updates, and at most once a day (a minute after the window opens) if you turn on automatic checks (off by default): the channel's small update manifest. Installing downloads the signed installer. Nothing about you or this PC is sent beyond what any download sends. Builds without an update key contact nothing. | github.com and release-assets.githubusercontent.com (stable manifest, installer); raw.githubusercontent.com (beta manifest) |
| **Network names database** | Only when you press Download or Update in Settings → Network names: two files, about 17 MB. Lookups then happen on this PC; no address is sent. | download.db-ip.com |
| **Community server list** | Only when you select "Check for a newer list", and only with its switch on in Settings → Privacy (off by default): `servers.v1.json` and its signature. | raw.githubusercontent.com |
| **Game art** | Never: the Library shows art your launchers already keep on this PC, or a placeholder. | — |
| **Live ping to the game** | Automatic while the window is open and a game is connected: one small ICMP echo a second to that game's server. | the game's server |
| **Session recording ping** | Automatic while a game runs and session recording is on (its switch is on the Sessions page, on by default): one small ICMP echo a second to the game's server for the match report, also while the window is hidden. | the game's server |
| **Finding your provider's router** | Automatic, only when the game's server doesn't answer pings (session recording, Mini HUD, Benchmark Lab): a few echoes with a short time-to-live toward 1.1.1.1; they stop at the routers on the way, and your provider's first router is pinged instead. | routers between you and 1.1.1.1 |
| **Live ping when no game runs** | Automatic, only with its switch on (off by default): one small ICMP echo a second to 1.1.1.1. | 1.1.1.1 (Cloudflare) |
| **Relay test** | Only when you press Test: three small authenticated UDP pings. | relays you added |
| **"Would a relay help?"** | Only when you ask in Connections: your relay sends up to 4 ICMP echoes to the server you analysed. The relay sees that server's address. | your relay |
| **PC Checkup DNS test** | Only when you scan, and only if you set custom DNS servers: up to six queries for random names under `example.com`, to check that they answer. | your DNS servers |
| **DNS benchmark** | Only when you run it: DNS queries for random names under `example.com`. | the resolvers you test |
| **Bufferbloat test** | Only when you run it: about 25 MB down and 10 MB up, plus pings to your target. | speed.cloudflare.com |
| **Route analysis** | Only when you run it: ICMP probes toward your target. | your target and routers on the way |
| **Mini HUD ping** | Automatic, only for games you allowed the HUD for: one ICMP echo a second while the game runs and the HUD isn't hidden. | the game's server or your provider's router |
| **Benchmark Lab ping** | During network test runs only: one ICMP echo a second. | the game's server or your first hop |
| **Look up online** | Only when you click “Look up online” (Usage Monitor) or “Search the web for” (Startup): your browser opens a Bing search for the program's file name only. | www.bing.com |
| **Save crash reports** | Never sent. With this switch on (off by default), a crash leaves a redacted text file on this PC (newest 5 kept). | — |

Wi-Fi Doctor reads Windows' own list of nearby networks; it starts no scan and sends nothing.

## Diagnostics and backups

- **Diagnostics export** (Settings → Diagnostics) is made only when you ask and saved to your
  Downloads folder (never over an older export); nothing is sent. Before saving you see every file in it. User and PC names are replaced
  by `<user>` and `<pc>`, profile folders by `C:\Users\<user>`, account SIDs by `<sid>`, public IP addresses by
  `<public-ip>` (on by default; you can keep them), and tokens, passwords and keys are removed from
  the settings.
- **Backups** (Settings → Backups) hold settings, game profiles and Benchmark Lab results. Relay
  tokens are never written to a backup.
- **Exported session reports and settings** contain no user name, paths, hardware serials or IP
  addresses.
