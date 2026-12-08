# OTX.GNG security design

**OTX.GNG — Built and performed by Thinuda.** Report vulnerabilities privately through GitHub's
"Report a vulnerability" (Security tab), not in public issues.

## Threat model

| Asset | Threat | Main defence |
|---|---|---|
| SYSTEM privileges held by the Core service | A local unprivileged program uses the Core to run code or change arbitrary settings (local privilege escalation) | Strict typed allow-list; no command, path or registry-path parameters exist in the protocol |
| The pipe name | Another program creates `\\.\pipe\otx-gng-core-v1` first, or adds an instance, to impersonate the Core | Core creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE`; users lack `FILE_CREATE_PIPE_INSTANCE` in the DACL; release UI verifies the server process is the installed `otx-core.exe` |
| The Core's data directory (journal, logs) | A user plants or edits files to make the watchdog "revert" something harmful | `%ProgramData%\OTX.GNG` gets a protected DACL: SYSTEM and Administrators full, Users read-only. Journal entries can only describe typed revert operations |
| Game accounts | Anti-cheat bans | No injection, no memory access, no game-file edits, no kernel drivers (see ANTICHEAT_NOTES.md) |
| User privacy | Data leaving the PC | No telemetry backend; no listening network ports; system facts never leave the PC |
| Updates | Malicious update | Releases built by CI from tagged sources, published by hand; the in-app updater installs only installers whose minisign signature matches the key built into the app and carries the announced version |

## The pipe protocol

- Transport: named pipe, byte mode, frames of `u32 LE length + JSON`, at most 1 MiB. Remote
  clients are rejected (`PIPE_REJECT_REMOTE_CLIENTS`). A length above the limit closes the
  connection before any allocation.
- DACL (SDDL): `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12008b;;;IU)`. Interactive users get
  read + `FILE_WRITE_DATA` only, deliberately not `FILE_APPEND_DATA`, which on pipes means
  "create another instance".
- **Authentication comes from the kernel, not the client.** On connect, the Core calls
  `GetNamedPipeClientProcessId`, opens the process with `PROCESS_QUERY_LIMITED_INFORMATION`, and
  reads its image path (`QueryFullProcessImageNameW`), session (`ProcessIdToSessionId`) and user
  SID (token). In service mode the client must be `OTX.GNG.exe` / `otx-gng.exe` in the Core's own
  directory (Program Files, admin-write-only) and must not be in session 0. Then the client must
  send `hello` with the right protocol version within 5 seconds.
- **Why there is no shared-secret "session token" file.** The Step 0 plan proposed an HMAC over a
  per-user key file. On review it adds nothing: any malware running as the same user can read a
  file that user can read, and the kernel already tells us exactly who the client is. A per-connection
  session id is still issued for logging. This is a deliberate, documented change from the plan.
- **Allow-list.** Requests are a closed Rust enum (`otx_protocol::Request`, protocol 2 with
  `deny_unknown_fields`). Anything else fails to deserialize and is answered `NOT_ALLOWED`. No
  request carries a command line, a file path to execute or a registry path. The groups:
  - read-only: `hello`, `ping`, `getStatus`, `getSystemInfo`, `listChanges`, `listTweaks`,
    `getTraffic`, `getCoreMetrics`, `getLogTail` (redacted, bounded), `getCheckupFacts`, `listStartup`;
  - processes: `setProcessPriority` (no Realtime variant exists), `setEfficiencyMode`, `endProcess`
    (PID + creation time; protected list, signer checks and session-0 refusal in the Core);
  - tweaks and repairs: `setTweak` and `checkupRepair` by **id only** — the values live in
    manifests compiled into the Core;
  - memory and services: `cleanMemory` (method enums, plain exe names), `setStartup`,
    `setServiceDelayed`, `setKeepUntouched` (anti-cheat and security items refused);
  - network: `setDns` (IP literals only), `applyShaper` (exe names; games, launchers, voice chat,
    essential and protected processes refused), `restoreInternet`, `preferAdapter`,
    `clearAdapterPreference`;
  - sessions and capture: `startSession`, `endSession`, `startCapture`, `stopCapture`,
    `peekCapture`, `endPeek` (a peek never takes over another owner's capture);
  - journal: `revertChange`, `revertAll`.
- **Rate limits.** Token buckets per connection for read-only, changing and capture requests.
- **Residual risk (accepted):** any program already running as the signed-in user can drive the
  Core's allow-list — for example by starting the genuine OTX.GNG and injecting into it or scripting
  it. The image check only stops other programs from connecting directly. What limits this is the
  allow-list itself: no request runs code, takes a path or a command line; every change is reversible,
  journaled and visible in "What OTX.GNG changed"; and process actions are limited to what that user
  could do anyway (same session, same user, no higher integrity — D-v3-32). Release builds ignore
  `WEBVIEW2_*` environment settings such as a remote-debugging port. None of this grants code
  execution as SYSTEM.

## Development mode

`otx-core console --dev` accepts any process in an interactive session and logs a warning. It is
for working from the source tree only and is never used by the installer. Debug builds of the UI
skip the server-identity check for the same reason; release builds always enforce it.

## Safe Mode and dry run

- `OTX_SAFE_MODE=1` (or `--safe-mode` in console mode) disables every privileged module. The
  Core still answers status and read-only queries.
- `--dry-run` makes the Core log what it would change without changing anything.

## Watchdog

Every privileged change is written to `journal.json` **before** it is applied, together with the
typed operation that undoes it (write-ahead). The file is replaced atomically. When the Core starts
(after a crash, a forced close or a reboot), it reverts all temporary changes newest-first; failed
reverts stay in the journal for retry and are logged. A corrupt journal is moved aside, never
silently discarded. The service is configured to restart after a crash (5 s, then 30 s).

## Uninstall

The NSIS uninstaller (`apps/desktop/src-tauri/windows/hooks.nsh`) stops the service, runs
`otx-core revert-all` (every tweak and temporary change; repairs and user choices only if you
answer Yes), then `otx-core cleanup`, which removes every firewall rule in the `OTX.GNG` group and
every `OTX.GNG limit …` QoS policy even if the journal was lost, and removes the service. During an
update it only stops the service, so your changes and data survive. The CI job `installer-e2e`
checks that nothing is left behind.

## OTX Relay

Relay control frames (ping, health, probe) carry the client ID, a nonce and a timestamp and are
authenticated with HMAC-SHA256 (a 128-bit tag) under the client's token; replies are authenticated too. Replays
outside a 60-second window, or not newer than the last accepted request from that client, are dropped. The probe sends only ICMP echoes, at most
10 per request (the app asks for 4), to public addresses (private, reserved and multicast ranges are refused), one probe per token
at a time and 32 per relay. See [RELAY_HOSTING.md](RELAY_HOSTING.md).

## Signed community lists

`community/servers.v1.json` is accepted only with an Ed25519 signature from a key built into the
app, a version not lower than the highest seen (no rollback) and an unexpired date. Entries must be
public addresses or plain host names.

## Diagnostics and crash reports

The diagnostics ZIP is built in the UI, shown file by file before saving and never sent. User and
PC names, profile paths, account SIDs and secrets are always removed, public IPs by default. Crash
reports (off by default) are redacted text files on this PC only. See [PRIVACY.md](PRIVACY.md).

## Updates and releases

Releases are built by GitHub Actions from tagged sources only, with SBOMs, `SHA256SUMS` and a
build provenance attestation, and are published by hand from a draft. Code signing goes through
SignPath Foundation once approved ([CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md)). The in-app
updater (Settings → Updates, `tauri-plugin-updater`) checks only when asked or, if turned on, at most
once a day. It installs an update only if the installer's minisign signature matches the public key built
into the app and the signature carries the announced version (`requireSignedVersion`), so an older
signed release can't be passed off as a newer one. The update channels are fixed in the app (the
webview has no updater permission and can't change them), installing is refused while a game runs or
a boost is active (checked before and after the download), and the installer runs in passive mode with `/UPDATE`, which keeps every change
and all data. A build without a public key reports updates as Not available and contacts nothing;
updates are then manual.

## Supply chain

CI runs cargo-deny (advisories, licences, bans, sources), cargo-audit and `npm audit` for
production dependencies; every GitHub Action is pinned to a commit SHA; lockfiles are committed and
builds use `--locked`; the Rust toolchain is pinned; Dependabot proposes weekly grouped updates.
