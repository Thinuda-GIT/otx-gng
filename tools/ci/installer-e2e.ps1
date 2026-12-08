# Installer round trip (Step 17 CI job, disposable windows-2025 runner only).
# Silent install -> Core service running -> idle CPU budget -> silent and in-place upgrades keep
# changes and data
# -> leftovers planted outside the journal -> silent uninstall -> nothing left behind.
# Refuses to run unless OTX_ALLOW_SYSTEM_CHANGES=1 (rule 2.6: never on a developer's own PC).
param(
  [Parameter(Mandatory = $true)][string]$Installer,
  [double]$IdleCpuBudgetPct = 0.5,
  [int]$IdleSeconds = 60
)
$ErrorActionPreference = "Stop"
if ($env:OTX_ALLOW_SYSTEM_CHANGES -ne "1") { throw "Refusing: this installs a service. Set OTX_ALLOW_SYSTEM_CHANGES=1 on a disposable machine only." }

$InstallDir = Join-Path $env:ProgramFiles "OTX.GNG"
$Service = "OTXGNGCore"
$failures = New-Object System.Collections.Generic.List[string]
function Fail($m) { Write-Host "FAIL: $m"; $failures.Add($m) }

function Install-Silently {
  $p = Start-Process -FilePath $Installer -ArgumentList "/S" -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "installer exit code $($p.ExitCode)" }
  for ($i = 0; $i -lt 30 -and -not (Get-Service $Service -ErrorAction SilentlyContinue | Where-Object Status -eq Running); $i++) { Start-Sleep 1 }
}

# 1. Install
Install-Silently
$svc = Get-Service $Service -ErrorAction SilentlyContinue
if (-not $svc) { throw "service $Service was not installed" }
if ($svc.Status -ne "Running") { Fail "service is $($svc.Status), expected Running" }
$cfg = Get-CimInstance Win32_Service -Filter "Name='$Service'"
if ($cfg.PathName -notmatch '^".+"') { Fail "service path is not quoted: $($cfg.PathName)" }
if ($cfg.StartName -ne "LocalSystem") { Fail "service account is $($cfg.StartName)" }
& sc.exe qfailure $Service | Out-String | ForEach-Object { if ($_ -notmatch "RESTART") { Fail "no restart-on-failure recovery" } }
Write-Host "Installed: $($cfg.PathName)"

# 2. Core idle CPU (budget: <= 0.5 % of one logical core, PERF budget table)
Start-Sleep 20 # start-up work settles
$proc = Get-Process otx-core -ErrorAction SilentlyContinue | Select-Object -First 1
if ($proc) {
  $t0 = $proc.TotalProcessorTime.TotalSeconds; $w0 = Get-Date
  Start-Sleep $IdleSeconds
  $proc.Refresh()
  $pct = 100 * ($proc.TotalProcessorTime.TotalSeconds - $t0) / ((Get-Date) - $w0).TotalSeconds
  Write-Host ("Core idle CPU over {0} s: {1:N3} % of one core (budget {2} %)" -f $IdleSeconds, $pct, $IdleCpuBudgetPct)
  if ($pct -gt $IdleCpuBudgetPct) { Fail ("Core idle CPU {0:N3} % is over the {1} % budget" -f $pct, $IdleCpuBudgetPct) }
} else { Fail "otx-core process not found" }

# 3. Upgrades keep the user's changes and data (D-v3-31).
$userData = Join-Path $env:LOCALAPPDATA "OTX.GNG"
New-Item -ItemType Directory -Force $userData | Out-Null
Set-Content (Join-Path $userData "e2e-marker.txt") "kept"
$journalDir = Join-Path $env:ProgramData "OTX.GNG"
if (-not (Test-Path $journalDir)) { Fail "the Core made no data folder" }
# An active Traffic Shaper rule stands for "the user's changes": an upgrade must not remove it.
$active = "OTX.GNG: block e2e-active.exe #0 out"
New-NetFirewallRule -DisplayName $active -Name $active -Group "OTX.GNG" -Direction Outbound -Action Block -Program "C:\otx-e2e\e2e-active.exe" | Out-Null

# 3a. Silent install over the old one (winget, /S): the old uninstaller never runs.
Install-Silently
if ((Get-Service $Service).Status -ne "Running") { Fail "service not running after the silent upgrade" }

# 3b. Interactive upgrade: Tauri's installer runs the old uninstaller in place, exactly like this.
#     The hooks must see "in place", only stop the Core and keep everything.
$un = Join-Path $InstallDir "uninstall.exe"
if (-not (Test-Path $un)) { throw "uninstaller not found at $un" }
$p = Start-Process -FilePath $un -ArgumentList "/S", "_?=$InstallDir" -Wait -PassThru
if ($p.ExitCode -ne 0) { Fail "in-place uninstall exit code $($p.ExitCode)" }
if (-not (Get-Service $Service -ErrorAction SilentlyContinue)) { Fail "an upgrade removed the service registration" }
if (-not (Get-NetFirewallRule -Name $active -ErrorAction SilentlyContinue)) { Fail "an upgrade removed the user's firewall rule" }
if (-not (Test-Path (Join-Path $userData "e2e-marker.txt"))) { Fail "an upgrade removed user data" }
if (-not (Test-Path $journalDir)) { Fail "an upgrade removed %ProgramData%\OTX.GNG" }
Install-Silently
if ((Get-Service $Service).Status -ne "Running") { Fail "service not running after the interactive-style upgrade" }

# 4. Leftovers the journal doesn't know about: the uninstaller's sweep must remove them.
New-NetFirewallRule -DisplayName "OTX.GNG: block e2e-leftover.exe #0 out" -Name "OTX.GNG: block e2e-leftover.exe #0 out" -Group "OTX.GNG" -Direction Outbound -Action Block -Program "C:\otx-e2e\e2e-leftover.exe" | Out-Null
$qos = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\QoS\OTX.GNG limit e2e-leftover.exe"
New-Item -Force $qos | Out-Null
New-ItemProperty -Path $qos -Name "Application Name" -Value "e2e-leftover.exe" -Force | Out-Null

# 5. Silent uninstall (keeps repairs, choices and data by policy). The uninstaller copies itself
#    to %TEMP% and returns at once, so wait for the install folder to go. The sweep must also take
#    the e2e-active rule from step 3.
Start-Process -FilePath $un -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 120 -and (Test-Path (Join-Path $InstallDir "otx-core.exe")); $i++) { Start-Sleep 1 }
Start-Sleep 3

# 6. Nothing left behind.
if (Get-Service $Service -ErrorAction SilentlyContinue) { Fail "service still installed" }
if (Get-Process otx-core -ErrorAction SilentlyContinue) { Fail "otx-core still running" }
if (Test-Path $InstallDir) {
  $left = Get-ChildItem $InstallDir -Recurse -Force | Select-Object -ExpandProperty FullName
  if ($left) { Fail "files left in $InstallDir`: $($left -join ', ')" }
}
$rules = Get-NetFirewallRule -Group "OTX.GNG" -ErrorAction SilentlyContinue
if ($rules) { Fail "firewall rules left: $(($rules | Select-Object -ExpandProperty DisplayName) -join ', ')" }
$qosLeft = Get-ChildItem "HKLM:\SOFTWARE\Policies\Microsoft\Windows\QoS" -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -like "OTX.GNG*" }
if ($qosLeft) { Fail "QoS policies left: $($qosLeft.PSChildName -join ', ')" }
$tasks = Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { $_.TaskName -like "*OTX*" }
if ($tasks) { Fail "scheduled tasks left: $($tasks.TaskName -join ', ')" }
$uninstallKeys = Get-ChildItem "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
  Where-Object { (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -like "OTX.GNG*" }
if ($uninstallKeys) { Fail "Programs and Features entry left" }
$run = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue
if ($run -and ($run.PSObject.Properties.Name -match "OTX")) { Fail "autostart entry left" }
# Kept on purpose by a silent uninstall: %LOCALAPPDATA%\OTX.GNG and %ProgramData%\OTX.GNG (data).
if (-not (Test-Path (Join-Path $userData "e2e-marker.txt"))) { Fail "silent uninstall deleted user data (it must keep it)" }

if ($failures.Count) { throw "Installer round trip: $($failures.Count) problem(s)" }
Write-Host "Installer round trip OK: install, idle CPU, upgrade, uninstall, nothing left behind."
