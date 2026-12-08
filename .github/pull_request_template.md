## What and why

<!-- One topic per pull request. Link the issue if there is one. -->

## How it was tested

<!-- Gate commands run, Benchmark Lab results, screenshots for UI changes. -->

## Safety checklist

- [ ] No injection, no access to another process's memory or threads, no game-file edits, no kernel drivers.
- [ ] Nothing turns off Defender, the firewall, UAC, Memory Integrity / HVCI, VBS, Secure Boot, TPM or Windows Update.
- [ ] Anti-cheat and security software is never touched.
- [ ] Every system change goes through the Core allow-list and the change journal, with a tested revert.
- [ ] Tests that change the system are `#[ignore]` and refuse to run without `OTX_ALLOW_SYSTEM_CHANGES=1`.
- [ ] No promised FPS or ping gains; unverified behaviour is labelled Experimental.
- [ ] New tweaks have a complete Tweak Card and `docs/TWEAKS.md` is regenerated.
- [ ] New network requests are listed in Settings → Privacy and docs/PRIVACY.md; no telemetry.
- [ ] UI text goes through translation files (`node tools/i18n/extract.mjs --check` passes).
- [ ] No secrets, tokens or personal data in code, tests or screenshots.
- [ ] CHANGELOG updated under *Unreleased* if users will notice.
