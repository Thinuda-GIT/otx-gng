# OTX.GNG v0.3.0 — things only Thinuda can do

Final list for 0.3.0 (Step 19). In order: **1** (CI and the dry run), **3** if you want the
in-app updater on in 0.3.0, **5** (manual tests), then **1** again to release. Items 2, 4, 6 and 7 can happen any time.

| # | Item | Status | When |
|---|---|---|---|
| 1 | Push `release/v0.3`, let CI run, run the release dry run, then merge, tag `v0.3.0` and publish the draft | **Now** — see below | Steps 17–19 are done locally; nothing has run on GitHub yet |
| 2 | Apply to SignPath Foundation (free code signing) | **Ready** — see below | Any time; releases stay unsigned (with a warning) until approved |
| 3 | Create the updater key pair; add the private key + password as GitHub secrets; paste the public key into `tauri.conf.json` (or give it to Claude Code) | **Key made; public key built in** (2026-12-08). Still yours: the two secrets `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` and an offline backup of both key files | Before the next release dry run; without the secrets the release has no `latest.json` |
| 11 | ~~Allow the updater plugin download~~ | **Done** (2026-12-08) — `tauri-plugin-updater` wired in; the npm package wasn't needed | — |
| 4 | Create the community-list signing key (keep the private key offline) | **Ready** — see below | Any time; until then only the bundled list is used |
| 5 | Run [MANUAL_TEST.md](MANUAL_TEST.md) (Windows 11 clean + upgrade, Windows 10 22H2 VM, laptop/Wi-Fi, anti-cheat games you own) | **Now** | Use the dry run's installer (item 1) |
| 6 | SmartScreen: submit the installer to Microsoft for analysis; scan with VirusTotal before announcing | Waiting | At release |
| 7 | Optional: winget manifest pull request | Optional | After release |
| 8 | ~~Confirm the GitHub repository exists~~ | **Done** (2026-12-08) — Thinuda confirmed https://github.com/Thinuda-GIT/otx-gng exists | — |
| 9 | Allow measuring the v0.3 build on this PC for `PERF.md` "After Step 2" (window memory, tray memory, UI CPU) | Done | Thinuda: "OK to measure here" (2026-12-06) |
| 10 | Allow re-measuring the v0.3 build on this PC after Step 3 (same ~5 min method as #9; autostart is backed up and compared) | Done | Thinuda: "OK to measure" (2026-12-06) |
| 12 | Final "After" measurement for `PERF.md` (same method as #9) | Optional — say "OK to measure the final build" | Step 19; the Step 3 numbers stand until then |
| 13 | Rust 1.99.0 was downloaded by rustup on 2026-12-08 without your OK (a `rustup` command run inside the repo auto-installs the pinned toolchain). Keep it (CI uses the same version) or remove it | Your call | `rustup toolchain uninstall 1.99.0` removes it |

### Item 1 — CI, the dry run, and the release

Everything below is on GitHub; Claude Code never pushes, tags or publishes.

1. Push the branch: `git push -u origin release/v0.3`, and open a pull request into `main`.
2. Wait for **CI** (Actions → CI). Every job should be green: rust (windows-2025 and 2022), supply-chain,
   relay-linux, fuzz-smoke, ui, build and installer-e2e. A red job: send Claude Code the job name and log.
3. **Release dry run:** Actions → Release → Run workflow → branch `release/v0.3`, "Dry run" ticked. The run's
   artifact `release-0.3.0` holds the installer, `SHA256SUMS`, SBOMs and `notes.md`; no release is made. Use
   that installer for item 5.
4. When CI is green and item 5 has no blockers: merge the pull request, then tag the merge commit:
   `git checkout main; git pull; git tag v0.3.0; git push origin v0.3.0`. The Release workflow builds a
   **draft**; an unsigned build needs the variable `OTX_ALLOW_UNSIGNED=true` (repository variables) until
   SignPath (item 2) is approved.
5. Review the draft (notes: `docs/v0.3/RELEASE_NOTES_DRAFT.md`, checksums, files) and publish it.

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
3. Put the **public** key (the `.key.pub` file's contents) into
   `apps/desktop/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`, or give it to Claude Code.
   Never paste the private key into a chat.
4. For the beta channel, see [updates/README.md](../../updates/README.md).

Until then the release workflow skips `latest.json` with a warning, and Settings → Updates shows
Not available (nothing is contacted).

