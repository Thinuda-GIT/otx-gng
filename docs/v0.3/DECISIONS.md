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
