# OTX.GNG v0.3.0 — Master Build Prompt for Claude Code

Prepared on 6 December 2026 for the OTX.GNG repository. Baseline: v0.2.0, commit `459e7f0`.

> **For Thinuda — how to use this file**
>
> 1. In your repo, create a branch called `release/v0.3` and save this file as `docs/v0.3/MASTER_PROMPT.md`.
> 2. Open Claude Code in the repo folder and paste the **kickoff message** below.
> 3. If the session runs out of context, or you come back later, paste the **resume message**.
> 4. Everything only you can do (keys, code signing, real-game testing, publishing) will be collected in `docs/v0.3/NEEDS_YOU.md`.
> 5. Claude Code is told not to make real system changes on your gaming PC. Real changes are tested on disposable GitHub runners or in a VM.
> 6. This is a big job and may take several Claude Code sessions. The progress file makes that safe: each new session picks up where the last one stopped.
>
> **Kickoff message**
>
> ```text
> Read docs/v0.3/MASTER_PROMPT.md from start to end before changing anything. It is the complete specification for OTX.GNG v0.3.0. Execute Steps 0 to 19 as one continuous job without waiting for me between steps. Keep CLAUDE.md and docs/v0.3/PROGRESS.md updated so you can resume after a context reset. Only stop for the cases in section 2.9.
> ```
>
> **Resume message**
>
> ```text
> Resume OTX.GNG v0.3.0: re-read CLAUDE.md, docs/v0.3/MASTER_PROMPT.md and docs/v0.3/PROGRESS.md, then continue from the first unchecked item.
> ```

---

## Contents

0. Your role and the goal
1. Inputs to read first
2. How you work
3. Non-negotiable rules (safety, anti-cheat, security, honesty)
4. Baseline map: v0.2.0 → v0.3.0
5. The Evidence Engine
6. Work plan: Steps 0 to 19
7. Testing and verification
8. Performance budgets
9. Release checklist
10. NEEDS_YOU: things only Thinuda can do
11. Out of scope for v0.3.0
- Appendix A: Tweak, repair and held-back catalogue
- Appendix B: Measurement and statistics definitions
- Appendix C: Anti-cheat starting list
- Appendix D: Facts verified while writing this prompt, with sources

---

## 0. Your role and the goal

You are the lead engineer for **OTX.GNG**, a free, open-source (GPL-3.0) game booster for Windows 10 and 11, built and performed by Thinuda. Version 0.2.0 works and has been tested on a real Windows 11 PC; `docs/CURRENT_FEATURES.md` describes it. Deliver **v0.3.0**:

- keep the identity, the branding and every safety promise of v0.2.0;
- keep every existing feature, and improve the ones this document names;
- add the new features below so OTX genuinely helps games run better, and tells the truth when it can't;
- refresh the interface ("Neon Glass 2.0");
- make OTX itself lighter;
- make the project release-ready on GitHub (installer, auto-updater, signing pipeline, CI, documentation).

**Product principle: only what works, proven on your PC, never touching the game.**

- OTX cannot add speed the hardware doesn't have. It removes waste (background load, wrong settings, misconfigurations), finds the real bottleneck and says so plainly.
- Every change is explained before it happens, journaled with exact undo data, reversible, and measured afterwards.
- OTX never interacts with game memory, game files or anti-cheat software (Part 3), so it never looks like a cheat.

**New in v0.3.0 at a glance**

1. Evidence Engine: a Tweak Card for every tweak, "Test this on my PC" A/B tests, personal results, and the "Only what works" preset.
2. PC Checkup: finds real problems (wrong refresh rate, monitor plugged into the motherboard, RAM below rated speed, game on the integrated GPU, harmful leftovers from "FPS packs", anti-cheat readiness) with safe repairs.
3. Sessions: a match report after every game, including stutter forensics.
4. Bottleneck Analyzer: tells the player what is actually limiting the game.
5. Boost 2.0: pressure-aware memory handling, power-throttling opt-out for the game, the Windows 11 power-mode API, service pausing, close-on-boost, Wi-Fi game mode.
6. Sensors without drivers: GPU temperature, fan, power and clocks; CPU clocks and throttling.
7. Library 2.0: eight more launchers, game art, Profiles 2.0, launching through each launcher.
8. Network 2.0: Bufferbloat Wizard, Wi-Fi Doctor, background download control, game-server monitor, network names, Traffic Shaper safeguards, "Would a relay help?".
9. Benchmark Lab 2.0: proper statistics, 0.1% lows, stutter counts, interleaved runs.
10. Mini HUD: an optional, external, non-injected overlay.
11. Neon Glass 2.0 interface and a lighter app.
12. Signed community lists, a hardened relay, the auto-updater, a code-signing pipeline, CI and supply-chain checks, and complete documentation.

**v0.3.0 is done when all of these are true:**

1. Every v0.2.0 feature works or is improved, proven by the feature map in `AUDIT.md` and by tests.
2. Every feature in this document is complete (code, tests, error handling, dry run, undo, UI states, documentation) or visibly labelled *Not available — reason*. Nothing is half-built.
3. CI is green on `windows-2025` and `windows-2022`; there are zero clippy warnings and no failing tests.
4. The performance budgets in Part 8 are met and recorded.
5. Independent security and anti-cheat reviews (section 2.10) pass.
6. The release workflow produces a **draft** release candidate (installer, checksums, SBOMs, provenance), and `NEEDS_YOU.md` lists the remaining human steps.

---

## 1. Inputs to read first

- `docs/CURRENT_FEATURES.md` — the v0.2.0 baseline. Every bullet must be mapped to code and tests in `AUDIT.md`.
- `README.md`, `PROGRESS.md`, `docs/USER_GUIDE.md`, `docs/SECURITY.md`, `docs/ANTICHEAT_NOTES.md`, `docs/PRIVACY.md`, `docs/RELAY_HOSTING.md`.
- The whole codebase: the Tauri app (React + TypeScript), the OTX.GNG Core service (Rust, runs as SYSTEM), installer scripts, OTX Relay, CI workflows and tests.

If a listed file is missing, or the code differs from this description, record it in `AUDIT.md` and adapt. The code is the truth about today; this document is the target.

---

## 2. How you work

**2.1 One continuous job.** Steps 0–19 in Part 6 are an order of work, not phases that need approval. Track them in your todo list and keep going. Use subagents for independent work such as reviews, but integrate and verify their output yourself.

**2.2 Memory across context resets.** Keep these files current:

- `CLAUDE.md` (repo root, at most 150 lines): the hard rules of Part 3 in short form, the quality-gate commands, key paths, and a pointer to the current step.
- `docs/v0.3/PROGRESS.md`: a checklist of every step and sub-item (`[ ]` not started, `[~]` in progress, `[x]` done) with commit hashes and short notes. Update it after each completed item.
- `docs/v0.3/DECISIONS.md`: a dated entry for each non-trivial decision (what, why, alternatives considered).
- `docs/v0.3/NEEDS_YOU.md`: items only Thinuda can do, each with exact instructions.

**2.3 Git.** Work on `release/v0.3`. Make small commits with Conventional Commit messages (`feat(core): …`, `fix(ui): …`, `test: …`, `docs: …`). Run the quality gate before each commit. Never rewrite pushed history. Never commit secrets, private keys, tokens or `.env` files. Never push tags or publish releases.

**2.4 Quality gate for every commit.** Find the repo's real scripts in Step 0 and record the exact commands in `CLAUDE.md`. At minimum: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`, the frontend type check, lint, unit tests, and a production frontend build.

**2.5 Verify — never guess.** Every Windows API, registry path or value, service name, power GUID, ETW provider or event, WMI class, launcher file format and launch URI must be checked against official documentation (Microsoft Learn or the vendor) or confirmed on a disposable test machine. Put the source URL in a code comment next to the constant. If you cannot verify something, the feature is *Experimental* or *Held back* — never *Documented*. Appendix D lists facts already checked in December 2026; re-check anything that depends on a Windows or tool version.

**2.6 Protect this computer.** This development PC is Thinuda's own gaming PC. Do **not** make real system changes on it — no tweaks, no service install or uninstall, no firewall or QoS rules, no registry writes outside the repo, no reboots — unless Thinuda asks for it in chat. Use dry run, the fake system layer (Step 1), the disposable GitHub Actions runners, or Windows Sandbox or a VM. Any test that changes the system must refuse to run unless `OTX_ALLOW_SYSTEM_CHANGES=1` is set; CI sets it, local runs don't. Read-only measurements (for example the memory use of the OTX window) are fine.

**2.7 No half-built features.** A feature ships only with its implementation, tests, error handling, dry-run support, journal and undo (if it changes anything), loading, empty and error states, and documentation. Otherwise it is hidden or labelled *Not available — reason*. Add a CI check that fails on `todo!()`, `unimplemented!()`, `TODO(release)` markers and stray `console.log` calls in release code paths.

**2.8 Never remove a feature.** If v0.2.0 behaviour has to change, keep the capability, note the change in `CHANGELOG.md`, and migrate settings, profiles and the journal automatically.

**2.9 When to stop and ask Thinuda.** Only for:

- a) an irreversible or public action: pushing tags, publishing a release, changing repository settings, submitting to SignPath, winget or Microsoft;
- b) anything that needs a secret or a private key;
- c) any real system change on this PC (2.6);
- d) a product decision this document does not settle and that would be expensive to undo.

For everything else, decide, record the decision in `DECISIONS.md` and continue. While waiting for an answer, keep working on other items.

**2.10 Independent reviews.** At the end of Steps 1, 8, 11, 17 and 19, have a subagent that did not write the code review the diff against Part 3 (security, anti-cheat, honesty) and against the step's "Done when" criteria. Fix every finding before moving on, and log the review in `PROGRESS.md`.

---

## 3. Non-negotiable rules

### 3.1 OTX.GNG never does these

Copy this list into `CLAUDE.md`. Each item needs a test, a lint or a documented manual check.

1. Never reads or writes another process's memory. Never opens **any** process with `PROCESS_VM_READ`, `PROCESS_VM_WRITE`, `PROCESS_VM_OPERATION`, `PROCESS_CREATE_THREAD`, `PROCESS_DUP_HANDLE` or `PROCESS_ALL_ACCESS`. Never injects DLLs, hooks APIs, attaches a debugger or loads anything into another process.
2. Never modifies, moves, deletes or replaces game files, game config files, shader caches, launcher files or anti-cheat files. Reading them for detection is fine. (The Unreal Engine config tuner stays held back for this reason.)
3. Never installs, bundles or loads a kernel driver — its own or anyone else's (no WinRing0, PawnIO, WinDivert, InpOut or similar). Vulnerable or abusable drivers are blocked by anti-cheats and by Microsoft's vulnerable driver blocklist; FACEIT, for example, blocks PawnIO.
4. Never blocks, throttles, delays or reorders the active game's own network traffic or any anti-cheat traffic — that is what a lag switch does. Traffic tools act only on other apps.
5. Never changes anything about anti-cheat processes, services, drivers or files: no priority, affinity or efficiency changes, no suspend, close or kill, no firewall rules.
6. Never uses Realtime priority. Never suspends or ends system or protected processes.
7. Never turns off or weakens Microsoft Defender, Windows Firewall, UAC, SmartScreen, VBS, Memory Integrity (HVCI), Secure Boot, the TPM, Windows Update, CPU vulnerability mitigations, DEP, ASLR or CFG. Never adds Defender exclusions.
8. Never simulates input, records keystrokes, installs low-level keyboard or mouse hooks (`WH_KEYBOARD_LL`, `WH_MOUSE_LL`), reads the game's screen pixels or captures the game's image. Global hotkeys use `RegisterHotKey` only.
9. Never hides itself: no obfuscation, no packers such as UPX, no hidden processes, windows or services, no disguised names. Every binary carries correct version information and, once available, a code signature.
10. Never starts user programs as SYSTEM. Games and links are opened by the user-level app process. The Core never runs code, commands, paths or registry locations supplied over IPC.
11. Never writes to Image File Execution Options, `AppInit_DLLs`, `AppCertDLLs` or any other code-loading registry location.
12. Never sends telemetry. Every optional network feature is listed in `PRIVACY.md` and can be turned off in Settings.
13. Never promises FPS gains (no "+60% FPS"). Numbers shown to users are measured and labelled; when there is no real difference, OTX says "Within noise".
14. Never changes anything without (a) a plain-language explanation first, (b) a journal entry written before the change with exact undo data, (c) dry-run support and (d) verified undo.

### 3.2 Allowed, with conditions

- **Process handles — minimal rights per operation**, all through one `ProcessAccess` wrapper:
  - priority, I/O priority, memory priority, power-throttling settings, CPU affinity → `PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION`;
  - trimming a **background** app's working set → `PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION` (never the game, never anything in 3.3);
  - End task or a forced close the user explicitly chose → `PROCESS_TERMINATE` (never protected or anti-cheat processes; for a game only after the user confirms);
  - anti-cheat processes → no handle at all.

  Open, apply, close immediately; never hold handles or poll with them. If access is denied (anti-cheat protection), record "Protected by anti-cheat — skipped (this is normal)" and do not retry or escalate.
- **Game priority:** Above Normal by default; High only when the user's profile asks for it, with a note. Never lower a game's priority.
- **Monitoring:** system-wide queries only (`NtQuerySystemInformation`, PDH, ETW, WMI) — no per-process handles for reading metrics. Keep v0.2.0's approach.
- **Passive ETW tracing** (frame presentation, network, disk, process start and stop, DPC/ISR) is fine.
- **The external Mini HUD window** — only under the rules of Step 13.
- **Firewall and QoS rules** for apps other than the game — always in the OTX rule group so they can be removed cleanly.
- **Per-user settings (HKCU):** write to the interactive user's hive (`HKEY_USERS\<SID>`) or apply them from the user-level app process — never to SYSTEM's own HKCU. Settings that need a broadcast (for example `SystemParametersInfo` for mouse settings) must be applied inside the user's session. Check how v0.2.0 does this and keep it consistent.
- **Boot configuration (BCD):** PC Checkup repairs only, and only to delete a known-harmful value. If BitLocker protects the OS drive, show guidance instead of fixing automatically. Always create a restore point first and flag the reboot.

### 3.3 Never-touch list (`data/protected.json`)

Match by full image path plus signer, never by name alone.

- **Windows critical:** System, smss, csrss, wininit, winlogon, services, lsass, core svchost groups, dwm, fontdrvhost, audiodg, sihost, ctfmon, explorer (never efficiency mode), and others you identify during the audit.
- **Security:** MsMpEng, NisSrv, SecurityHealthService, smartscreen, and third-party antivirus and EDR products identified by signer.
- **Anti-cheat:** everything in `data/anticheat.json` (Appendix C).
- **The active game** and its launcher while the game runs.
- **Voice and chat** (Discord, TeamSpeak, Mumble, Steam voice); **streaming and recording** (OBS Studio, Streamlabs, NVIDIA App/ShadowPlay, AMD Software capture, Xbox Game Bar); **peripheral and input software** (Razer Synapse, Logitech G HUB, Corsair iCUE, SteelSeries GG, controller tools); **audio tools** (Voicemeeter, vendor audio services); **accessibility tools** (Narrator, NVDA, JAWS).
- **OTX.GNG itself** and the user's "keep untouched" allow-list.

### 3.4 Anti-cheat compatibility layer

- `data/anticheat.json`: for each product, its process, service and driver names, publisher or signer, games, notes, source URLs and a `kernel_level` flag.
- Detection per game (read-only): from the database by launcher ID, plus the presence of known anti-cheat files in the install folder.
- **Strict policy** for games with kernel-level anti-cheat: the Mini HUD stays off unless the user enables it for that game after reading a notice; CPU affinity changes are off; everything else follows 3.1 and 3.2.
- Enforcement in code: every `OpenProcess` goes through `ProcessAccess`; a lint or CI grep fails the build on any direct `OpenProcess` call elsewhere; a unit test proves the forbidden rights in rule 3.1.1 can never be requested.
- `docs/ANTICHEAT_NOTES.md`: exactly what OTX does and never does; that no tool can guarantee zero risk and players should follow each game's rules; the Secure Boot and TPM requirements of current games (Appendix D); how to report a problem.

### 3.5 Core service security (it runs as SYSTEM, so it is a high-value target)

Verify each item in Step 1 and add tests where possible.

- Per-machine install under Program Files (Tauri NSIS `installMode: "perMachine"`); quoted service path; program files and folders not writable by standard users; `%ProgramData%\OTX.GNG` readable and writable only by SYSTEM and Administrators (the UI gets what it needs through the Core — check that v0.2.0 doesn't read this folder directly before tightening it).
- Named pipe: explicit security descriptor; `PIPE_REJECT_REMOTE_CLIENTS`; keep the existing check that only the installed OTX.GNG app can connect. If that check uses code signatures, it must work for unsigned development builds (as a development-only feature) and for signed release builds, without weakening release builds.
- IPC v2: a versioned handshake; strictly typed messages (`serde` with `deny_unknown_fields`), size limits and rate limits. Operations are an allow-list of typed commands (tweak IDs, profile IDs, enum values) validated against Core-side data. No free-form registry paths, file paths, command lines or service names from the client.
- Drop privileges at start-up: remove (`SE_PRIVILEGE_REMOVED`) every privilege the Core doesn't use — at minimum `SeDebugPrivilege`. Document the privileges kept and why (for example, memory-list commands need `SeProfileSingleProcessPrivilege`). Add a test that `SeDebugPrivilege` is absent.
- Prefer Windows APIs over command-line tools. If a tool is unavoidable (`netsh`, `powercfg`, `bcdedit`, `fsutil`), call it with an absolute System32 path and fixed arguments only.
- Updates are verified (the Tauri updater signature, plus Authenticode once signing exists).
- Logs rotate, contain no secrets, and redact user names in exported diagnostics.
- Fuzz the IPC decoder with `cargo-fuzz`; run a short fuzz smoke test in CI.
- Update the threat model in `docs/SECURITY.md`.

### 3.6 Honesty rules for every screen and document

- Keep the status labels **Works / Experimental / Not available**, the risk labels **Safe / Moderate / Advanced** and the evidence labels **Documented / Community-reported / Experimental**. Add the personal evidence labels from Part 5: **Helped on this PC / No measurable difference on this PC / Worse on this PC**. Tooltips explain every label.
- Say when OTX can't help, for example: "Your game is GPU-limited (GPU 98%). Windows tweaks won't add much. Lower the resolution scale or use DLSS, FSR or XeSS."
- Say what each network setting actually affects: DNS speeds up the start of connections, not in-game ping; Nagle's algorithm only affects TCP, and most online games use UDP; DSCP priority only helps if the router honours it, and most home routers don't.
- Memory: explain that Windows uses spare RAM as a cache. Never call standby memory "wasted".

---

## 4. Baseline map: v0.2.0 → v0.3.0

| v0.2.0 area | v0.3.0 plan |
|---|---|
| Architecture: Tauri 2 app, Core service (SYSTEM), private pipe, change journal, NSIS installer, OTX Relay, tray mode (about 5 MB) | Keep all. Journal v2, IPC v2 and hardening (Step 1); a lighter app and Core (Step 2); installer, updater, signing and CI (Step 17). |
| Safety rules, restore point, Dry run | Keep, and apply them to every new feature. Handle "System Protection is off" and Windows' restore-point frequency limit honestly (Step 1). |
| Liquid Glass gaming UI, branding, sidebar, command palette, notifications, glass quality, accessibility options, first-run wizard, English | Neon Glass 2.0 (Step 3). The wizard adds a quick Checkup and the preset choice (Step 4). Full string extraction (Step 16). |
| Home: one-click Boost, auto-revert, PC Health Score, active game HUD, quick toggles, "What OTX changed", recent activity | Command Center and Boost 2.0 (Step 4); live bottleneck (Step 6); last-session card (Step 5). Every existing item stays. |
| PC Boost: 20 tweaks (15 switchable, 5 greyed with reasons), presets, Dry run; RAM Cleaner; DNS Optimizer | Tweak Cards and the Evidence Engine (Part 5); new tweaks; the "Only what works" preset; a pressure-aware RAM Cleaner; an honest DNS label; new Startup and Background apps & services tabs (Step 8). |
| Usage Monitor: live charts, per-core load, apps by executable, "What is this process?", "Why is my game slow?", hog flags, per-app actions; temperatures Not available | Keep. The Bottleneck Analyzer upgrades "Why is my game slow?" (Step 6). Sensors without drivers (Step 9). |
| Library: Steam, Epic, Riot, installed programs; anti-cheat; per-game profiles; Play | Eight more launchers, game art, Profiles 2.0, launching through each launcher (Step 10). |
| Network Analyzer: per-app traffic, purpose labels, connections, quality test with bufferbloat, diagnosis; country and owner names Not available | Bufferbloat Wizard, Wi-Fi Doctor, background download control, game-server monitor, network names from DB-IP (Step 11). |
| Traffic Shaper: Block, Priority, Upload limit (Experimental), Download limit (Not available), Focus mode | Safeguards so rules never touch the game or anti-cheat; an honest DSCP label. Download limit stays Not available (it needs a driver — rule 3.1.3). |
| Connections (Route Lab) | Keep. Add the "Would a relay help?" estimate (Steps 11 and 15). Routing through a relay stays Not available. |
| Multi Internet | Keep. Dual-path stays Not available. |
| Community Servers: add your own relay, hosting guide; signed lists Not available | Signed lists implemented; the relay is hardened and gets a safe probe endpoint (Step 15). |
| Benchmark Lab | Benchmark Lab 2.0 with per-tweak A/B tests and statistics (Step 12). |
| General Settings | New sections (Step 16); auto-update configured (Step 17). |
| Known gaps 1–10 | **1** Relay routing: stays Not available (needs a driver). **2** Download limits: stay Not available (driver); per-source controls added (Step 11). **3** Temperatures, clocks, fans: GPU sensors and CPU clocks and throttling without drivers; CPU temperature through an optional bridge (Step 9). **4** Network names: done (Step 11). **5** Signed lists: done (Step 15). **6** Auto-updater: done once Thinuda creates the key (Step 17). **7** Code signing: pipeline ready; Thinuda applies to SignPath (Step 17, Part 10). **8** Windows 10: CI on `windows-2022` plus a manual VM test script (Steps 17 and 19). **9** Translations: full extraction and a pseudo-locale; English ships (Step 16). **10** Window memory: at most 150 MB (Step 2). |
| Tests: 123 Rust + 51 UI | All keep passing. Never delete a test without a replacement that covers the same behaviour. |

---

## 5. The Evidence Engine — the core idea of v0.3.0

Careful optimizer makers follow a simple discipline: start from a real problem a player can notice, understand the mechanism, find the risks, define what success means, test it in a controlled way with repeated runs, then keep, change or reject it. OTX adopts this discipline twice: for every tweak it ships, and for each user's own PC.

### 5.1 Tweak Card — one per tweak or repair (the single source of truth)

Defined in Rust (or in a validated data file) and rendered in the UI. `docs/TWEAKS.md` is generated from the cards, and CI fails if it is out of date. Fields:

- `id`, name, one-sentence description, category;
- the problem it solves (what a player would notice);
- the mechanism: which Windows component or setting changes, the exact keys or APIs, and the documentation URL;
- when it helps (targeting: CPU-limited, laptop, Wi-Fi, Windows 11 only, GPU vendor…) and when it doesn't;
- risk level and known side effects (stability, power and heat, compatibility, anti-cheat);
- evidence level and sources;
- the success metric (FPS and smoothness, latency, storage or network) and the test plan;
- scope: `session`, `persistent`, `repair` or `user_choice`; restart needed: none, game, app or reboot;
- preconditions (Windows build, hardware), plus `detect`, `plan`, `apply`, `verify` and `revert`;
- status: Works, Experimental, Not available or Held back — with the reason.

### 5.2 Gate for switchable tweaks

A tweak may be switchable only if every field is filled, apply → verify → revert restores the exact previous state in tests (including "the value did not exist"), and its success metric is defined. Otherwise it is shown greyed as **Held back — reason**, in v0.2.0's existing greyed style.

### 5.3 "Test this on my PC"

Every switchable tweak links to a guided A/B test in Benchmark Lab (Step 12). Results are stored locally and shown on the card, for example: *Helped on this PC — 1% low +4.1% (5 vs 5 runs, p = 0.008), 12 Dec 2026*, or *No measurable difference*, or *Worse on this PC — reverted*. After a Windows feature update or a GPU driver change, results are marked *Re-test recommended*.

### 5.4 Presets

- **Default** — undo only what OTX changed (keep).
- **Only what works** (new; recommended in the first-run wizard) — Safe + Documented items whose targeting conditions match this PC, plus items proven on this PC.
- **High performance** — keep, with clear warnings about heat, power and side effects.
- **Custom** — keep.

---

## 6. Work plan: Steps 0 to 19 (do them in order)

Each step says what to build, the rules that apply, and when it counts as done. Tick items in `PROGRESS.md` as you go.

### Step 0 — Read, audit and measure (no behaviour changes)

1. Read everything in Part 1 and the whole codebase.
2. Confirm the baseline commit (`459e7f0` or later), run the full test suite and record the exact counts. If anything fails, record why before changing any code.
3. Write `docs/v0.3/AUDIT.md`:
   - an architecture map: processes, crates and modules, pages, IPC messages, data files, journal format, installer steps, CI;
   - a table mapping every bullet of `CURRENT_FEATURES.md` to code and tests;
   - findings (bugs, security, anti-cheat against Part 3, performance, UX, accessibility, documentation drift), each with a severity and the step that fixes it;
   - a dependency and licence inventory.
4. Measure the baseline, read-only, for every metric in Part 8. Write the method and the "Before" numbers into `docs/v0.3/PERF.md`. If v0.2.0 is already installed on this PC, measure it as installed. Don't install, upgrade or reconfigure anything; if a number can't be measured without changing the system, measure it in CI instead and note that.
5. Create `CLAUDE.md`, `docs/v0.3/PROGRESS.md` (every item of Steps 1–19), `DECISIONS.md` and `NEEDS_YOU.md`. Check that `.gitignore` covers keys, `.env` files and build output.

**Done when:** `AUDIT.md` covers 100% of `CURRENT_FEATURES.md`; the baseline numbers are recorded; `PROGRESS.md` lists everything.

### Step 1 — Foundations and hardening

1. **System layer.** Route every OS side effect (registry, services, power, firewall, QoS, process settings, WMI, PDH, ETW control, display settings, BCD, WLAN, scheduled tasks) through traits that have a real Windows implementation and an in-memory fake. Test all tweak logic against the fake.
2. **Tweak registry v2.** Convert every v0.2.0 tweak to a Tweak Card (Part 5) with `detect`, `plan`, `apply`, `verify` and `revert`. User-visible behaviour stays the same unless this document says otherwise.
3. **Journal v2.**
   - Written before every change, with the exact previous state, including "value absent".
   - Atomic writes (temporary file, flush, rename) with checksums.
   - A schema version and automatic migration from the v0.2.0 journal: after an upgrade, every v0.2.0 change must still be revertable.
   - Scopes: `session`, `persistent`, `repair`, `user_choice`.
   - Crash recovery when the Core starts.
   - Property tests that crash at random points (fault injection) and prove recovery restores the exact previous state.
4. **Change classes and uninstall policy.** Session changes and persistent tweaks are always reverted by "Revert everything" and by uninstall. Repairs (Windows defaults restored by PC Checkup) and user choices (such as disabled startup items) are kept by default; "Revert everything" and the uninstaller list them with checkboxes that default to "keep". A silent uninstall reverts tweaks and keeps repairs and choices. This keeps v0.2.0's promise that uninstalling undoes every OTX tweak; repairs and user choices are new in v0.3.0. Document this in the user guide and the changelog.
5. **Session lifecycle.** Session-scoped changes are reverted when the session ends, at user sign-out, at shutdown (handle `SERVICE_CONTROL_PRESHUTDOWN`), and whenever the Core starts or the PC resumes with no active session (this covers crashes, sleep, hibernation and Fast Startup). Test every path with the fake system layer.
6. **Core security** — every item in 3.5.
7. **IPC v2** — as in 3.5. On a version mismatch the UI shows "OTX needs to be repaired or restarted" with a repair action.
8. **`ProcessAccess` wrapper** — as in 3.2 and 3.4, with the forbidden-rights test and the CI grep.
9. **Data files in `data/`**, each with a JSON Schema, validation tests, and a `source` or `verified` note per entry:
   - `processes.json` — grow "What is this process?" from about 100 to about 200 common processes, with publisher and category; write your own descriptions;
   - `protected.json` (3.3), `anticheat.json` (3.4 and Appendix C), `games.json` (launcher IDs, anti-cheat, notes), `services_pausable.json`, `updaters.json`.
10. **Restore points.** If System Protection is off on the system drive, explain it and offer to turn it on (the user's choice). If Windows refuses because a restore point was created recently, say so, and explain that the OTX journal still protects every change.

**Done when:** every v0.2.0 feature runs on the new layers with no regression; the v0.2.0 → v0.3.0 journal migration test passes; every item in 3.5 has a test or a documented manual check; the Step 1 review (2.10) is done.

### Step 2 — Make OTX itself lighter

**Core**

| State | Sampling | Notes |
|---|---|---|
| Idle (no window, no game) | Event-driven process start and stop (ETW kernel process events) plus a light health check every 5 s | Per-app network ETW off |
| Window visible | Every 1 s | Usage Monitor visible: up to 2 Hz for its charts |
| Game session | Game metrics every 1 s; other processes every 2 s; frame-capture ETW on | UI updates at most once per second |

- One process snapshot per tick, shared by every consumer; reuse buffers; batch PDH queries.
- Start ETW sessions only when needed: per-app network tracing when a network page or a session needs it; frame capture during sessions, benchmarks or the Mini HUD.
- Sampling threads run at below-normal priority. Keep ETW consumer threads at normal priority, measure lost events and show them.
- Core self-metrics (CPU time, memory, lost ETW events, sample duration) on the Settings → Core service page.

**UI**

- Code-split every page; set and enforce a bundle-size budget.
- Canvas-based live charts (keep the current chart library if it meets the budgets; otherwise use uPlot); virtualized tables for processes and connections.
- One store with selectors; at most one render per data tick.
- When the window is hidden or minimized: stop subscriptions, timers and animations, and set the WebView2 memory usage target to low (through Tauri's access to the platform webview — check the API exists in the installed WebView2 runtime and guard it).
- During game sessions: UI updates at most once per second, animations off, glass Lite.
- Bundle fonts locally (no font CDN) and subset them.

**Done when:** the Part 8 budgets are met and `PERF.md` has an "After" column measured with the same method.

### Step 3 — Neon Glass 2.0: design system and shell

Keep the identity: Liquid Glass panels with light edges and the pointer-following shine, neon gradients, Orbitron, HUD corner brackets, the neon grid floor with scanlines and scan sweep, the HUD rings, the Reduce motion, Reduce transparency and accent-colour options, the command palette on Ctrl+K, the `OTX.GNG // SYS://PAGE // THINUDA` page headers, and all Thinuda branding (the "Thinuda presents" splash, "Built by Thinuda", the *Thinuda · Creator* player card, About, installer and tray tooltip). Make it more readable, more consistent and cheaper to render.

**Design rules**

- Orbitron for display headings and big HUD numbers only. Body and UI text use a highly legible sans-serif font (for example Inter, bundled locally under its open font licence). Live numbers use tabular figures so they don't jitter.
- Design tokens as CSS variables with a TypeScript export: background layers, glass levels, text levels, accent (keep green, cyan, violet, red and amber), semantic colours (success, warning, danger, info), a 4/8 px spacing scale, radii, glows, blur per glass quality, motion durations (120, 200 and 320 ms) and easing, and a z-index scale.
- Contrast meets WCAG 2.2 AA: 4.5:1 for normal text, 3:1 for large text and UI components. Check neon-on-glass combinations specifically.
- Motion has a purpose. Page transitions take at most 200 ms. Everything stops with Reduce motion, during a game, and when the window is hidden. No endless animation while a game runs.
- Glass quality Auto / Full / Lite / Off stays; Auto also follows Windows "Transparency effects", battery saver and weak GPUs.
- Minimum window 1024 × 640; works at 100–200% display scaling; truncated text always has a tooltip.
- Accessibility: complete keyboard navigation, visible focus rings, ARIA roles and labels, text summaries for charts, and support for `prefers-reduced-motion`, `prefers-contrast` and Windows high-contrast mode (`forced-colors`).
- Writing style: plain, short and honest; units on every number; no hype.

**Components** (build once, use everywhere): GlassPanel, StatTile (value, unit, change, sparkline), Ring/Gauge, StatusBadge, RiskBadge, EvidenceBadge, PersonalEvidenceBadge, TweakCard, a three-state Toggle (pending → applied → verified ✓), Stepper (Boost steps), DataTable (virtualized, sortable, filterable, keyboard-friendly), Chart, EmptyState, ErrorState (with Retry and "Copy diagnostics"), Skeleton, ConfirmDialog (lists exactly what will change), Toast, Drawer, Tabs, Tooltip with explanation text, and CommandPalette (keep).

**Shell**

- Sidebar groups (collapsible; keep the player card):
  - **PLAY:** Home, Library, Sessions (new)
  - **OPTIMIZE:** PC Checkup (new), PC Boost, Benchmark Lab
  - **MONITOR:** Usage Monitor, Network Analyzer
  - **NETWORK TOOLS:** Traffic Shaper, Connections (Route Lab), Multi Internet, Community Servers
  - **SYSTEM:** General Settings
- Top bar: status chips (Core connected, Dry run, game detected, Boost active with a timer), the notifications bell (keep), the command-palette button, and a "Revert everything" button that is always reachable (with confirmation).
- The splash shows only while the app loads; it never adds delay.

**Cool, but cheap**

- Boost ignition: the HUD rings fill step by step with step labels; the active state shows a slow pulse (paused in game).
- A telemetry rail of sparklines (CPU, GPU, RAM, disk, ping).
- Session reports styled like an esports match report.
- PC Checkup as a "system scan" with radial progress and finding cards.
- Game cards with art, an anti-cheat badge, last-session numbers and a Play button.

**Verification**

- A development-only component gallery route that shows every component in every state.
- Playwright with the Tauri IPC mocked (`@tauri-apps/api/mocks`): screenshot every page in loading, empty and data states, in Full and Lite glass, at 1024 × 640 and 1920 × 1080. Look at the screenshots yourself and fix layout, overflow and contrast problems.
- axe accessibility checks with no serious or critical issues.

**Done when:** every page uses the tokens and components, and the snapshot and accessibility tests pass.

### Step 4 — Home "Command Center" and Boost 2.0

**Home layout**

- Hero: the BOOST button with HUD rings and the game picker (detected games, library, "No game: general tune-up"). States: Ready → Boosting (live steps) → Active (timer, number of changes, live mini-stats) → Reverting → Ready. A DRY RUN badge shows when dry run is on.
- PC readiness: the PC Health Score (keep) with the top three PC Checkup findings, each with a one-click fix or a "How to" link.
- The telemetry rail: CPU, GPU, RAM, disk, ping.
- A last-session card (Step 5): average FPS, 1% low, stutters, and what slowed the game down.
- Keep: the active game card with its live HUD, the quick toggles (Focus mode, Automatic RAM cleanups), "What OTX changed" (grouped by scope, undo one, Revert everything) and recent activity. New quick toggles: Mini HUD (when enabled in Settings) and Wi-Fi game mode (when on Wi-Fi).

**Boost 2.0 pipeline.** Every step is journaled, supports dry run, shows its measured result and explains anything it skipped. A failing step rolls back only itself; the other steps continue.

1. **Snapshot** — a journal checkpoint.
2. **Pre-flight** — detect the selected game's anti-cheat and choose the policy (3.4); check the power source; warn if another booster is running.
3. **Prioritize the game** — Above Normal (High only if the profile says so); opt the game out of power throttling (the documented `SetProcessInformation` with `ProcessPowerThrottling`); I/O and memory priority from the profile. If access is denied: "Protected by anti-cheat — skipped (this is normal)".
4. **Calm background apps** — efficiency mode (EcoQoS plus low priority) and low memory priority for non-essential apps; never anything in 3.3. Show how many apps were calmed, and background CPU before and after.
5. **Pause services and updaters** the user opted into (session scope; Step 8).
6. **Network** — Focus mode if enabled (other apps only); Wi-Fi game mode if on Wi-Fi and enabled.
7. **Power** — on Windows 11, set the power mode to Best performance through the documented power-mode API; on Windows 10, or on request, the High or Ultimate Performance plan. On battery, follow the user's setting.
8. **Memory** — act only if memory is genuinely under pressure (Step 8 rules); otherwise show "Skipped — memory is healthy (Windows' cache is helping you)".
9. **Start the session recorder and the watchdog.**
10. **Summary** — what changed, what was skipped and why, and the measured differences.

Keep auto-revert: a game boost reverts when the game closes; a no-game boost reverts when the user ends it or closes OTX. Add the session lifecycle paths from Step 1. Keep "Start Game Mode automatically" (automatic Boost when a game is detected), now using the detection from Step 5. When the memory step does run a cleanup, keep showing the measured MB freed.

**First-run wizard:** keep the welcome, your PC, safety and your choices pages; add a quick PC Checkup with the top findings, the preset choice ("Only what works" recommended), and privacy choices for the optional network features.

**Done when:** Boost works in dry run and in real mode in the CI end-to-end test; every pipeline step has unit tests; the "access denied" path is tested; every Home state is covered by screenshots.

### Step 5 — Game detection 2.0 and Sessions

**Detection** — combine these signals; no handles to game processes:

- a library match (the executable is under a known install folder) — the strongest signal;
- frame presentation: a process presenting frames (ETW) at a game-like rate for a few seconds while it is in the foreground and fullscreen or borderless (use `SHQueryUserNotificationState` and the window bounds compared with the monitor bounds);
- a deny list of known non-games (browsers, video players, launchers, OBS, Discord…) to avoid false positives;
- the user can mark "This is a game" or "Not a game", and OTX remembers.

**Session recorder** (per game run, using system-wide data only):

- frame times for the game's process only (the existing DXGI capture);
- CPU (game, total, per core), GPU utilization on the game's adapter, VRAM use against its budget, RAM, commit charge, hard faults, disk reads, writes and latency;
- ping, jitter and loss to the game server when its address is known from per-app network data. Use ICMP echo only and never send packets to the game server's ports. If the server doesn't answer, measure the first ISP hop instead and say so;
- a timeline of background events: processes above CPU, disk or network thresholds, Windows Update and Defender scan activity, service starts, OTX's own actions;
- GPU temperature and clocks, CPU performance and limit (Step 9).

**Storage:** SQLite (WAL mode) per user in `%LOCALAPPDATA%\OTX.GNG\sessions.db`; keep 100 sessions or 200 MB by default (configurable); export a session as JSON, CSV or a self-contained HTML report. Sessions are recorded while OTX is running (window or tray); say so in the UI.

**Sessions page (new)**

- A match-report summary: average FPS, 1% low, 0.1% low (only with enough frames — Appendix B), stutter count, a frame-time chart with stutter markers, CPU and GPU charts, ping.
- "What happened": stutters correlated with background events, reported only when the data supports it (the correlation rule in Appendix B) — for example "11 of 14 stutters started within 1 s of heavy disk reads by OneDrive (likely related)".
- The bottleneck verdict (Step 6), what OTX changed during the session, and suggestions that link to the matching fix or test.
- Compare two sessions of the same game, with the warning: "One session each — not a controlled test. Use Benchmark Lab for proof."

**Done when:** with the test game (Part 7), the CI end-to-end test produces a report whose average FPS is within ±3% of the test game's cap; deliberate hitches are counted as stutters; a synthetic background disk load is correctly correlated.

### Step 6 — Bottleneck Analyzer

Rules run over a window (the last 30 s live, or a whole session). Use the GPU the game actually renders on (match per-process GPU engine counters by adapter LUID).

| Verdict | Rule (every threshold documented in the UI) | What OTX tells the player |
|---|---|---|
| Capped | Frame times cluster within ±3% of the refresh interval or the user's cap, and GPU < 90% | Running at your FPS cap or V-Sync — not a bottleneck. |
| GPU-limited | GPU ≥ 95% (median) and not capped | Windows tweaks won't add much. Lower the resolution scale, use DLSS, FSR or XeSS, lower shadows and effects. |
| CPU-limited | GPU < 85%, and the busiest logical core ≥ 90% or the game near CPU saturation | Background load, power mode and CPU throttling matter here; show the background CPU share and any throttling. |
| RAM pressure | Available RAM < 10%, or a high hard-fault rate during stutters | Close memory-heavy apps; consider more RAM. |
| VRAM full | Dedicated VRAM use ≥ 95% of the budget | Lower texture quality. |
| Throttling | CPU performance limit < 90% under load, or GPU temperature at the driver's warning threshold | Heat or power limits: check cooling, keep a laptop on a hard surface, check the power mode. |
| Storage hitches | Stutters line up with high disk read latency or queue length on the game's drive | Game on a hard drive? Move it to an SSD. |
| Network | Jitter or loss rises together with uploads by other apps | Bufferbloat — open the Bufferbloat Wizard. |
| No clear limit | GPU between 85% and 95% with no saturated core, or several signals of similar weight | The PC is fairly balanced; in-game settings help most. Show the numbers. |
| Unknown | Not enough data | Say so, and say which data is missing. |

Show a confidence level (High, Medium or Low, based on how complete the data is), the evidence numbers, next steps, and a "How we decided" section. This analyzer replaces "Why is my game slow?" in Usage Monitor and on the active game card, and is used in session reports.

**Done when:** each verdict has unit tests with synthetic traces, including missing-data cases.

### Step 7 — PC Checkup (new page)

A read-only scan: quick (under 10 s) or deep (under 60 s, with the optional latency check). Each finding shows a status (OK, Can improve, Problem, Unknown), the measured value, why it matters, a fix (one-click and journaled, or guided steps) and a source link. Results feed the PC Health Score and Home without double counting. "Fix all safe items" applies only Safe + Documented fixes, after showing the list.

**A. Power and performance** — power plan or mode (Power saver = Problem); laptop on battery; CPU throttling under load; Game Mode on; HAGS state (info); Optimizations for windowed games on Windows 11 (suggest turning it on). Modern Standby systems use power modes, not plans.

**B. Display**

- Refresh rate below the highest available at the current resolution. Fix: switch with `ChangeDisplaySettingsEx` after confirmation, with a 15-second "Keep these settings?" countdown that reverts automatically, like Windows does.
- Monitor plugged into the motherboard while a discrete GPU exists — desktops only (check the chassis type); guidance.
- Game rendered on the integrated GPU of a hybrid laptop (from session data). Fix: the per-game GPU preference.

**C. Memory**

- RAM possibly below its rated speed: compare the configured speed in `Win32_PhysicalMemory` with the reported speed and the part number. Phrase it as "worth checking XMP/EXPO in the BIOS", with a guide. It is never certain and never automatic.
- A single memory module in a desktop (info).
- Page file disabled = Problem. Repair: a system-managed page file (reboot).

**D. Storage** — game installed on a hard drive (suggest moving it with the launcher's own move feature); low free space (under 10% or 15 GB = Can improve; under 5% = Problem); TRIM disabled (repair); drive health from the Windows storage APIs where available; temporary file size (cleanup with a preview list, and permanent deletion only after confirmation — never game folders, shader caches, browser data, Downloads or the Recycle Bin).

**E. Drivers and software** — GPU driver older than 6 months (link to the vendor's own tool; OTX never downloads or installs drivers); network driver age (info); other optimizers running (they may fight over the same settings); overlays running (info; suggest a benchmark); heavy startup apps (link to the Startup tab).

**F. Leftovers from other "FPS packs"** — every repair is opt-in, journaled, explained, and reboot-flagged where needed:

- TCP receive window auto-tuning disabled → restore `normal`;
- `useplatformclock` forced in BCD → delete the value (under the BCD conditions in 3.2);
- Windows Update service disabled → restore the Windows default start type (verify the default for the installed version);
- page file disabled; Power saver active; DNS servers that don't respond → automatic DNS;
- information only, no automatic change: Defender turned off by policy (link to Windows Security), hosts-file entries that block Microsoft update domains, all network adapter offloads disabled.

**G. Security and anti-cheat readiness** (read-only) — Secure Boot on (UEFI), TPM 2.0 present and ready, VBS and Memory Integrity running, Kernel DMA Protection or IOMMU where reportable, Windows version. Explain which games need what, with sources (Appendix D): Battlefield 6 requires Secure Boot; Black Ops 7 and FACEIT require Secure Boot and TPM 2.0; Riot's Vanguard Pre-Check needs Windows 11 25H2 or later, Secure Boot, TPM 2.0, VBS with HVCI, and IOMMU. Never change firmware or security settings; link to official guides. Say plainly that some guides suggest turning off Memory Integrity for a little FPS, and that OTX never does this because it lowers security and some anti-cheats require it.

**H. Network quick checks** — Wi-Fi or Ethernet, Wi-Fi band and signal, the last bufferbloat grade, Delivery Optimization uploading to other PCs, background uploaders.

**I. Optional deep check: latency (Experimental)** — a 60-second passive kernel ETW trace of DPC and ISR execution time that lists the drivers with the longest times. It changes nothing, explains the results in plain language, and explains how to compare with LatencyMon.

**Done when:** every check has unit tests with mocked data sources; the wording is reviewed against 3.6; repairs round-trip; a full scan on a CI runner completes without errors (many "Unknown" results on a VM are fine).

### Step 8 — PC Boost 2.0

**8.1 System Tweaks tab** — all v0.2.0 tweaks as Tweak Cards (Appendix A) plus the new items listed there. Each card shows the Part 5 fields, the labels and "Test this on my PC". Presets as in 5.4.

**8.2 RAM Cleaner — pressure-aware and honest**

- Keep the live memory gauge (used, free, total, status), the manual **Clean** button, the cleaning methods, the "Keep your essential apps untouched" allow-list and the cleaning history.
- Status from measured data, checked in this order: **Critical** if available memory < 5% or commit charge ≥ 95% of the commit limit; otherwise **Under pressure** (v0.2.0's "Needs cleaning") if available < 10% or commit ≥ 90%; otherwise **Healthy**. Show hard faults per second as supporting data.
- A manual Clean always does what the user asked; if memory is Healthy, first explain that Windows' cache is helping and cleaning may make things slower for a while, then let the user continue.
- Smart mode (the default) acts only when memory is Under pressure or Critical: lower the memory priority of background apps, trim background working sets, flush the modified list. Purge the standby list only when Critical — the low-priority standby list first, the full list only if memory is still Critical. While a game runs, never trim the game or anything in 3.3, and never purge the standby list unless Critical.
- The routine options stay: "when a game starts" now means "when a game starts and memory is under pressure"; "every N hours" is off by default and shows a warning.
- Explain the trade-off: after a cleanup, Windows may have to read cached data from disk again.
- Show measured results for every cleanup.

**8.3 DNS Optimizer** — keep everything; add the honest label "Faster lookups when connections start. It does not change in-game ping."

**8.4 Startup tab (new)**

- List: Run and RunOnce keys (per user and all users, including the 32-bit views), Startup folders, third-party scheduled tasks with sign-in triggers, third-party services set to start automatically (view only, with an optional delayed start), and packaged-app startup tasks (view only; link to Settings → Apps → Startup).
- Disable and enable through the same mechanism Task Manager uses (the `StartupApproved` keys), so Task Manager shows the same state. Verify the value format on a test VM before writing. Scheduled tasks go through the Task Scheduler API.
- Show the signer and the "What is this?" information. Show an impact estimate only when OTX measured the item's CPU and disk use after sign-in; otherwise show "unknown".
- Class `user_choice` (the uninstall policy from Step 1).

**8.5 Background apps and services tab (new)**

- Which apps Boost will calm, with categories and user overrides.
- **Close during play** — opt-in per app; a graceful close (ask the app's windows to close, wait, and never kill unless the user chose "force" for that app); an optional relaunch after the session.
- **Pause during play** for services — a curated list only (`services_pausable.json`: the Windows Search indexer and known third-party updater services, identified by service name and signer — verify each one). Never Microsoft core, security, networking, audio, input, Xbox or anti-cheat services. Restore the exact state and start type when the session ends. Off by default; evidence Community-reported.

**Done when:** every new item has a complete Tweak Card, tests and documentation; the RAM Cleaner never acts on healthy memory in tests; startup enable and disable round-trip; the Step 8 review (2.10) is done.

### Step 9 — Sensors without drivers

- **GPU:** `D3DKMTQueryAdapterInfo` with the adapter performance data, capabilities and node performance data queries gives temperature (tenths of °C), fan RPM, power (tenths of a percent), memory clock and engine clocks, plus the driver's maximum and warning temperatures. Show values only when the driver reports them; otherwise show "Not reported by your GPU driver". Optionally load NVIDIA's `nvml.dll` from the installed driver, only if D3DKMT lacks data. Never install vendor DLLs.
- **CPU:** PDH "Processor Information" counters. List the exact counter names on a machine with `typeperf -q "Processor Information"`; use the processor performance counter with the base frequency for the effective clock, and the performance-limit counters for throttling; per core where available.
- **CPU temperature:** it cannot be read reliably without a kernel driver, so OTX ships none (rule 3.1.3). Add an optional **Sensor bridge** (off by default, read-only) that reads LibreHardwareMonitor or HWiNFO data only if the user already runs them and has enabled their sharing interface (verify each interface and its current licence terms). Show the source label, and warn that some sensor tools install drivers that certain anti-cheats block — for example, FACEIT blocks PawnIO.
- Usage Monitor's "Temperatures / clocks / fans: Not available" becomes: GPU temperature, fan, power and clocks; CPU clocks and throttling; CPU temperature through the optional bridge.

**Done when:** structure parsing has unit tests; missing data is handled gracefully; on this PC the read-only values look plausible next to Task Manager (a manual check you may run, since it only reads).

### Step 10 — Library 2.0

- **Launchers** (read-only): Steam, Epic Games and Riot (keep); add GOG Galaxy, EA app, Ubisoft Connect, Battle.net, Xbox/Microsoft Store games, Rockstar Games Launcher, Amazon Games and itch.io; plus "Add a game manually". Verify each launcher's current storage format before parsing; a broken parser fails quietly for that launcher only. Never write to launcher files. Test with synthetic fixture files committed to the repo — never files copied from this PC.
- **Game art:** local launcher caches first (verify the current layouts); online art download is optional and off by default (privacy); otherwise a generated placeholder (a gradient plus the game's initials).
- **Anti-cheat badge** from `anticheat.json` plus install-folder detection.
- **Profiles 2.0:** keep the existing fields (CPU priority, CPU cores, I/O priority, GPU preference, clean RAM on launch, background apps to calm, disable fullscreen optimizations, network profile, tweak preset). "Clean RAM on launch" now follows the RAM Cleaner's pressure rules by default, with an "always" choice that explains the trade-off. Add Boost policy (auto or strict), Mini HUD allowed, session recording, apps to close, services to pause, Focus template, Wi-Fi game mode, power mode and notes. Templates: Competitive (latency), Story (smooth), Laptop on battery (efficient). Import and export as JSON, schema-validated and re-checked against Part 3 on import.
- **Play:** launch through the launcher's own mechanism (for example `steam://rungameid/<id>`; verify each launcher's current URI or command line), from the user-level app process. Apply the profile when the game process is detected. Launch an executable directly only for manually added games, because launcher-managed games and their anti-cheat expect to be started by the launcher.

**Done when:** every parser has fixture tests; launch methods are documented with sources; profile apply and revert pass end to end.

### Step 11 — Network 2.0

1. **Honest labels** everywhere (3.6).
2. **Bufferbloat Wizard:**
   1. wired or Wi-Fi;
   2. idle, download and upload latency (the existing test), graded by the added latency under load: A+ under 5 ms, A under 30 ms, B under 60 ms, C under 200 ms, D under 400 ms, F 400 ms or more (show the scale in the UI);
   3. if the grade is poor, a router guide: open the router's admin page, turn on SQM, Smart QoS, fq_codel or CAKE if offered, set the limits at about 90% of the measured speeds, then adjust in small steps;
   4. re-test and compare.

   On the PC side, list the top uploaders during the test and offer Focus mode or upload limits for them. Never claim OTX fixes router bufferbloat by itself.
3. **Wi-Fi Doctor:** band, channel, signal (dBm), link speed and PHY type through the WLAN API; networks on the same channel; advice (5 or 6 GHz, move closer to the router, use Ethernet).
4. **Wi-Fi game mode (Experimental, session scope):** query and save the current values, then turn off background scanning and turn on media streaming mode with the documented `WlanSetInterface` opcodes. Restore the saved values when the session ends and during crash recovery. Microsoft doesn't document whether these settings persist, so test and record the behaviour, and measure ping jitter with and without it through the Evidence Engine.
5. **Background downloads and uploads:** show which apps use bandwidth during a session. Delivery Optimization settings: no uploads to other PCs, and background download limits (documented settings; prefer the mechanism the Settings app uses, and if a policy value is used, warn that Settings will show "Some settings are managed by your organization"). "Pause during play" for chosen apps means a temporary firewall block that is removed when the session ends — never for the game, its launcher, voice apps or anti-cheat.
6. **Game-server monitor** — as in Step 5; shown on the active game card, in the Mini HUD and in session reports.
7. **Traffic Shaper safeguards:** rules can never target the active game, its launcher while the game runs, anti-cheat processes or the user's essential apps. A rule that targets a game is suspended while that game runs. Explain why in the UI. DSCP Priority keeps its honest label.
8. **Route Lab:** keep everything (game, region and server picker, live quality, traceroute, path MTU, the "where is the delay" diagnosis); add "Would a relay help?" — compare the direct ping to the game region with the ping to the user's relay plus the relay's own ping to the target (Step 15). Show the estimate with caveats. Routing stays Not available.
9. **Network names:** DB-IP Lite (country and ASN, MMDB format, monthly updates, CC BY 4.0). Download it on request from Settings with the size shown, or bundle it if the installer stays reasonable (measure, decide, and record the decision in `DECISIONS.md`). Validate the MMDB metadata; refresh monthly with consent. Show the attribution "IP Geolocation by DB-IP" with a link wherever the data appears, and in About. Use a maintained MMDB reader crate.
10. **Multi Internet and Reset Windows network settings:** keep — every connection measured separately, "Prefer an adapter" (interface metric, undoable) and automatic failover. The reset keeps its strong confirmation.

**Done when:** parsers, grading and safeguards have tests; the labels are reviewed; the Step 11 review (2.10) is done.

### Step 12 — Benchmark Lab 2.0

- **Modes:** Baseline vs Boosted (keep); per-tweak A/B (started from a Tweak Card); session compare (started from Sessions).
- **Guided protocol:**
  - choose the game and a repeatable scene (a built-in benchmark, a replay, a practice range or a fixed route);
  - a checklist: same settings, same scene, same FPS cap and V-Sync, plugged in, other apps closed;
  - one warm-up run that doesn't count;
  - 5 runs per side by default (at least 4 for a verdict); 60 s per run;
  - interleaved order (A B B A A B B A A B) when the change can be toggled live; blocked order (all A, then all B) when it needs a restart, with instructions;
  - a countdown and a global hotkey to start and stop each run without stealing focus.
- **Metrics per run** (Appendix B): average FPS, 1% and 0.1% lows, P99 frame time, stutter count, frame-time standard deviation; ping, jitter and loss for network tweaks.
- **Statistics and verdict** (Appendix B): the exact two-sided Mann–Whitney U test, effect size and noise band; verdicts Better, Worse or No measurable difference. Explain that 3 runs per side can never reach significance.
- **Run quality flags:** mark a run as "affected" if throttling, a background CPU spike above a threshold, or a change of power source happened during it, and offer to repeat it.
- **Results** feed the Tweak Cards (5.3). Export as HTML, JSON or CSV with system information (no personal data).

**Done when:** the statistics module matches reference values (computed offline with a standard statistics package and committed as fixtures); simulation tests return "No measurable difference" in at least 95% of no-effect runs and "Better" for a clear effect; the CI end-to-end test with the test game passes.

### Step 13 — Mini HUD (optional external overlay)

- A small native window owned by OTX (Win32 with Direct2D or GDI — not a second WebView, to keep it light): topmost, click-through and never activated (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`).
- Shows FPS, 1% low, frame time, CPU %, GPU %, GPU temperature and ping; updates at most twice a second; corner position and style (Minimal or Neon) can be chosen.
- Never injects, hooks, reads game memory or captures the game's image. It is visible over windowed and borderless games; explain that exclusive fullscreen hides it.
- Off by default and allowed per game. For strict anti-cheat games it stays off unless the user enables it for that game after a notice. A hotkey toggles it.
- Never takes focus or changes the game window's z-order.

**Done when:** an automated test proves the foreground window doesn't change when the HUD appears or updates; the HUD costs at most 10 MB and 0.5% of one core.

### Step 14 — Game-time etiquette

- Before any toast, popup or window: check `SHQueryUserNotificationState` (busy, full-screen Direct3D, presentation mode, quiet time) and the session state, and queue non-critical messages until the session ends. Critical messages (for example "Boost was reverted after an error") use a quiet tray notification that never takes focus.
- Never call `SetForegroundWindow`, `BringWindowToTop` or anything similar while a game is in the foreground (the user clicking the tray icon is fine).
- Hotkeys: only those the user enabled; default combinations unlikely to clash with games; detect registration failures and show them; `RegisterHotKey` only (rule 3.1.8).
- Tray menu: Boost / End boost, Mini HUD, Revert everything, Open, Quit (Quit asks to end an active boost first).

**Done when:** tests cover each notification state, and the manual test script includes a fullscreen-game check.

### Step 15 — Community servers and OTX Relay

- **Signed lists:** `community/servers.v1.json` plus a detached Ed25519 signature. The public key is embedded in the app. Verify the signature, the schema, `valid_until`, and a version number that only goes up (reject rollbacks). Fetch over HTTPS from the official repository; cache; fall back to a bundled list. Add a tool, `tools/sign-list`, that reads the key from a file or an environment variable and never commits it. Contents: public DNS resolvers (operator and privacy-policy URL) and community relays (added through reviewed pull requests with the operator's contact and region).
- **OTX Relay:** token authentication on every endpoint; rate limiting; never an open proxy; minimal logs; a health and version endpoint; and a new probe endpoint for "Would a relay help?" — ICMP echo only, to a target the client names, at most 1 request per second per token and 10 probes per request, no ports or payloads, private and reserved address ranges refused. If the target doesn't answer ICMP, the estimate is shown as unavailable. Update the Docker image and `RELAY_HOSTING.md` with security notes.

**Done when:** tests cover valid, tampered, expired, rolled-back and wrong-key lists, and relay authentication, rate limits and refused targets.

### Step 16 — Settings, privacy, translations, accessibility and diagnostics

- **New settings:** presets and evidence; session recording and retention; Mini HUD; Sensor bridge; network names database; game art download; notification etiquette; hotkeys; the Core service page with self-metrics.
- **Privacy:** still no telemetry. `PRIVACY.md` and Settings → Privacy list every network request OTX can make (update check, DB-IP download, community list fetch, optional game art, relay pings, DNS benchmark lookups, ICMP probes, and the existing opt-in crash reports) with its toggle. Optional requests stay off by default.
- **Keep every existing setting:** launch on startup, minimise to tray, start Game Mode automatically, alert on start, notifications, the global restart and restore-everything shortcuts, measurement accuracy, the Realtime explanation, appearance, hardware monitoring, redirection method, Reset Windows network settings, Core service status, backups, Revert everything, and About ("Free forever", GPL-3.0).
- **Translations:** move every UI string, including page text, into the translation files; add a pseudo-locale (accented and about 30% longer) to catch hard-coded text and overflow; CI fails on missing keys. English ships; add a guide for translators.
- **Accessibility:** as in Step 3, checked on every page.
- **Diagnostics export:** a ZIP with the app and Core versions, Windows build, a hardware summary, recent logs, the journal state, settings without tokens, and the last PC Checkup. Replace user names and profile paths, and remove public IP addresses by default. The user sees the contents before saving.
- **Backups:** export and import settings (keep) plus profiles and evidence results.

**Done when:** a pseudo-locale run shows no untranslated text, and redaction has unit tests.

### Step 17 — Installer, updater, signing, CI/CD and supply chain

**Installer (NSIS through Tauri)**

- Per-machine; installs the app and the Core service (quoted path, restart-on-failure recovery, description).
- Upgrading from v0.2.0 keeps the journal, settings and profiles (tested).
- Uninstall asks the Core to revert under the Step 1 policy before removing the service; removes the OTX firewall and QoS rules, scheduled tasks and the service; asks whether to keep sessions and settings; leaves nothing else behind.
- After installation the app starts as the normal user, not elevated (verify this — an older Tauri version had a bug here).
- Optional: a Windows Sandbox configuration in `tools/sandbox/` that maps the built installer read-only, for manual testing on Pro, Enterprise and Education editions.

**Updater**

- `tauri-plugin-updater` with the public key in the config; `latest.json` attached to GitHub Releases; Windows install mode `passive`; stable and beta channels (the UI exists); checks only when enabled.
- After an update, the installer restarts the Core. If an update fails, the current version keeps working and the user sees how to reinstall.
- Thinuda creates the key pair (Part 10).

**Code signing with SignPath Foundation** (ready now, switched on when Thinuda's application is approved). The order matters:

1. build the binaries without bundling (`tauri build --no-bundle`, plus the Core);
2. sign the app, the Core and any other own binaries through SignPath;
3. bundle the NSIS installer from the signed binaries (`tauri bundle`);
4. sign the installer through SignPath;
5. create the updater signature (`tauri signer sign`) over the final signed installer — Authenticode changes the file, so the updater signature must come last;
6. upload.

All binaries carry the same product name ("OTX.GNG") and version metadata. Add `docs/CODE_SIGNING_POLICY.md`, linked from the README, with the wording SignPath requires (Appendix D), the team roles and the privacy-policy link. Until signing is configured, the workflow builds unsigned artifacts with a warning, and publishing unsigned builds requires an explicit maintainer input.

**CI (GitHub Actions)**

- Pull requests: a matrix of `windows-2025` (= `windows-latest`) and `windows-2022` — format, clippy, tests, frontend checks, build without bundling, `cargo-deny` (advisories, licences, bans, sources), `cargo-audit`, the package manager's audit for production dependencies (high and above), and a licence report.
- An end-to-end job on `windows-2025`: install the NSIS build silently, run the end-to-end harness with the test game, revert everything, uninstall, and assert nothing is left behind (registry, rules, services, tasks).
- A fuzz smoke job and a performance-budget job (Core idle CPU over 60 s).
- Pin every action to a commit SHA; least-privilege `permissions:`; never `pull_request_target` with a checkout of pull-request code; Dependabot or Renovate weekly with grouped updates.
- Lockfiles committed; builds with `--locked`; a pinned `rust-toolchain.toml`.

**Release workflow** (tag `v*`, or a manual dry run): build; sign (when configured); CycloneDX SBOMs for Rust and npm; `SHA256SUMS`; a build provenance attestation (`actions/attest-build-provenance`); `latest.json`; and a **draft** release with notes from `CHANGELOG.md`. Never publish automatically.

**Done when:** CI is green on both runners; a manual dry run of the release workflow produces every artifact without publishing; the Step 17 review (2.10) is done.

### Step 18 — Documentation and GitHub presentation

- **README:** a hero screenshot or GIF (taken in dry run with demo data and no personal data); what OTX is and isn't, in honest words; features with status labels; a safety and anti-cheat section; install (including the SmartScreen note), uninstall, FAQ, build from source, licence, credits ("Built and performed by Thinuda"), the code-signing policy link and SignPath attribution once approved, and the DB-IP attribution.
- Update `USER_GUIDE.md` (every page), `ANTICHEAT_NOTES.md`, `SECURITY.md`, `PRIVACY.md` and `RELAY_HOSTING.md`. Add the generated `TWEAKS.md`; `CHANGELOG.md` (Keep a Changelog format); `CONTRIBUTING.md` (including the Tweak Card requirement for new tweaks); `CODE_OF_CONDUCT.md`; issue templates (a bug report that asks for the diagnostics ZIP, a feature request, and a tweak proposal with the Tweak Card fields); a pull-request template with a safety checklist; and a generated `THIRD_PARTY_NOTICES`.
- Write `docs/CURRENT_FEATURES.md` for v0.3.0 in the same style and with the same status labels as the v0.2.0 version.

**Done when:** the documentation matches the app and a link check passes.

### Step 19 — Final QA and release candidate

1. The full quality gate and CI are green; the Part 8 budgets are met.
2. Security and anti-cheat reviews (2.10) over the whole diff since v0.2.0; every finding fixed.
3. `docs/v0.3/MANUAL_TEST.md` written for Thinuda (Part 7).
4. Version 0.3.0 everywhere (Cargo, `package.json`, the Tauri config, About, the installer); `CHANGELOG.md`; a release-notes draft.
5. Run the release workflow as a dry run.
6. Finalize `NEEDS_YOU.md`. Then stop and report: what is done, test results, budgets, anything labelled Not available and why, and the exact next steps for Thinuda.

---

## 7. Testing and verification

- **Unit tests:** tweaks against the fake system layer; statistics; parsers; detection; PC Checkup and bottleneck rules; translation keys; redaction.
- **Property tests (proptest):** random journal operation sequences with crashes at random points; apply → revert restores the exact previous state.
- **Windows integration tests** (only with `OTX_ALLOW_SYSTEM_CHANGES=1`, run in CI): each tweak and repair applied, verified and reverted on the real OS; firewall and QoS cleanup; service pause and restore; startup toggles; journal recovery after killing the Core.
- **End-to-end (CI):** install → Core running → test-harness client → Boost with the test game → session report → Revert everything → uninstall → nothing left behind. The harness client is compiled only into CI test builds behind a feature flag; the release workflow checks that release binaries don't contain it.
- **Test game** (`tools/testgame`): a tiny Direct3D 11 program using the WARP software rasterizer with a flip-model swap chain, and flags for FPS cap, deliberate hitches and duration. It is used for frame capture, detection, sessions, benchmarks and the Mini HUD focus test. If a CI runner cannot create a window or present frames, mark those tests as manual and document why.
- **UI:** Vitest and Testing Library; Playwright with mocked IPC; axe; visual snapshots.
- **Fuzzing:** `cargo-fuzz` on the IPC decoder (60 s on pull requests).
- **Performance:** the Part 8 budgets.
- **Manual script for Thinuda (`MANUAL_TEST.md`):** a clean install on Windows 11 25H2 or 26H2; an upgrade from v0.2.0; a Windows 10 22H2 virtual machine; a laptop on battery and Wi-Fi if available; and games Thinuda owns that use Easy Anti-Cheat, BattlEye, Vanguard or FACEIT — Boost on and off, Mini HUD off, watching for anti-cheat warnings. Record results in `ANTICHEAT_NOTES.md` as "tested on <date>, no issues observed" — never "guaranteed safe".

---

## 8. Performance budgets

Measure "Before" in Step 0 and "After" in Steps 2 and 19 with the same method. If the baseline is already better than a target, don't regress.

| Metric | Target |
|---|---|
| Window open on Home, idle — private memory of the app plus its WebView2 processes | ≤ 150 MB |
| Tray mode | ≤ 6 MB (about 5 MB today) |
| Core CPU while idle (no window, no game), 5-minute average | ≤ 0.5% of one logical core |
| Core CPU during a game session with the recorder and frame capture | ≤ 1.5% of one logical core |
| UI CPU while visible and idle | ≤ 2% of one logical core |
| Cold start to interactive | ≤ 2 s on a mid-range PC (record the baseline) |
| Page switch | ≤ 150 ms |
| Mini HUD | ≤ 10 MB and ≤ 0.5% of one core |
| Installer size | Report it; keep it ≤ 10 MB without the optional database |

---

## 9. Release checklist (v0.3.0)

- [ ] Every item in `PROGRESS.md` is done, or labelled Not available with a reason in the app and in the docs.
- [ ] The quality gate and CI are green on both runners; the end-to-end test passes.
- [ ] Budgets met (`PERF.md`).
- [ ] Security and anti-cheat reviews done; findings fixed.
- [ ] Upgrade from v0.2.0 tested; uninstall leaves nothing behind.
- [ ] Version 0.3.0 everywhere; `CHANGELOG.md` and release notes written.
- [ ] The release workflow dry run produced the installer, `SHA256SUMS`, SBOMs, provenance and `latest.json`.
- [ ] `NEEDS_YOU.md` complete.

---

## 10. NEEDS_YOU — things only Thinuda can do

Prepare exact instructions for each of these in `docs/v0.3/NEEDS_YOU.md`.

1. **Review and merge** `release/v0.3`; push the tag `v0.3.0` when ready; check the draft release and publish it.
2. **SignPath Foundation** (free code signing for open source): apply at signpath.org. Their requirements (Appendix D): an OSI-approved licence (GPL-3.0 qualifies), no proprietary components, actively maintained, already released, functionality described on the download page, multi-factor authentication for GitHub and SignPath, defined roles (as a solo maintainer you are author, reviewer and approver), a "Code signing policy" page on the project home page with their exact attribution sentence, a privacy-policy link, and manual approval of every signing request. The certificate names **SignPath Foundation** as the publisher; "OTX.GNG" appears as the product name. Their rules also forbid system changes without proper warnings, so OTX's explanations and confirmations matter.
3. **Updater key:** run the key-generation command Claude Code prepares, store the private key and its password in a password manager, add them as GitHub Actions secrets, and give Claude Code only the public key. If the private key is lost, existing installs can't update automatically and users must reinstall manually.
4. **Community list signing key:** generate it the same way and keep the private key offline.
5. **Manual tests** from `MANUAL_TEST.md`, including a Windows 10 22H2 virtual machine and games with anti-cheat that you own.
6. **SmartScreen:** expect "unrecognized app" warnings for new releases until reputation builds — even when signed, since EV certificates no longer skip this. You can submit the installer to Microsoft for analysis, and scan it with VirusTotal before announcing.
7. **Optional:** a winget manifest pull request.

---

## 11. Out of scope for v0.3.0 (do not build)

| Item | Why |
|---|---|
| Any kernel driver (relay routing, download limiter, CPU temperature, packet capture) | Rule 3.1.3: anti-cheat and stability risk. The labels stay "Not available — needs a signed driver". |
| WinDivert or similar packet interception | Same reason; also typical of lag-switch tools. |
| Injected overlays, game hooks, game-file or game-config edits (including the Unreal tuner) | Rules 3.1.1 and 3.1.2. |
| Timer-resolution tools, MSI-mode or interrupt-affinity tweaks, HPET or dynamic-tick BCD tweaks | Held back (Appendix A). |
| Turning off security features for performance | Rule 3.1.7. |
| Overclocking, undervolting, fan control | Hardware risk; needs drivers. |
| Clip recording | A large feature that existing tools already do well. |
| ARM64 build | Untested hardware; consider it for a later version. |

---

## Appendix A — Tweak, repair and held-back catalogue

Verify every mechanism (2.5) before writing code, and record the sources in the Tweak Cards.

**Existing switchable tweaks (keep; convert to Tweak Cards)**

| ID | Name | Risk | Evidence | Scope | Restart | v0.3.0 notes |
|---|---|---|---|---|---|---|
| `game_mode` | Windows Game Mode | Safe | Documented | persistent | — | On is the Windows default; never turned off as a "boost". |
| `game_dvr_off` | Background game capture off (Game DVR) | Safe | Documented | persistent | game | |
| `foreground_boost` | Foreground priority boost | Safe | Community | persistent | — | |
| `ntfs_last_access_off` | Skip file last-access updates | Safe | Documented | persistent | — | Storage, not FPS. |
| `nic_power_saving_off` | Network adapter power saving off | Safe | Documented | persistent | — | Helps adapters that sleep and cause latency spikes. |
| `mouse_accel_off` | Mouse acceleration off | Safe | Documented | persistent | — | Input feel, not FPS; user hive (3.2). |
| `key_repeat_fast` | Faster key repeat | Safe | Documented | persistent | — | User hive. |
| `hags_on` | Hardware-accelerated GPU scheduling | Moderate | Community | persistent | reboot | Results vary by GPU and driver — test it. |
| `core_unpark` | Keep all CPU cores awake (core unpark) | Moderate | Community | persistent or session | — | More power and heat; off by default on laptops. |
| `sysmain_off` | SysMain (prefetch) off | Moderate | Community | persistent | — | Can slow app launches; avoid on hard drives. |
| `search_index_off` | Search indexing off | Moderate | Documented | persistent | — | The session pause in Step 8 is the gentler option. |
| `ultimate_plan` | Ultimate Performance power plan | Moderate | Documented | persistent or session | — | Often unavailable on Modern Standby laptops; use the power mode there. |
| `net_throttling_off` | Network throttling index off | Moderate | Community | persistent | verify | Label: mainly affects multimedia scheduling, not game UDP traffic. |
| `nagle_off` | Faster TCP acknowledgements (Nagle) | Moderate | Experimental | persistent | verify | TCP only; most games use UDP. |
| `mmcss_games` | Multimedia scheduler Games profile | Moderate | Experimental | persistent | — | |

**Existing greyed items (keep, with their reasons):** high-performance GPU for games (per game, in Library); Unreal Engine config tuner (held back — rule 3.1.2); lower priority for background apps (part of Boost); timer resolution (held back — see below); turn off third-party performance counters (held back for safety).

**New tweaks**

| ID | Name | Risk | Evidence | Scope | Notes |
|---|---|---|---|---|---|
| `windowed_game_optimizations` | Optimizations for windowed games | Safe | Documented | persistent | Windows 11. DirectX 10 and 11 windowed and borderless games move to the flip model (lower latency; needed for Auto HDR and VRR). Stored as `SwapEffectUpgradeEnable` inside the `DirectXUserGlobalSettings` string under `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` (user hive) — parse the string and preserve its other entries. Turning on Auto HDR forces it on. The game must be restarted. |
| `power_mode_best` | Power mode: Best performance | Safe | Documented | session (default) or persistent | The Windows 11 power-mode API (`PowerSetUserConfiguredACPowerMode`, and a DC counterpart if one exists — verify). Check it works from the Core's context; otherwise apply it from the user-level app. Battery behaviour follows the user's setting. |
| `do_no_peer_upload` | Don't upload updates to other PCs | Safe | Documented | persistent | Delivery Optimization download mode (mind the "managed by your organization" note in Step 11). |
| `do_bandwidth_limit` | Limit background update downloads | Safe | Documented | persistent | Delivery Optimization bandwidth settings — verify the names. |
| `wu_active_hours` | Update active hours = your gaming hours | Safe | Documented | persistent | Prevents restarts during play; never disables updates. |
| `wifi_game_mode` | Wi-Fi game mode | Safe | Experimental | session | Step 11, item 4. |
| `services_pause` | Pause selected services during play | Moderate | Community | session | Curated list only (Step 8.5). |
| `close_on_boost` | Close chosen apps during play | Moderate | Community | session | Opt-in per app; graceful close. |

**Repairs (from PC Checkup)**

| ID | Repair | Risk | Restart | Notes |
|---|---|---|---|---|
| `repair_tcp_autotuning` | TCP receive window auto-tuning back to normal | Safe | — | |
| `repair_trim` | Re-enable SSD TRIM | Safe | — | |
| `repair_pagefile` | System-managed page file | Safe | reboot | |
| `repair_platformclock` | Remove forced platform clock (`useplatformclock`) | Moderate | reboot | Guidance only when BitLocker is on. |
| `repair_wuauserv` | Windows Update service back to its default start type | Safe | — | Verify the default for each Windows version. |
| `repair_dns_auto` | Automatic DNS when the configured servers don't respond | Safe | — | |
| `repair_refresh_rate` | Use the monitor's highest refresh rate | Safe | — | With the 15-second keep-or-revert countdown. |
| `repair_power_saver` | Leave the Power saver plan | Safe | — | |

**Held back or never**

| Item | Reason |
|---|---|
| Timer-resolution tools | Since Windows 10 version 2004, `timeBeginPeriod` no longer changes the global timer resolution, and on Windows 11 a hidden or minimized window-owning process isn't guaranteed a higher resolution, so global tools rarely do what they claim. Held back until a benchmark proves a gain. |
| MSI mode / interrupt affinity | Device-level, needs a reboot, can stop devices from working; would need per-device proof. |
| HPET or dynamic-tick BCD tweaks | Often harmful; PC Checkup offers to restore the defaults instead. |
| Disable multiplane overlay (MPO) | A troubleshooting fix for flicker on some setups, not a boost, and its behaviour depends on the Windows version. Offer it only as a verified troubleshooting fix; otherwise keep it held back. |
| Turn off VBS, Memory Integrity, mitigations or Defender | Never (rule 3.1.7). |
| Bulk adapter offload changes, `SvcHostSplitThresholdInKB`, Large System Cache | Placebo or harmful on modern Windows. |
| Turn off third-party performance counters | Held back for safety (unchanged). |
| Unreal Engine config tuner | Edits game config files (rule 3.1.2). |

---

## Appendix B — Measurement and statistics definitions

**Frames.** Frame times `fᵢ` (milliseconds) come from the game's own swap-chain presents (the existing ETW capture). Ignore the first 2 s of each run (configurable).

- **Average FPS** = 1000 × N ÷ Σfᵢ — frames divided by time, not the mean of per-frame FPS values.
- **1% low** = 1000 ÷ (mean of the slowest 1% of frame times); **0.1% low** likewise. Show the 1% low only with N ≥ 1,000 frames and the 0.1% low only with N ≥ 10,000; otherwise show "Not enough frames".
- **P99 frame time** = the 99th percentile of frame times (nearest-rank method).
- **Stutter** = a frame with fᵢ ≥ 2.5 × the run's median frame time **and** fᵢ − median ≥ 5 ms (both configurable). The second condition stops imperceptible spikes at very high frame rates from counting.

**A/B comparison** (per metric; runs on side A against runs on side B):

- Mean, standard deviation, minimum and maximum per side. Pooled SD = √(((nA − 1)·sA² + (nB − 1)·sB²) ÷ (nA + nB − 2)).
- Exact two-sided Mann–Whitney U test (exact distribution up to 20 runs per side; above that, a normal approximation with continuity correction). The smallest possible two-sided p-value is 0.100 with 3 vs 3 runs, 0.029 with 4 vs 4, and 0.008 with 5 vs 5 — so 3 runs per side can never reach significance.
- **Better** when all of these hold: p ≤ 0.05; the difference is in the favourable direction; |Δmean| ≥ max(2 × pooled SD, the practical threshold); and no guard metric got worse with p ≤ 0.05 beyond its own threshold. **Worse** is the mirror image. Anything else is **No measurable difference**.
- Practical thresholds (defaults): average FPS and 1% low, 1%; 0.1% low, 2%; stutter count, max(1, 10%); ping, 1 ms; jitter, 0.5 ms; loss, 0.2 percentage points.
- Guard metrics: for FPS tweaks, the 1% low and the stutter count; for network tweaks, jitter and loss.

**Correlation rule for "What happened".** Report an event type (for example "disk reads by process X above the threshold") as *likely related* to stutters only when it occurs within ±1 s of at least 3 stutters **and** its rate around stutters is at least twice its rate over the whole session. Show the counts, and never claim certainty.

---

## Appendix C — Anti-cheat starting list (verify before use)

Confirm each name and its signer on a real installation or in the vendor's documentation before adding it to `anticheat.json`. Match by signer and path, never by name alone.

| Product | User-mode components (examples) | Notes |
|---|---|---|
| Riot Vanguard | `vgc` service (`vgc.exe`), `vgtray.exe`; driver `vgk.sys` | Pre-Check (on-demand) mode needs Windows 11 25H2+, Secure Boot, TPM 2.0, VBS with HVCI, and IOMMU. |
| Easy Anti-Cheat | `EasyAntiCheat.exe`, `EasyAntiCheat_EOS.exe` and services of the same names | |
| BattlEye | `BEService.exe` (service); driver `BEDaisy.sys` | BattlEye's FAQ says non-cheat overlays are generally supported unless a game's developers decide otherwise. |
| FACEIT Anti-Cheat | FACEIT client and service | Requires Secure Boot and TPM 2.0; blocks the PawnIO driver. |
| EA Javelin | EA anti-cheat game service | Battlefield 6 requires Secure Boot. |
| Activision Ricochet | Kernel component | Black Ops 7 requires TPM 2.0 and Secure Boot. |
| nProtect GameGuard | `GameMon.des` | |
| XIGNCODE3 | Driver `xhunter1.sys` | |
| Tencent ACE | `SGuard64.exe`, `SGuardSvc64.exe` | |
| Denuvo Anti-Cheat | Service and driver | |
| PunkBuster | `PnkBstrA.exe`, `PnkBstrB.exe` | Older titles. |

---

## Appendix D — Facts verified while writing this prompt (December 2026)

Re-check anything version-dependent before relying on it.

- **Optimizations for windowed games** (Microsoft Support): moves DirectX 10 and 11 windowed and borderless games from blt-model to flip-model presentation, lowering latency and enabling Auto HDR and VRR; turning on Auto HDR turns it on automatically. The registry location used by the Settings switch (documented in Eleven Forum's tutorial): `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`, string value `DirectXUserGlobalSettings`, entry `SwapEffectUpgradeEnable` (off by default).
- **GPU sensors without drivers** (Microsoft Learn, `d3dkmthk.h`): `D3DKMT_ADAPTER_PERFDATA` reports fan RPM, power (tenths of a percent) and temperature (tenths of °C); `D3DKMT_ADAPTER_PERFDATACAPS` gives the maximum and throttling-warning temperatures; `D3DKMT_NODE_PERFDATA` gives engine clock frequency.
- **WLAN** (Microsoft Learn): `WlanSetInterface` accepts `wlan_intf_opcode_background_scan_enabled` and `wlan_intf_opcode_media_streaming_mode`; the documentation doesn't say whether those settings persist.
- **Windows 11 power modes** (Microsoft Learn): `PowerSetUserConfiguredACPowerMode` (Windows 11 and later). GUIDs: Best power efficiency `961cc777-2547-4f9d-8174-7d86181b8a7a`, Balanced `00000000-0000-0000-0000-000000000000`, Best performance `ded574b5-45a0-4f42-8737-46345c09c238`. The user's mode is a vote that other system signals can override.
- **Power throttling per process** (Microsoft Learn, `SetProcessInformation`): ControlMask and StateMask both set to `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` turns EcoQoS on; ControlMask set with StateMask 0 opts out (high QoS); both 0 lets the system decide; the handle needs `PROCESS_SET_INFORMATION`.
- **Timer resolution** (Microsoft Learn, `timeBeginPeriod`): since Windows 10 version 2004 it no longer affects the global timer resolution; on Windows 11, hidden or minimized window-owning processes aren't guaranteed a higher resolution.
- **Startup items**: Task Manager records disabled startup items under `...\Explorer\StartupApproved\Run` (per user and for all users) and leaves the original Run value in place.
- **Delivery Optimization**: the download mode is the `DODownloadMode` setting; bandwidth and peering settings are listed in Microsoft's Delivery Optimization reference.
- **Sensor drivers**: Microsoft Defender flags WinRing0; LibreHardwareMonitor and other tools moved to the PawnIO driver; FACEIT blocks PawnIO because of the certificate it is signed with.
- **Anti-cheat requirements**: Riot's Vanguard Pre-Check (June 2026) needs Windows 11 25H2+, UEFI with Secure Boot, TPM 2.0, VBS with HVCI, and IOMMU, and Vanguard keeps a blocklist of vulnerable drivers. EA requires Secure Boot for Battlefield 6. Black Ops 7 requires TPM 2.0 and Secure Boot. FACEIT requires Secure Boot and TPM 2.0. BattlEye says non-cheat overlays are generally supported unless a game's developers decide otherwise.
- **Windows versions**: Windows 11 version 26H2 was released on 29 September 2026 as an enablement package for 24H2 and 25H2; Windows 11 24H2 Home and Pro stopped receiving updates on 13 October 2026; Windows 10 reached end of support on 14 October 2025, consumer Extended Security Updates now run until 12 October 2027, and 22H2 is the final Windows 10 release.
- **GitHub Actions**: `windows-latest` is `windows-2025` (with Visual Studio 2026 since June 2026); `windows-2022` is still available.
- **Tauri 2**: `tauri build --no-bundle` followed by `tauri bundle` lets you sign binaries before bundling; `--no-sign` skips signing; the updater plugin supports a `passive` Windows install mode.
- **SmartScreen** (Microsoft Learn): EV certificates no longer bypass SmartScreen; signed files build reputation over time.
- **Microsoft Artifact Signing** (formerly Trusted Signing): individual developers are accepted only in the USA and Canada, so SignPath Foundation is the route for a maintainer in Sri Lanka.
- **SignPath Foundation conditions**: OSI-approved licence; no proprietary code; no malware or potentially unwanted programs; no hacking tools; no system changes without proper warnings; an uninstaller; MFA; defined roles; a "Code signing policy" page with the sentence "Free code signing provided by SignPath.io, certificate by SignPath Foundation."; a privacy policy; manual approval per release; SignPath Foundation is the legal publisher.
- **DB-IP Lite**: CC BY 4.0, updated monthly, CSV and MMDB formats; attribution to DB-IP.com is required (for example "IP Geolocation by DB-IP" with a link).

**Sources**

- Optimizations for windowed games — https://support.microsoft.com/en-us/article/3f006843-2c7e-4ed0-9a5e-f9389e535952 and https://www.elevenforum.com/t/turn-on-or-off-optimizations-for-windowed-games-in-windows-11.4943/
- D3DKMT_ADAPTER_PERFDATA — https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata
- WlanSetInterface — https://learn.microsoft.com/windows/win32/api/wlanapi/nf-wlanapi-wlansetinterface
- PowerSetUserConfiguredACPowerMode — https://learn.microsoft.com/en-us/windows/win32/api/powrprof/nf-powrprof-powersetuserconfiguredacpowermode
- SetProcessInformation — https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation
- timeBeginPeriod — https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- Startup items in Task Manager — https://www.tenforums.com/tutorials/2944-add-delete-enable-disable-startup-items-windows-10-a.html
- Delivery Optimization reference — https://learn.microsoft.com/windows/deployment/do/waas-delivery-optimization-reference
- PawnIO and FACEIT — https://github.com/namazso/PawnIO.Setup/issues/1 and https://github.com/Rem0o/FanControl.Releases/discussions/3537
- Vanguard Pre-Check — https://www.riotgames.com/en/news/vanguard-on-demand
- Battlefield 6 Secure Boot — https://www.ea.com/games/battlefield/battlefield-6/news/secure-boot-information
- Black Ops 7 TPM and Secure Boot — https://hothardware.com/news/cod-black-ops-7-battlefield-6-require-tpm-20-secure-boot
- FACEIT Anti-Cheat — https://support.faceit.com/hc/en-us/articles/9394666828188
- BattlEye FAQ — https://battleye.com/support/faq
- Windows 11 26H2 — https://pureinfotech.com/windows-11-26h2-released-force-install/
- Windows 11 24H2 Home and Pro end of updates — https://www.bleepingcomputer.com/news/microsoft/microsoft-windows-11-24h2-home-and-pro-reached-end-of-support/amp/
- Windows 10 ESU extension — https://bleepingcomputer.com/news/microsoft/microsoft-quietly-extends-free-windows-10-esu-support-to-october-2027
- GitHub runner images — https://github.blog/changelog/2026-05-14-github-actions-upcoming-image-migrations and https://github.com/actions/runner-images
- Tauri distribution and updater — https://v2.tauri.app/distribute/ , https://v2.tauri.app/plugin/updater/ , https://v2.tauri.app/release/tauri-bundler/v2.7.0/
- SmartScreen reputation — https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation
- Artifact Signing eligibility — https://learn.microsoft.com/azure/artifact-signing/quickstart
- SignPath Foundation conditions — https://signpath.org/terms
- DB-IP Lite licence — https://db-ip.com/db/lite.php
