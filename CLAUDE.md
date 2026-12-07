# OTX.GNG — working rules for Claude Code

Free GPL-3.0 Windows game booster, built and performed by Thinuda. Current job: **v0.3.0** on branch
`release/v0.3`. Spec: `docs/v0.3/MASTER_PROMPT.md`. Progress: `docs/v0.3/PROGRESS.md` (continue at the first
unchecked item). Decisions: `docs/v0.3/DECISIONS.md`. Human-only tasks: `docs/v0.3/NEEDS_YOU.md`.
VM-only checks: `docs/v0.3/MANUAL_CHECKS.md`. **Never launch the app build on this PC** (it rewrites the autostart
entry on start) unless Thinuda OKs it (NEEDS_YOU #9).
UI rules (Step 3): only `Glass variant="shell"` (sidebar, top bar) and `thick` (dialogs) blur the backdrop; panels
never do. Full-window scrims are `.otx-scrim` (dark, no blur). Orbitron only for display headings and HUD numbers.
Components live in `src/design-system` (see `?gallery` in `npm run dev`); colours come from `styles/tokens.css`.
Text (Step 16): never hard-code UI text; use `tr("ui.<file>.<key>")` with the file's `i18n/ui/<file>` import, or run
`node ../../tools/i18n/extract.mjs` in apps/desktop (see docs/TRANSLATING.md). New network requests go in
`src/lib/privacy.ts` and docs/PRIVACY.md; optional automatic ones are off by default.

## Never (rule 3.1 — each needs a test, lint or documented manual check)
1. No access to another process's memory; never request PROCESS_VM_READ/WRITE/OPERATION, CREATE_THREAD,
   DUP_HANDLE or ALL_ACCESS. No injection, hooks, debugger attach.
2. Never modify/move/delete game, game-config, shader-cache, launcher or anti-cheat files (read-only detection OK).
3. No kernel drivers, ours or anyone's (no WinRing0, PawnIO, WinDivert, InpOut).
4. Never block/throttle/delay the active game's or anti-cheat's network traffic.
5. Never touch anti-cheat processes/services/drivers/files (no priority, affinity, efficiency, suspend, kill, rules).
6. No Realtime priority. Never suspend/end system or protected processes.
7. Never weaken Defender, Firewall, UAC, SmartScreen, VBS, HVCI, Secure Boot, TPM, Windows Update, mitigations,
   DEP, ASLR, CFG; no Defender exclusions.
8. No input simulation, keylogging, LL hooks, screen capture of the game. Hotkeys via RegisterHotKey only.
9. Never hide: no packers/obfuscation, correct version info on every binary.
10. Never start user programs as SYSTEM; the Core never runs code/paths/commands/registry locations from IPC.
11. Never write IFEO, AppInit_DLLs, AppCertDLLs or other code-loading locations.
12. No telemetry; every optional network request is listed in PRIVACY.md with a Settings toggle.
13. Never promise FPS gains; show measured numbers; say "Within noise" when there is no difference.
14. Every change: plain explanation first, journal entry with exact undo data BEFORE the change, dry run, verified undo.

## Allowed with conditions (3.2)
- Process handles only via `ProcessAccess`, minimal rights: set-info ops → SET_INFORMATION | QUERY_LIMITED;
  trim background WS → SET_QUOTA | QUERY_LIMITED; end task → TERMINATE (user-chosen, never protected/anti-cheat).
  Anti-cheat processes: no handle at all. Open → apply → close. Access denied → "Protected by anti-cheat — skipped".
- Game priority Above Normal by default (High only if the profile asks). Never lower a game's priority.
- Monitoring = system-wide queries only (NtQuerySystemInformation, PDH, ETW, WMI).
- Per-user settings go to the interactive user's hive or are applied from the user-level app.
- BCD: PC Checkup repairs only (delete a known-harmful value); BitLocker → guidance; restore point first.

## This PC is Thinuda's gaming PC (2.6)
No real system changes here: no tweaks, service install/uninstall, firewall/QoS rules, registry writes outside the
repo, reboots — unless Thinuda asks in chat. Use dry run, the fake system layer, CI runners, Sandbox or a VM.
System-changing tests must refuse to run unless `OTX_ALLOW_SYSTEM_CHANGES=1` (CI sets it; local runs don't).
Read-only measurements are fine.

## Stop and ask Thinuda only for (2.9)
Tags/releases/repo settings/SignPath/winget submissions · secrets or private keys · real system changes on this PC
· expensive product decisions the spec does not settle. Otherwise decide, log in DECISIONS.md, continue.

## Quality gate (run before every commit)
Toolchain: `rust-toolchain.toml` pins 1.99.0; on this PC run with `$env:RUSTUP_TOOLCHAIN="stable"` (never download a toolchain).
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cd apps/desktop; npm run typecheck; npm run lint; npm test; node ../../tools/i18n/extract.mjs --check; npm run build
node tools/ci/check-markers.mjs   # from the repo root: no todo!/unimplemented!/TODO(release)/console.log
node tools/ci/check-links.mjs     # relative Markdown links
node tools/ci/third-party-notices.mjs --check   # regenerate without --check after dependency changes
cd apps/desktop; npm run test:e2e   # UI pages + gallery, axe, keyboard, page switch (Edge, mocked backend)
```

## Git
Branch `release/v0.3`. Small Conventional Commits (`feat(core): …`, `fix(ui): …`, `test: …`, `docs: …`), ending with
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never rewrite pushed history, never commit secrets,
never push tags or publish releases. Write multi-line commit messages to a file and use `git commit -F` (PowerShell
mangles quotes in here-strings).

## Key paths
- Core service: `crates/otx-core/src` (server, security, journal, session, boost, ram, shaper, traffic, capture)
- IPC types: `crates/otx-protocol/src/lib.rs` → generated TS in `apps/desktop/src/backend/generated` (`npm run gen:types`)
- Tweaks: `crates/otx-tweaks` (engine, win, `data/manifests.json`, `data/cards.json` = Tweak Cards; regenerate
  docs/TWEAKS.md with `OTX_BLESS=1 cargo test -p otx-tweaks`)
- System layer: `crates/otx-core/src/platform.rs` (`Platform` trait, `Windows`, `fake::FakePlatform`); journal v2 in
  `journal.rs`; lifecycle in `lifecycle.rs`; process handles ONLY via `crates/otx-monitor/src/access.rs`
- Shared data: `data/*.json` (processes, protected, anticheat, games, services_pausable, updaters) + `data/schemas`
  (checked by `apps/desktop/src/backend/data.test.ts`)
- App shell (Rust): `apps/desktop/src-tauri/src`; UI: `apps/desktop/src` (pages, shell, design-system, styles, store)
- Installer hooks: `apps/desktop/src-tauri/windows/hooks.nsh`; CI: `.github/workflows`
- Data folder (installed): `%ProgramData%\OTX.GNG` (journal.json, logs); user data `%LOCALAPPDATA%\OTX.GNG`

## Gotchas
- System-changing tests check `platform::system_changes_allowed()` (env `OTX_ALLOW_SYSTEM_CHANGES=1`).
- `cargo test -p otx-protocol` regenerates the TS bindings.
- `cd` into a path then running a command in Bash may be reviewed without the cd; prefer absolute paths.
- Browser preview: launch config `otx-ui` (port 1420). First-run wizard: set `firstRunDone` in localStorage `otx-gng.settings`.
- Tauri build: `cd apps/desktop; npm run tauri build` (builds the Core sidecar first).
