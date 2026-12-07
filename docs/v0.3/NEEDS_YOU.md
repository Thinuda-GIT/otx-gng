# OTX.GNG v0.3.0 — things only Thinuda can do

Claude Code fills in exact instructions as each item becomes ready. Nothing here is needed yet unless marked **Now**.

| # | Item | Status | When |
|---|---|---|---|
| 1 | Review and merge `release/v0.3`; push tag `v0.3.0`; publish the draft release | Waiting | After Step 19 |
| 2 | Apply to SignPath Foundation (free code signing) | Waiting — instructions after Step 17 | Any time after Step 17 |
| 3 | Create the updater key pair; add the private key + password as GitHub secrets; give Claude Code the public key | Waiting — command prepared in Step 17 | Step 17 |
| 4 | Create the community-list signing key (keep the private key offline) | **Ready** — see below | Any time; until then only the bundled list is used |
| 5 | Run `docs/v0.3/MANUAL_TEST.md` (Windows 11 clean + upgrade, Windows 10 22H2 VM, laptop/Wi-Fi, anti-cheat games you own) | Waiting | After Step 19 |
| 6 | SmartScreen: submit the installer to Microsoft for analysis; scan with VirusTotal before announcing | Waiting | At release |
| 7 | Optional: winget manifest pull request | Optional | After release |
| 8 | The GitHub repository showed "Not Found" on 2026-11-17; confirm it is public (or intended private) so CI and releases run | **Now** (check only) | — |
| 9 | Allow measuring the v0.3 build on this PC for `PERF.md` "After Step 2" (window memory, tray memory, UI CPU) | Done | Thinuda: "OK to measure here" (2026-12-06) |
| 10 | Allow re-measuring the v0.3 build on this PC after Step 3 (same ~5 min method as #9; autostart is backed up and compared) | Done | Thinuda: "OK to measure" (2026-12-06) |

### Item 9 — why it needs your OK

Starting the app syncs the "Launch on startup" setting, so a development build would rewrite the
Windows autostart entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) to point at the dev
build instead of your installed OTX.GNG. Rule 2.6 forbids that without your OK. Your installed Core
is v0.2.0, so the v0.3 app cannot make any other change through it (it reports "needs repair").

Options: (a) say "OK to measure on this PC" in chat — Claude Code then runs the build for about
5 minutes, measures with `Get-Process`/`Get-CimInstance`, and afterwards resets the autostart entry
to your installed app if you had it on; (b) measure later on a VM (numbers not directly comparable
with the v0.2.0 "Before" column, D-v3-01).

### Item 4 — the community-list signing key (Step 15)

OTX.GNG accepts a downloaded `community/servers.v1.json` only with a signature from a key built into
the app. No key is built in yet, so the app uses the list bundled with it and the "Check for a newer
list" button stays off.

1. On a PC you trust, in a folder **outside** the repository (the tool refuses to write inside one):
   ```
   cargo run -p sign-list -- keygen --out D:\keys\otx-list.pk8
   ```
   It prints the public key (64 hex characters). Back the `.pk8` file up offline; never commit it or
   paste it into chat.
2. Give Claude Code the **public** key (or paste it yourself into `crates/otx-lists/keys/official.pub`).
3. To publish a list: raise `version`, set `validUntil` (Unix seconds, for example 6 months ahead), then
   ```
   cargo run -p sign-list -- sign community/servers.v1.json --key D:\keys\otx-list.pk8
   ```
   and commit both `servers.v1.json` and `servers.v1.json.sig` to `main`. (For CI signing later, the key
   can come from the `OTX_LIST_KEY` environment variable as hex instead of a file.)
