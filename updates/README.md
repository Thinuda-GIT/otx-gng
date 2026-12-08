# Update manifests

OTX.GNG's in-app updater (Settings → Updates) reads one small JSON manifest per channel:

| Channel | Manifest |
| --- | --- |
| Stable | `latest.json` attached to the newest published (non-pre) GitHub release |
| Beta | `updates/beta.json` in this folder, on `main` |

The release workflow writes `latest.json` for every release. To offer a release on the beta
channel, copy that release's `latest.json` here as `beta.json` and commit it. Point it at the
newest release, beta or stable, so beta users also get stable releases.

The manifest isn't trusted on its own: the app installs an update only when the installer's
minisign signature matches the public key built into the app and the signature carries the
announced version (`requireSignedVersion`). Until `beta.json` exists, checking the beta
channel reports that it couldn't check.
