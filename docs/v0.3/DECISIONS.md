# OTX.GNG v0.3.0 — decisions

Format: date · decision · why · alternatives considered.

## 2026-12-06 — D-v3-01: Keep v0.2 window/tray memory numbers as the "Before" baseline
- **Why:** launching the installed app on the development PC could trigger automatic actions (auto Game Mode,
  RAM routine), which rule 2.6 forbids. The v0.2 numbers were taken on the same PC with the same method.
- **Alternatives:** launch with automation disabled (would require changing the user's settings); measure in CI
  only (no WebView2 GPU process on a headless runner, so numbers would not be comparable).

## 2026-12-06 — D-v3-02: rustfmt with `max_width = 140`
- **Why:** the codebase was written with long single lines and never formatted. A 140-column limit keeps diffs
  readable while fixing F1 with far less churn than the default 100.
- **Alternatives:** default 100 (≈2× more reformatted lines, harder review of the first commit).

## 2026-12-06 — D-v3-03: Which v0.2.0 changes count as "session" scope
- **Decision:** every v0.2.0 entry with `temporary: true` migrates to `session` (Game Mode steps, Usage Monitor
  priority and efficiency changes, RAM Cleaner memory priorities, Traffic Shaper rules); `temporary: false`
  migrates to `persistent` (tweaks, DNS, Multi Internet metrics). Session changes are now also undone at sign-out,
  shutdown, service stop and resume-without-a-session (Step 1.5), not only at the next Core start.
- **Why:** v0.2.0 already undid them at every reboot; the spec's lifecycle rules make that explicit and cover Fast
  Startup, where the Core never restarts. One visible difference: a Traffic Shaper rule set by hand is removed
  after the PC sleeps when no game session is active. The Network page should say so (Step 11).
- **Alternatives:** a separate "manual" scope for shaper rules (not in the spec's four scopes; revisit in Step 11
  if it proves annoying).

## 2026-12-06 — D-v3-04: Privileges the Core keeps
- **Decision:** keep SeChangeNotify, SeProfileSingleProcess (memory lists), SeIncreaseQuota (file cache trim) and
  SeSystemProfile (kernel ETW); remove everything else at start-up.
- **Why:** these are the only privileges the code enables or needs. Restore points, firewall, QoS, registry,
  services and DNS rely on SYSTEM's group memberships and ACLs, not on token privileges. If a CI or manual test
  shows a feature failing after the drop, add that privilege back here with its reason.
