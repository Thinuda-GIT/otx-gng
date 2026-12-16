# Release smoke test (disposable GitHub Windows runner only).
# Downloads a PUBLISHED release, checks its SHA-256 against SHA256SUMS, installs it silently,
# starts the real app with WebView2's DevTools port open, and lets apps/desktop/e2e/release-smoke.mjs
# check the Core connection, run one boost and its revert, and screenshot every page.
# Then uninstalls silently. Refuses to run unless OTX_ALLOW_SYSTEM_CHANGES=1 (rule 2.6).
param(
  [string]$Tag = "latest",
  [string]$Out = "smoke"
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
if ($env:OTX_ALLOW_SYSTEM_CHANGES -ne "1") { throw "Refusing: this installs a service. Set OTX_ALLOW_SYSTEM_CHANGES=1 on a disposable machine only." }

$Repo = if ($env:GITHUB_REPOSITORY) { $env:GITHUB_REPOSITORY } else { "Thinuda-GIT/otx-gng" }
$InstallDir = Join-Path $env:ProgramFiles "OTX.GNG"
$Service = "OTXGNGCore"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$base = if ($Tag -eq "latest") { "https://github.com/$Repo/releases/latest/download" } else { "https://github.com/$Repo/releases/download/$Tag" }

# 1. Download and verify.
Invoke-WebRequest "$base/SHA256SUMS" -OutFile (Join-Path $Out "SHA256SUMS")
$line = Get-Content (Join-Path $Out "SHA256SUMS") | Where-Object { $_ -match '_x64-setup\.exe$' } | Select-Object -First 1
if ($line -notmatch '^([0-9a-fA-F]{64})\s+\*?(\S+)$') { throw "no installer line in SHA256SUMS" }
$want = $Matches[1].ToLower(); $name = $Matches[2]
$installer = Join-Path $env:RUNNER_TEMP $name
Invoke-WebRequest "$base/$name" -OutFile $installer
$got = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLower()
if ($got -ne $want) { throw "checksum mismatch for $name`: $got, expected $want" }
Write-Host "Downloaded $name ($([math]::Round((Get-Item $installer).Length / 1MB, 2)) MB), SHA-256 matches SHA256SUMS."
Write-Host "Windows: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version); job session id $((Get-Process -Id $PID).SessionId)"

# 2. Silent install, service running.
$p = Start-Process -FilePath $installer -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "installer exit code $($p.ExitCode)" }
for ($i = 0; $i -lt 60 -and -not (Get-Service $Service -ErrorAction SilentlyContinue | Where-Object Status -eq Running); $i++) { Start-Sleep 1 }
$svc = Get-Service $Service -ErrorAction SilentlyContinue
if (-not $svc -or $svc.Status -ne "Running") { throw "Core service is $(if ($svc) { $svc.Status } else { 'missing' })" }
$app = @("OTX.GNG.exe", "otx-gng.exe") | ForEach-Object { Join-Path $InstallDir $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $app) { throw "app exe not found in $InstallDir" }
Write-Host "Installed $(Split-Path $app -Leaf) $((Get-Item $app).VersionInfo.ProductVersion); Core: $(& (Join-Path $InstallDir 'otx-core.exe') status)"

# 3. Start the real app with the DevTools port open and drive it.
Get-Process OTX.GNG, otx-gng -ErrorAction SilentlyContinue | Stop-Process -Force
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,AutofillServerCommunication --disable-background-networking --disable-component-update --remote-debugging-port=9222"
Start-Process -FilePath $app
Push-Location (Join-Path $PSScriptRoot "..\..\apps\desktop")
node e2e/release-smoke.mjs (Join-Path $Out "shots")
$driver = $LASTEXITCODE
Pop-Location

# 4. Collect the Core's logs and journal (logs hold no user names by design).
$data = Join-Path $env:ProgramData "OTX.GNG"
New-Item -ItemType Directory -Force (Join-Path $Out "core") | Out-Null
Copy-Item (Join-Path $data "logs\*") (Join-Path $Out "core") -ErrorAction SilentlyContinue
Copy-Item (Join-Path $data "journal.json") (Join-Path $Out "core") -ErrorAction SilentlyContinue
Get-ChildItem (Join-Path $Out "core") -Filter *.log | ForEach-Object { Write-Host "--- $($_.Name) (last 40 lines)"; Get-Content $_.FullName -Tail 40 }

# 5. Silent uninstall.
Get-Process OTX.GNG, otx-gng -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process -FilePath (Join-Path $InstallDir "uninstall.exe") -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 120 -and (Test-Path (Join-Path $InstallDir "otx-core.exe")); $i++) { Start-Sleep 1 }
$left = Get-Service $Service -ErrorAction SilentlyContinue
if ($left) { throw "Core service still installed after uninstall" }

if ($driver -ne 0) { throw "release smoke test failed (see the FAIL lines above and the screenshots artifact)" }
Write-Host "Release smoke test OK for $name."
