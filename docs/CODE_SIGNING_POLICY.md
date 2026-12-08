# Code signing policy

OTX.GNG — Built and performed by Thinuda.

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

> **Status:** the signing pipeline is ready, and OTX.GNG has applied (or is about to apply) to the SignPath
> Foundation. Until the application is approved, releases are **not** code-signed: each release
> says so, and you can check every file against the `SHA256SUMS` attached to it.

## What is signed

Only files built from this repository's source by GitHub Actions, in this order:

1. `otx-gng.exe` (the app) and `otx-core.exe` (the Core service), built by the release workflow
   (`.github/workflows/release.yml`) from a tagged commit;
2. the NSIS installer bundled from those signed files;
3. the updater signature (`.sig`, Tauri's own minisign key), made last, over the final signed installer.

Nothing built on a personal computer is ever signed. Every binary carries the product name
"OTX.GNG" and the release version. The certificate names **SignPath Foundation** as the publisher.

## Team roles

OTX.GNG is maintained by one person, who holds every role:

| Role | Who | What they do |
|---|---|---|
| Author | Thinuda | Writes and merges code; all changes go through pull requests and CI |
| Reviewer | Thinuda | Reviews every change before it is merged into `main` |
| Approver | Thinuda | Approves each signing request by hand on SignPath, after checking the release run |

Multi-factor authentication is required for the maintainer's GitHub and SignPath accounts.
Contributors' code is reviewed before merging; no one else can start or approve a signing request.

## What OTX.GNG does to your system

OTX.GNG changes Windows settings only after explaining each change and asking (or when you turned
on an automation yourself); every change is journaled and can be undone, and uninstalling undoes
every OTX.GNG tweak. It never touches games, anti-cheat software, other processes' memory or
Windows security features. See the [user guide](USER_GUIDE.md) and the
[anti-cheat notes](ANTICHEAT_NOTES.md).

## Privacy

OTX.GNG has no telemetry and no account. Every network request it can make is listed in the
[privacy policy](PRIVACY.md).

## Reporting a problem

Report a suspicious or wrongly signed file as described in [SECURITY.md](SECURITY.md).
