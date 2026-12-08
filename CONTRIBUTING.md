# Contributing to OTX.GNG

Thanks for helping. OTX.GNG is GPL-3.0-or-later; by contributing you agree your work is released
under the same licence. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Ground rules

- **Only what works.** No invented gains, no "+FPS" or "-ping" promises. Every optimization needs a
  plausible mechanism, an evidence label and a way to measure it in Benchmark Lab.
- **Never touch the game.** No injection, no access to another process's memory, no game-file
  edits, no kernel drivers, never Realtime priority.
- **Never weaken security.** No tweak may turn off Defender, the firewall, UAC, Memory Integrity /
  HVCI, VBS, Secure Boot, TPM or Windows Update. Anti-cheat and security software is never touched.
- **Allow-list.** The Core accepts only typed requests (`crates/otx-protocol`). A new capability is
  a new enum variant with validated fields — never a path, command line or registry path from the UI.
- **Reversible.** Every change is journaled *before* it is applied and has a tested revert.
- **Honest labels.** Unverified Windows behaviour is marked **Experimental**; missing features say
  **Not available** and why.
- **No telemetry.** New network requests must be listed in Settings → Privacy
  (`apps/desktop/src/lib/privacy.ts`) and in [docs/PRIVACY.md](docs/PRIVACY.md).

## Adding a tweak (Tweak Card required)

A tweak is data, not code:

1. Add the change itself to `crates/otx-tweaks/data/manifests.json` (registry values, power settings,
   …; only allowed targets — the tests reject forbidden ones).
2. Add its **Tweak Card** to `crates/otx-tweaks/data/cards.json` with the same `id`: problem,
   mechanism (exact keys or APIs and a Microsoft docs link), helps when / does not help when, risk,
   side effects, evidence and sources, success metric with a test plan, scope, restart needed,
   preconditions and status. A tweak without a complete card fails the tests.
3. Regenerate [docs/TWEAKS.md](docs/TWEAKS.md):
   `$env:OTX_BLESS="1"; cargo test -p otx-tweaks` (then unset it).
4. The tests apply, verify and revert every manifest on a fake system. Nothing is applied to your PC.

Proposing a tweak without code? Use the **Tweak proposal** issue template.

## Build and test

Requirements: Rust (see `rust-toolchain.toml`), Node.js 22, the WebView2 runtime.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cd apps/desktop
npm ci
npx tsc --noEmit; npx eslint . --max-warnings 0; npx vitest run
node ../../tools/i18n/extract.mjs --check
npm run build
npx playwright test
cd ../..; node tools/ci/check-markers.mjs
```

**Tests that change the system** (`#[ignore]`, the installer round trip) refuse to run unless
`OTX_ALLOW_SYSTEM_CHANGES=1` is set. CI sets it on disposable runners; don't set it on your own PC —
use Windows Sandbox (`tools/sandbox/otx-installer.wsb`) or a VM.

## Translations

UI strings live in `apps/desktop/src/i18n/ui/<locale>/<namespace>.json`. See
[docs/TRANSLATING.md](docs/TRANSLATING.md). New UI text goes through `tr("ui.<ns>.<key>")`; the
extractor check fails on hard-coded sentences.

## Pull requests

- One topic per pull request, [Conventional Commits](https://www.conventionalcommits.org/) messages.
- Fill in the safety checklist in the pull-request template.
- Update the docs a user would read (USER_GUIDE, CHANGELOG under *Unreleased*).
- Security issues: please don't open a public issue; see [docs/SECURITY.md](docs/SECURITY.md).
