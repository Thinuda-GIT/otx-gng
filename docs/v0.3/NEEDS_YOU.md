# OTX.GNG v0.3.0 — things only Thinuda can do

Claude Code fills in exact instructions as each item becomes ready. Nothing here is needed yet unless marked **Now**.

| # | Item | Status | When |
|---|---|---|---|
| 1 | Review and merge `release/v0.3`; push tag `v0.3.0`; publish the draft release | Waiting | After Step 19 |
| 2 | Apply to SignPath Foundation (free code signing) | **Ready** — see below | Any time; releases stay unsigned (with a warning) until approved |
| 3 | Create the updater key pair; add the private key + password as GitHub secrets; give Claude Code the public key | **Ready** — see below | Before the first release with auto-update |
| 11 | Allow Claude Code to download `tauri-plugin-updater` (Rust crate) and `@tauri-apps/plugin-updater` (npm) so the in-app updater can be wired in | **Now** (say "OK to download the updater plugin") | Step 17; the release pipeline already produces `latest.json` |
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

### Item 2 — SignPath Foundation (Step 17)

The pipeline is ready (`.github/workflows/release.yml`); signing switches on by itself once these exist.

1. Turn on multi-factor authentication for your GitHub account (Settings → Password and authentication).
2. Apply at https://signpath.org/ (open-source programme). Point them to the repository, the
   [code signing policy](../CODE_SIGNING_POLICY.md) (it already contains their attribution sentence and the
   roles: you are author, reviewer and approver) and the [privacy policy](../PRIVACY.md). Their conditions
   include an uninstaller and warnings before system changes; OTX.GNG has both.
3. When approved, in SignPath create project `otx-gng` with signing policy `release-signing` and two
   artifact configurations: `binaries` (a ZIP with `otx-gng.exe` and `otx-core-x86_64-pc-windows-msvc.exe`)
   and `installer` (a ZIP with the one `*-setup.exe`). Turn on manual approval for the policy and MFA on
   your SignPath account.
4. In GitHub → repository Settings → Secrets and variables → Actions: secret `SIGNPATH_API_TOKEN`
   (a SignPath CI user token), variable `SIGNPATH_ORGANIZATION_ID`. Optional variables
   `SIGNPATH_PROJECT_SLUG` / `SIGNPATH_POLICY_SLUG` if you chose other names.
5. Test with Actions → Release → Run workflow (dry run ticked): you approve two signing requests on
   SignPath, and the run's artifact holds a signed installer. Add the README line
   "Free code signing provided by SignPath.io, certificate by SignPath Foundation." only after approval.

### Item 3 — the updater key (Step 17)

Run this on your own PC (it only writes the two key files you name; nothing is installed):

```powershell
cd apps\desktop
npx tauri signer generate -w "$env:USERPROFILE\.tauri\otx-gng-updater.key"
```

It asks for a password. Then:

1. Store the private key file and its password in your password manager, and keep a backup offline.
   **If the key is lost, installed copies can't update automatically; everyone must reinstall by hand.**
2. GitHub → Settings → Secrets and variables → Actions → secrets `TAURI_SIGNING_PRIVATE_KEY` (the
   contents of the `.key` file) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. Give Claude Code the **public** key (the `.key.pub` file's contents). Never paste the private key
   into a chat.

Until then the release workflow skips `latest.json` with a warning, and the app doesn't update itself.

