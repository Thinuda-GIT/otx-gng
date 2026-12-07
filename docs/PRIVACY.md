# Privacy

OTX.GNG — Built and performed by Thinuda.

- **No account, no ads, no telemetry.** There is no OTX.GNG server. The "share anonymous usage
  statistics" switch exists for the future, is off by default, and sends nothing in this version.
- **Everything stays on your PC:** system facts, process lists, network counters, settings,
  game profiles, relay tokens and the change journal. The settings the tray needs after an autostart
  (automation and enabled hotkeys) are kept in `%LOCALAPPDATA%\OTX.GNG`; notifications are shown by Windows
  on this PC only.
- **Network requests OTX.GNG makes, only when you start them:**
  - DNS Optimizer: DNS queries for random names under `example.com` to the resolvers you test.
  - Bufferbloat test: pings to your target; downloads ~25 MB from and uploads ~10 MB to
    Cloudflare's public speed-test endpoints (`speed.cloudflare.com`).
  - Network names: when you press Download or Update in Settings → Network names, two files
    (about 17 MB) from `download.db-ip.com`. Lookups then happen on this PC; no address is sent.
  - Route analysis: ICMP probes toward your target.
  - Live ping: one small ICMP echo per second to the detected game server, or `1.1.1.1`, while
    the window is open.
  - Relay test: three small authenticated UDP pings to relays you added.
  - "Would a relay help?" (Connections): one request to your relay asking it to send up to 4 ICMP
    echoes to the game server you are analysing. The relay sees that server's address.
  - Community list: when you select "Check for a newer list", two small files
    (`servers.v1.json` and its signature) from the official GitHub repository
    (raw.githubusercontent.com). Never automatic.
  - Mini HUD (only for games you allowed it for): one small ICMP echo per second to the game
    server (or your first internet hop) while an allowed game runs and you haven't hidden the HUD
    with its hotkey.
  - Benchmark Lab network tests: one small ICMP echo per second to the game server (or your first
    internet hop) during each run. Test results stay on this PC unless you export them.
  - Wi-Fi Doctor reads Windows' own list of nearby networks; it starts no scan and sends nothing.
  - "Look up online" in the Usage Monitor opens your browser with the exe file name only.
- **Crash reports** (when enabled) stay on this PC as a file you can choose to attach to a GitHub issue.
- **Exported reports and settings** contain no user name, paths, hardware serials or IP addresses.
