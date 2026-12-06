# OTX.GNG v0.3.0 — manual checks

Checks that need a real installed system, so they cannot run as unit tests on the development PC
(rule 2.6). Run them in **Windows Sandbox or a disposable VM**, never on Thinuda's gaming PC. The
release workflow (Step 17) runs the ones marked **CI** on the GitHub Actions runner with
`OTX_ALLOW_SYSTEM_CHANGES=1`.

Record each run in `PROGRESS.md` with date, Windows build and result.

## Core security (MASTER_PROMPT 3.5)

| # | Check | How | Expected |
|---|---|---|---|
| S1 | Service path is quoted | `sc qc OTXGNGCore` after install | `BINARY_PATH_NAME` starts with `"C:\Program Files\OTX.GNG\otx-core.exe"` (quoted) |
| S2 | Install folder not writable by users | `icacls "C:\Program Files\OTX.GNG"` | `BUILTIN\Users` has `(RX)` only |
| S3 | Data folder owner and ACL (**CI**: `security::tests::secure_directory_end_to_end`) | `icacls C:\ProgramData\OTX.GNG` and `(Get-Acl C:\ProgramData\OTX.GNG).Owner` | Owner `NT AUTHORITY\SYSTEM`; only SYSTEM and Administrators listed; `(OI)(CI)(F)` |
| S4 | Pre-created data folder | As a standard user, create `C:\ProgramData\OTX.GNG` before installing, then install | Core starts; the folder was moved to `OTX.GNG.untrusted-<time>`; a new SYSTEM-owned folder exists |
| S5 | Junction as data folder | Before install, `mklink /J C:\ProgramData\OTX.GNG C:\Temp\x` (admin) | Core refuses to start and logs "is a junction or link"; `C:\Temp\x` ACL unchanged |
| S6 | Privileges after the drop (**CI** child-process test) | Process Explorer → otx-core.exe → Security | Only SeChangeNotify, SeProfileSingleProcess, SeIncreaseQuota, SeSystemProfile |
| S7 | Restore point after the privilege drop | Turn on System Protection, apply one PC Boost tweak | Message says "System Restore point requested"; `Get-ComputerRestorePoint` lists "OTX.GNG: before changes". If it fails, add the missing privilege to `KEPT_PRIVILEGES` with its reason (D-v3-04) |
| S8 | Remote pipe clients refused | From a second VM: `[System.IO.Pipes.NamedPipeClientStream]::new("<vm>", "otx-gng-core-v1")`.Connect(2000) | Access denied / connection refused |
| S9 | Logs | Open `C:\ProgramData\OTX.GNG\logs\core.<date>.log` | No user names in paths (`C:\Users\<user>\...`); at most 7 files |

## Lifecycle (Step 1.5)

| # | Check | Expected |
|---|---|---|
| L1 | Start Game Mode with a test game, then shut down | After the next start, `C:\ProgramData\OTX.GNG\journal.json` has no entry with `"scope": "session"` |
| L2 | Add a Traffic Shaper Block rule, sleep the VM, resume | The rule is still listed and still in `wf.msc` (persistent scope, D-v3-05) |
| L3 | Uninstall with a tweak applied | Tweak reverted; `C:\ProgramData\OTX.GNG\journal.json` has no reverted entries left |
