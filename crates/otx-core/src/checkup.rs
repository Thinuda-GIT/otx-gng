//! PC Checkup in the Core (Step 7): machine-wide facts (read-only) and machine-wide repairs.
//!
//! Facts come from three read-only sources:
//! * the registry and service manager, read through `otx_tweaks::Sys` (so tests use the fake);
//! * one PowerShell process running CIM queries only (memory modules, drives, TPM, VBS, BitLocker,
//!   TCP settings, the network driver), parsed by [`apply_cim`];
//! * `bcdedit /enum {current}` (parsed by [`parse_bcd`]) and the hosts file ([`hosts_update_blocks`]).
//!
//! Repairs are journaled with `ChangeScope::Repair` (kept by "Revert everything"; each can be
//! undone on its own). Registry/service/power repairs are manifests in `otx-tweaks/data/repairs.json`.

use crate::boost::{apply_manifest, err, restore_point_message};
use crate::journal::{ChangeScope, Entry, RevertOp};
use crate::platform::RestorePoint;
use crate::process::ActionError;
use crate::state::CoreState;
use otx_checkup::*;
use otx_protocol::{ActionResult, ErrorCode, Response};
use otx_tweaks::model::{RegValue, Root};
use serde_json::Value;

/// `netsh interface tcp set global autotuninglevel=` values.
pub const TCP_LEVELS: &[&str] = &["normal", "disabled", "highlyrestricted", "restricted", "experimental"];
/// Values `bcdedit` accepts for a boolean element.
pub const BCD_BOOLS: &[&str] = &["yes", "no", "on", "off", "true", "false", "1", "0"];

const MS_DOMAINS: &[&str] = &[
    "windowsupdate.com",
    "update.microsoft.com",
    "delivery.mp.microsoft.com",
    "windowsupdate.microsoft.com",
    "wustat.windows.com",
];

// --- Pure parsers (unit-tested) -------------------------------------------------------------------

/// `MSFT_NetTCPSetting.AutoTuningLevelLocal` → netsh level name.
pub fn tcp_level_name(v: i64) -> Option<&'static str> {
    Some(match v {
        0 => "disabled",
        1 => "highlyrestricted",
        2 => "restricted",
        3 => "normal",
        4 => "experimental",
        _ => return None,
    })
}

/// `useplatformclock` in `bcdedit /enum {current}` output (None = not set).
pub fn parse_bcd(out: &str) -> Option<String> {
    out.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        (it.next()?.eq_ignore_ascii_case("useplatformclock")).then(|| it.next().unwrap_or("yes").to_ascii_lowercase())
    })
}

/// `PagingFiles` (REG_MULTI_SZ) → page file setting.
pub fn parse_paging_files(v: &[String]) -> PageFile {
    let entries: Vec<&str> = v.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if entries.is_empty() {
        return PageFile::Disabled;
    }
    let mut max_mb = 0u64;
    for e in &entries {
        let parts: Vec<&str> = e.split_whitespace().collect();
        // "?:\pagefile.sys" or "C:\pagefile.sys" (no sizes) or "C:\pagefile.sys 0 0" = system managed.
        if e.starts_with("?:") || parts.len() < 3 {
            return PageFile::SystemManaged;
        }
        let max = parts[2].parse::<u64>().unwrap_or(0);
        if max == 0 {
            return PageFile::SystemManaged;
        }
        max_mb = max_mb.max(max);
    }
    PageFile::Custom { mb: max_mb }
}

/// Hosts-file lines that point Microsoft update domains at nothing.
pub fn hosts_update_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut it = line.split_whitespace();
        let Some(ip) = it.next() else { continue };
        if !matches!(ip, "0.0.0.0" | "127.0.0.1" | "::" | "::1" | "0.0.0.1") {
            continue;
        }
        for host in it {
            let h = host.to_ascii_lowercase();
            if MS_DOMAINS.iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))) && !out.contains(&h) {
                out.push(h);
            }
        }
    }
    out
}

/// SMBIOS chassis types → desktop (true) / laptop (false).
pub fn chassis_desktop(types: &[i64]) -> Option<bool> {
    const DESKTOP: &[i64] = &[3, 4, 5, 6, 7, 13, 15, 16, 24, 35, 36];
    const PORTABLE: &[i64] = &[8, 9, 10, 11, 12, 14, 18, 21, 30, 31, 32];
    if types.iter().any(|t| PORTABLE.contains(t)) {
        Some(false)
    } else if types.iter().any(|t| DESKTOP.contains(t)) {
        Some(true)
    } else {
        None
    }
}

/// PowerShell unrolls one-item arrays when a script block returns, so a list may arrive as a
/// single object or number. Null means "not read".
fn items(v: &Value) -> Option<Vec<&Value>> {
    match v {
        Value::Null => None,
        Value::Array(a) => Some(a.iter().collect()),
        other => Some(vec![other]),
    }
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|t| !t.is_empty()).map(Into::into)
}

/// Fills facts from the CIM script's JSON (see `CIM_SCRIPT`). Missing or null keys stay unknown.
pub fn apply_cim(v: &Value, f: &mut Facts) {
    if let Some(mods) = items(&v["memory"]) {
        f.memory.modules = mods
            .iter()
            .map(|m| RamModule {
                capacity_mb: m["capacity"].as_u64().unwrap_or(0) / (1024 * 1024),
                configured_mts: m["configured"].as_u64().filter(|x| *x > 0).map(|x| x as u32),
                rated_mts: m["speed"].as_u64().filter(|x| *x > 0).map(|x| x as u32),
                part_number: s(&m["part"]),
            })
            .collect();
    }
    if let Some(t) = items(&v["chassis"]) {
        let types: Vec<i64> = t.iter().filter_map(|x| x.as_i64()).collect();
        f.display.desktop = chassis_desktop(&types);
    }
    if let Some(vols) = items(&v["volumes"]) {
        f.storage.volumes = vols
            .iter()
            .filter_map(|x| {
                Some(Volume {
                    letter: s(&x["letter"])?,
                    total_bytes: x["size"].as_u64()?,
                    free_bytes: x["free"].as_u64()?,
                    media: match x["media"].as_str() {
                        Some("SSD") | Some("4") => Media::Ssd,
                        Some("HDD") | Some("3") => Media::Hdd,
                        _ => Media::Unknown,
                    },
                    health: match x["health"].as_str() {
                        Some("Healthy") | Some("0") => Some(DriveHealth::Healthy),
                        Some("Warning") | Some("1") => Some(DriveHealth::Warning),
                        Some("Unhealthy") | Some("2") => Some(DriveHealth::Unhealthy),
                        _ => None,
                    },
                    system: x["system"].as_bool().unwrap_or(false),
                })
            })
            .collect();
    }
    if let Some(g) = items(&v["gpus"]) {
        let mut gpus: Vec<DriverFact> = g
            .iter()
            .filter_map(|x| {
                Some(DriverFact {
                    name: s(&x["name"])?,
                    version: s(&x["version"]),
                    date_unix: x["date"].as_u64(),
                })
            })
            // Remote-desktop and virtual adapters are not real GPUs.
            .filter(|d| !d.name.contains("Basic Display") && !d.name.contains("Remote Display") && !d.name.contains("Virtual"))
            .collect();
        // Discrete GPUs first.
        gpus.sort_by_key(|d| {
            let n = d.name.to_ascii_lowercase();
            !(n.contains("nvidia") || n.contains("radeon rx") || n.contains("arc a") || n.contains("arc b"))
        });
        f.drivers.gpu = gpus;
    }
    let t = &v["tpm"];
    if t.is_object() {
        f.security.tpm_present = t["present"].as_bool();
        f.security.tpm_ready = t["ready"].as_bool();
        f.security.tpm_version = s(&t["version"]);
    }
    let d = &v["deviceGuard"];
    if d.is_object() {
        let has = |k: &str, n: i64| items(&d[k]).map(|a| a.iter().any(|x| x.as_i64() == Some(n)));
        f.security.vbs_running = d["vbs"].as_i64().map(|x| x == 2);
        f.security.hvci_running = has("running", 2);
        // AvailableSecurityProperties 3 = DMA protection.
        f.security.dma_protection = has("available", 3);
    }
    if let Some(b) = v["bitlocker"].as_i64() {
        f.leftovers.bitlocker_os = Some(b == 1);
    }
    if let Some(l) = v["tcpAutotuning"].as_i64().and_then(tcp_level_name) {
        f.leftovers.tcp_autotuning = Some(l.into());
    }
    let n = &v["netAdapter"];
    if n.is_object() {
        if let Some(name) = s(&n["name"]) {
            f.drivers.network = Some(DriverFact {
                name,
                version: s(&n["version"]),
                date_unix: n["date"].as_u64(),
            });
        }
        f.leftovers.offloads_all_off = n["offloadsAllOff"].as_bool();
    }
}

/// Registry and service facts, read through the tweak engine's `Sys` (fake in tests).
pub fn registry_facts(sys: &dyn otx_tweaks::Sys, f: &mut Facts) {
    let dword = |key: &str, name: &str| match sys.reg_get(Root::Hklm, key, name) {
        Ok(Some(RegValue::Dword(d))) => Some(d),
        _ => None,
    };
    // TRIM: absent or 0 = on.
    f.storage.trim_enabled = match sys.reg_get(
        Root::Hklm,
        r"SYSTEM\CurrentControlSet\Control\FileSystem",
        "DisableDeleteNotification",
    ) {
        Ok(Some(RegValue::Dword(d))) => Some(d == 0),
        Ok(None) => Some(true),
        _ => None,
    };
    f.memory.page_file = match sys.reg_get(
        Root::Hklm,
        r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
        "PagingFiles",
    ) {
        Ok(Some(RegValue::MultiSz(v))) => Some(parse_paging_files(&v)),
        Ok(Some(RegValue::Sz(v))) => Some(parse_paging_files(&[v])),
        Ok(None) => Some(PageFile::Disabled),
        _ => None,
    };
    f.leftovers.wuauserv_start = sys.service_start("wuauserv").ok().flatten().map(|s| {
        match s {
            otx_tweaks::model::StartType::Automatic | otx_tweaks::model::StartType::AutomaticDelayed => "automatic",
            otx_tweaks::model::StartType::Manual => "manual",
            otx_tweaks::model::StartType::Disabled => "disabled",
        }
        .to_string()
    });
    f.leftovers.defender_off_by_policy = Some(dword(r"SOFTWARE\Policies\Microsoft\Windows Defender", "DisableAntiSpyware") == Some(1));
    f.power.hags = dword(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").map(|d| d == 2);
    // Delivery Optimization download mode 3 = also uploads to PCs on the internet. A policy wins.
    let do_mode = dword(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode").or_else(|| {
        dword(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config",
            "DODownloadMode",
        )
    });
    f.network.do_internet_upload = Some(do_mode == Some(3));
    f.security.secure_boot = dword(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled").map(|d| d == 1);
    if let Ok(scheme) = sys.active_scheme() {
        let g = scheme.trim_matches(['{', '}']).to_ascii_lowercase();
        let (kind, name) = match g.as_str() {
            otx_tweaks::engine::SAVER => (PlanKind::PowerSaver, "Power saver"),
            otx_tweaks::engine::BALANCED => (PlanKind::Balanced, "Balanced"),
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => (PlanKind::High, "High performance"),
            "e9a42b02-d5df-448d-aa00-03f14749eb61" => (PlanKind::Ultimate, "Ultimate Performance"),
            _ => (PlanKind::Other, "Custom plan"),
        };
        f.power.plan = Some(kind);
        f.power.plan_name = Some(name.into());
    }
}

// --- Gathering ------------------------------------------------------------------------------------

/// Machine-wide facts. Every source is read-only; a source that fails leaves its facts unknown.
pub fn gather(state: &CoreState, deep: bool) -> Facts {
    let mut f = Facts {
        now_unix: crate::process::now_unix(),
        ..Default::default()
    };
    let _ = state.platform.with_tweaks(&mut |sys| {
        registry_facts(sys, &mut f);
        Ok(())
    });
    if real_sources() {
        // The CIM queries (one PowerShell process) are the slowest part; run them alongside the rest.
        let cim = std::thread::spawn(win::run_cim);
        if let Ok(p) = otx_sysinfo::power_info() {
            f.power.laptop = Some(p.form_factor == otx_protocol::FormFactor::Laptop);
            f.power.on_battery = Some(p.on_battery);
        }
        f.power.modern_standby = win::modern_standby();
        f.security.uefi = win::uefi();
        if let Ok(os) = otx_sysinfo::os_info() {
            f.security.windows_name = Some(os.name);
            f.security.windows_build = Some(os.build);
            f.security.display_version = os.display_version;
        }
        let hosts =
            std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join(r"System32\drivers\etc\hosts");
        if let Ok(t) = std::fs::read_to_string(hosts) {
            f.leftovers.hosts_update_blocks = hosts_update_blocks(&t);
        }
        f.leftovers.useplatformclock = state.platform.bcd_platformclock_get().ok().map(|v| v.is_some());
        // Machine-wide Run entries; the app adds the user's own.
        f.drivers.startup_apps = Some(state.system_info().startup_apps_machine);
        dns_facts(state, &mut f);
        if let Ok(Ok(v)) = cim.join() {
            apply_cim(&v, &mut f);
        }
    }
    if f.power.modern_standby == Some(true) {
        f.power.power_mode = state.platform.power_mode_get(true).map(|g| match g.as_str() {
            crate::power_mode::BEST_EFFICIENCY => PowerModeKind::BestEfficiency,
            crate::power_mode::BEST_PERFORMANCE => PowerModeKind::BestPerformance,
            _ => PowerModeKind::Balanced,
        });
    }
    if f.leftovers.useplatformclock.is_none() {
        f.leftovers.useplatformclock = state.platform.bcd_platformclock_get().ok().map(|v| v.is_some());
    }
    if f.leftovers.bitlocker_os.is_none() {
        f.leftovers.bitlocker_os = state.platform.bitlocker_os();
    }
    if deep {
        f.latency = crate::etw::dpc_trace(if cfg!(test) { 5 } else { 60 });
    }
    f
}

/// Unit tests use only the fake platform; the CI scan test (`OTX_REAL_SCAN=1`) reads the real PC.
pub(crate) fn real_sources() -> bool {
    !cfg!(test) || std::env::var("OTX_REAL_SCAN").as_deref() == Ok("1")
}

/// Custom DNS servers on the primary adapter, and whether they answer.
fn dns_facts(state: &CoreState, f: &mut Facts) {
    let Some(adapter) = otx_sysinfo::primary_adapter_guid() else {
        return;
    };
    let Ok(v4) = state.platform.dns_get(&adapter, false) else { return };
    let servers: Vec<String> = v4.split([',', ' ']).filter(|s| !s.is_empty()).map(Into::into).collect();
    if servers.is_empty() {
        return;
    }
    // Any reply from any server counts; only several silent attempts make it "not answering".
    let answers = (0..2).any(|_| {
        servers.iter().filter_map(|s| s.parse().ok()).any(|ip| {
            let b = otx_net::dns::benchmark(ip, 3, std::time::Duration::from_millis(1500));
            !b.samples.is_empty()
        })
    });
    f.leftovers.dns_servers = servers;
    f.leftovers.dns_responding = Some(answers);
}

// --- Repairs --------------------------------------------------------------------------------------

fn manifest_id(r: RepairId) -> Option<&'static str> {
    Some(match r {
        RepairId::Trim => "repair-trim",
        RepairId::Pagefile => "repair-pagefile",
        RepairId::Wuauserv => "repair-wuauserv",
        RepairId::PowerSaver => "repair-power-saver",
        _ => return None,
    })
}

fn done(changes: Vec<String>, change_id: Option<String>, dry_run: bool) -> Result<Response, ActionError> {
    Ok(Response::Action(ActionResult {
        dry_run,
        changes,
        change_id,
    }))
}

pub fn repair(state: &CoreState, id: RepairId, dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    let r = otx_checkup::repair(id);
    if r.user_scope {
        return Err(err(ErrorCode::NotAllowed, "this repair is applied by the app in your session"));
    }
    let dry = dry_run || state.dry_run;
    if id == RepairId::DnsAuto {
        return crate::boost::set_dns(state, &[], dry);
    }
    if let Some(mid) = manifest_id(id) {
        let m = otx_tweaks::find(mid).ok_or_else(|| err(ErrorCode::Internal, "repair manifest missing"))?;
        let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
        return apply_manifest(state, &m, &mut j, ChangeScope::Repair, dry);
    }
    match id {
        RepairId::TcpAutotuning => {
            let prev = state.platform.tcp_autotuning_get().map_err(|e| err(ErrorCode::Unsupported, e))?;
            if !TCP_LEVELS.contains(&prev.as_str()) {
                return Err(err(ErrorCode::Unsupported, format!("unexpected auto-tuning level {prev:?}")));
            }
            let changes = vec![format!("TCP receive window auto-tuning: {prev} → normal")];
            if dry || prev == "normal" {
                return done(changes, None, true);
            }
            let entry = record(state, &r.title, &changes, RevertOp::TcpAutotuning { level: prev })?;
            match state.platform.tcp_autotuning_set("normal") {
                Ok(()) => done(changes, Some(entry), false),
                Err(e) => forget(state, &entry, e),
            }
        }
        RepairId::Platformclock => {
            // 3.2: only with BitLocker known to be off, always after a restore point, reboot flagged.
            if state.platform.bitlocker_os() != Some(false) {
                return Err(err(
                    ErrorCode::NotAllowed,
                    "BitLocker protects the system drive (or its state is unknown), so OTX shows the steps instead of changing the boot configuration.",
                ));
            }
            let prev = state.platform.bcd_platformclock_get().map_err(|e| err(ErrorCode::Unsupported, e))?;
            let Some(prev) = prev else {
                return done(vec!["useplatformclock is not set; nothing to change".into()], None, true);
            };
            let changes = vec![format!("Boot configuration: useplatformclock {prev} → (Windows default, not set)")];
            if dry {
                return done(changes, None, true);
            }
            let rp = state.platform.restore_point("OTX.GNG: before boot configuration repair");
            if matches!(rp, RestorePoint::ProtectionOff | RestorePoint::Failed(_)) {
                return Err(err(
                    ErrorCode::Unsupported,
                    format!(
                        "{} A restore point is required before changing the boot configuration.",
                        restore_point_message(&rp)
                    ),
                ));
            }
            let entry = record(state, &r.title, &changes, RevertOp::BcdPlatformClock { value: Some(prev) })?;
            match state.platform.bcd_platformclock_set(None) {
                Ok(()) => {
                    let mut c = changes;
                    c.push(restore_point_message(&rp));
                    c.push("Takes effect after a restart".into());
                    done(c, Some(entry), false)
                }
                Err(e) => forget(state, &entry, e),
            }
        }
        _ => Err(err(ErrorCode::NotAllowed, "unknown repair")),
    }
}

fn record(state: &CoreState, title: &str, changes: &[String], revert: RevertOp) -> Result<String, ActionError> {
    let id = crate::server::random_hex(8);
    state
        .journal
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .record(Entry {
            id: id.clone(),
            created_unix: crate::process::now_unix(),
            title: title.into(),
            detail: changes.join("; "),
            scope: ChangeScope::Repair,
            revert,
        })
        .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
    Ok(id)
}

fn forget(state: &CoreState, entry: &str, e: String) -> Result<Response, ActionError> {
    let _ = state.journal.lock().unwrap_or_else(|p| p.into_inner()).forget(entry);
    Err(err(ErrorCode::Internal, e))
}

// --- Windows implementation -----------------------------------------------------------------------

/// Real system access (read-only, except the two repair commands).
pub mod win {
    use serde_json::Value;
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// Absolute System32 paths only: the Core runs as SYSTEM and never resolves tools via PATH.
    fn system32(exe: &str) -> PathBuf {
        PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
            .join("System32")
            .join(exe)
    }

    fn run(mut cmd: Command, stdin: Option<&str>, timeout: Duration) -> Result<String, String> {
        cmd.creation_flags(CREATE_NO_WINDOW)
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(input.as_bytes()).map_err(|e| e.to_string())?;
        }
        let mut out = child.stdout.take().ok_or("no stdout")?;
        let reader = std::thread::spawn(move || {
            let mut s = Vec::new();
            let _ = std::io::Read::read_to_end(&mut out, &mut s);
            s
        });
        let deadline = Instant::now() + timeout;
        let status = loop {
            if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
                break st;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                return Err("timed out".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let bytes = reader.join().unwrap_or_default();
        if !status.success() {
            return Err(format!("exit code {:?}", status.code()));
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The script goes in as one `-Command` argument (stdin would run it line by line and break
    /// multi-line blocks). Scripts contain no double quotes, so argument quoting can't alter them.
    fn powershell(script: &str, timeout: Duration) -> Result<String, String> {
        if script.contains('"') {
            return Err("internal: PowerShell scripts must not contain double quotes".into());
        }
        let mut c = Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"));
        c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]);
        run(c, None, timeout)
    }

    /// Read-only CIM queries. Each block is independent: a failing query yields null.
    const CIM_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$o = [ordered]@{}
function Q($n, [scriptblock]$b) { try { $o[$n] = & $b } catch { $o[$n] = $null } }
Q 'memory' { @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object { @{ capacity = [int64]$_.Capacity; configured = [int]$_.ConfiguredClockSpeed; speed = [int]$_.Speed; part = ([string]$_.PartNumber).Trim() } }) }
Q 'chassis' { @((Get-CimInstance Win32_SystemEnclosure).ChassisTypes | ForEach-Object { [int]$_ }) }
Q 'volumes' { $sys = $env:SystemDrive; @(Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' } | ForEach-Object {
    $l = [string]$_.DriveLetter; $pd = $null
    try { $n = (Get-Partition -DriveLetter $l).DiskNumber; $pd = Get-PhysicalDisk | Where-Object { [string]$_.DeviceId -eq [string]$n } | Select-Object -First 1 } catch {}
    @{ letter = ($l + ':'); size = [int64]$_.Size; free = [int64]$_.SizeRemaining; system = (($l + ':') -eq $sys);
       media = $(if ($pd) { [string]$pd.MediaType } else { $null }); health = $(if ($pd) { [string]$pd.HealthStatus } else { $null }) } }) }
Q 'gpus' { @(Get-CimInstance Win32_VideoController | ForEach-Object { @{ name = [string]$_.Name; version = [string]$_.DriverVersion; date = $(if ($_.DriverDate) { ([DateTimeOffset]$_.DriverDate).ToUnixTimeSeconds() } else { $null }) } }) }
Q 'tpm' { $t = Get-Tpm; $w = $null; try { $w = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftTpm -ClassName Win32_Tpm } catch {}
    @{ present = [bool]$t.TpmPresent; ready = [bool]$t.TpmReady; version = $(if ($w) { ([string]$w.SpecVersion).Split(',')[0].Trim() } else { $null }) } }
Q 'deviceGuard' { $d = Get-CimInstance -Namespace root/Microsoft/Windows/DeviceGuard -ClassName Win32_DeviceGuard
    @{ vbs = [int]$d.VirtualizationBasedSecurityStatus; running = @($d.SecurityServicesRunning | ForEach-Object { [int]$_ }); available = @($d.AvailableSecurityProperties | ForEach-Object { [int]$_ }) } }
Q 'bitlocker' { $v = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter ('DriveLetter=''' + $env:SystemDrive + ''''); if ($v) { [int]$v.ProtectionStatus } else { 0 } }
Q 'tcpAutotuning' { [int](Get-CimInstance -Namespace root/StandardCimv2 -ClassName MSFT_NetTCPSetting -Filter 'SettingName=''Internet''').AutoTuningLevelLocal }
Q 'netAdapter' { $a = Get-NetAdapter -Physical | Where-Object { $_.Status -eq 'Up' } | Sort-Object -Property ifIndex | Select-Object -First 1
    $adv = @(Get-NetAdapterAdvancedProperty -Name $a.Name -AllProperties | Where-Object { $_.RegistryKeyword -match 'Offload|LsoV|Rsc' })
    @{ name = [string]$a.DriverDescription; version = [string]$a.DriverVersionString;
       date = $(try { ([DateTimeOffset][datetime]::Parse($a.DriverDate, [Globalization.CultureInfo]::InvariantCulture)).ToUnixTimeSeconds() } catch { $null });
       offloadsAllOff = $(if ($adv.Count -gt 0) { -not ($adv | Where-Object { [string]($_.RegistryValue | Select-Object -First 1) -ne '0' }) } else { $null }) } }
$o | ConvertTo-Json -Depth 4 -Compress
"#;

    pub fn run_cim() -> Result<Value, String> {
        let out = powershell(CIM_SCRIPT, Duration::from_secs(40))?;
        serde_json::from_str(out.trim()).map_err(|e| e.to_string())
    }

    pub fn tcp_autotuning_get() -> Result<String, String> {
        let out = powershell(
            "[int](Get-CimInstance -Namespace root/StandardCimv2 -ClassName MSFT_NetTCPSetting -Filter 'SettingName=''Internet''').AutoTuningLevelLocal",
            Duration::from_secs(20),
        )?;
        out.trim()
            .parse::<i64>()
            .ok()
            .and_then(super::tcp_level_name)
            .map(Into::into)
            .ok_or_else(|| format!("unexpected output {out:?}"))
    }

    pub fn tcp_autotuning_set(level: &str) -> Result<(), String> {
        if !super::TCP_LEVELS.contains(&level) {
            return Err(format!("unknown level {level}"));
        }
        let mut c = Command::new(system32("netsh.exe"));
        c.args(["interface", "tcp", "set", "global", &format!("autotuninglevel={level}")]);
        run(c, None, Duration::from_secs(20)).map(|_| ())
    }

    pub fn bcd_platformclock_get() -> Result<Option<String>, String> {
        let mut c = Command::new(system32("bcdedit.exe"));
        c.args(["/enum", "{current}"]);
        let out = run(c, None, Duration::from_secs(20))?;
        if !out.contains('{') {
            return Err("unexpected bcdedit output".into());
        }
        Ok(super::parse_bcd(&out))
    }

    pub fn bcd_platformclock_set(value: Option<&str>) -> Result<(), String> {
        let mut c = Command::new(system32("bcdedit.exe"));
        match value {
            None => c.args(["/deletevalue", "{current}", "useplatformclock"]),
            Some(v) if super::BCD_BOOLS.contains(&v) => c.args(["/set", "{current}", "useplatformclock", v]),
            Some(v) => return Err(format!("refusing BCD value {v:?}")),
        };
        run(c, None, Duration::from_secs(20)).map(|_| ())
    }

    pub fn bitlocker_os() -> Option<bool> {
        let out = powershell(
            "$v = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter ('DriveLetter=''' + $env:SystemDrive + ''''); if ($v) { [int]$v.ProtectionStatus } else { 0 }",
            Duration::from_secs(20),
        )
        .ok()?;
        out.trim().parse::<i64>().ok().map(|v| v == 1)
    }

    pub fn modern_standby() -> Option<bool> {
        use windows::Win32::System::Power::{CallNtPowerInformation, SystemPowerCapabilities, SYSTEM_POWER_CAPABILITIES};
        let mut caps = SYSTEM_POWER_CAPABILITIES::default();
        // SAFETY: output buffer is a correctly sized SYSTEM_POWER_CAPABILITIES.
        let st = unsafe {
            CallNtPowerInformation(
                SystemPowerCapabilities,
                None,
                0,
                Some(&mut caps as *mut _ as *mut core::ffi::c_void),
                std::mem::size_of::<SYSTEM_POWER_CAPABILITIES>() as u32,
            )
        };
        st.is_ok().then_some(caps.AoAc)
    }

    pub fn uefi() -> Option<bool> {
        use windows::Win32::System::SystemInformation::{FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType, FIRMWARE_TYPE};
        let mut t = FIRMWARE_TYPE::default();
        // SAFETY: writes one FIRMWARE_TYPE.
        unsafe { GetFirmwareType(&mut t) }.ok()?;
        if t == FirmwareTypeUefi {
            Some(true)
        } else if t == FirmwareTypeBios {
            Some(false)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::FakePlatform;
    use otx_tweaks::model::StartType;

    #[test]
    fn parsers() {
        assert_eq!(tcp_level_name(3), Some("normal"));
        assert_eq!(tcp_level_name(0), Some("disabled"));
        assert_eq!(tcp_level_name(9), None);
        let bcd = "Windows Boot Loader\n-------------------\nidentifier              {current}\nuseplatformclock        Yes\nnx                      OptIn\n";
        assert_eq!(parse_bcd(bcd), Some("yes".into()));
        assert_eq!(parse_bcd("identifier {current}\nnx OptIn"), None);
        assert_eq!(parse_paging_files(&[]), PageFile::Disabled);
        assert_eq!(parse_paging_files(&["?:\\pagefile.sys".into()]), PageFile::SystemManaged);
        assert_eq!(parse_paging_files(&["C:\\pagefile.sys 0 0".into()]), PageFile::SystemManaged);
        assert_eq!(
            parse_paging_files(&["C:\\pagefile.sys 1024 4096".into()]),
            PageFile::Custom { mb: 4096 }
        );
        let hosts =
            "# comment\n127.0.0.1 localhost\n0.0.0.0 windowsupdate.microsoft.com download.windowsupdate.com # block\n0.0.0.0 example.com\n";
        assert_eq!(
            hosts_update_blocks(hosts),
            vec!["windowsupdate.microsoft.com", "download.windowsupdate.com"]
        );
        assert_eq!(chassis_desktop(&[3]), Some(true));
        assert_eq!(chassis_desktop(&[10]), Some(false));
        assert_eq!(chassis_desktop(&[2]), None);
    }

    #[test]
    fn cim_json_fills_facts() {
        let v: Value = serde_json::from_str(
            r#"{
            "memory": [{"capacity": 8589934592, "configured": 2133, "speed": 2133, "part": "CMK16GX4M2B3200C16 "}],
            "chassis": [3],
            "volumes": [{"letter": "C:", "size": 500000000000, "free": 20000000000, "media": "SSD", "health": "Healthy", "system": true},
                        {"letter": "D:", "size": 2000000000000, "free": 900000000000, "media": "HDD", "health": "Warning", "system": false}],
            "gpus": [{"name": "Intel(R) UHD Graphics 770", "version": "31.0.101.4502", "date": 1700000000},
                     {"name": "NVIDIA GeForce RTX 4070", "version": "32.0.15.6094", "date": 1720000000},
                     {"name": "Microsoft Basic Display Adapter", "version": null, "date": null}],
            "tpm": {"present": true, "ready": true, "version": "2.0"},
            "deviceGuard": {"vbs": 2, "running": [2], "available": [1, 2, 3, 5]},
            "bitlocker": 0,
            "tcpAutotuning": 0,
            "netAdapter": {"name": "Realtek PCIe 2.5GbE", "version": "10.62", "date": 1600000000, "offloadsAllOff": false}
        }"#,
        )
        .unwrap();
        let mut f = Facts::default();
        apply_cim(&v, &mut f);
        assert_eq!(f.memory.modules[0].capacity_mb, 8192);
        assert_eq!(f.memory.modules[0].part_number.as_deref(), Some("CMK16GX4M2B3200C16"));
        assert_eq!(f.display.desktop, Some(true));
        assert_eq!(f.storage.volumes[1].media, Media::Hdd);
        assert_eq!(f.storage.volumes[1].health, Some(DriveHealth::Warning));
        assert_eq!(f.drivers.gpu.len(), 2);
        assert!(f.drivers.gpu[0].name.contains("NVIDIA"), "discrete first");
        assert_eq!(f.security.hvci_running, Some(true));
        assert_eq!(f.security.dma_protection, Some(true));
        assert_eq!(f.leftovers.bitlocker_os, Some(false));
        assert_eq!(f.leftovers.tcp_autotuning.as_deref(), Some("disabled"));
        assert_eq!(f.leftovers.offloads_all_off, Some(false));
        // One module and one chassis type arrive unrolled (not as arrays).
        let mut one = Facts::default();
        apply_cim(
            &serde_json::json!({"memory": {"capacity": 17179869184u64, "configured": 5600, "speed": 5600, "part": "M425R2GA3EB0-CWMOL"}, "chassis": 10}),
            &mut one,
        );
        assert_eq!(one.memory.modules.len(), 1);
        assert_eq!(one.memory.modules[0].configured_mts, Some(5600));
        assert_eq!(one.display.desktop, Some(false));
        // Null everywhere (a VM with no CIM providers) leaves everything unknown.
        let mut g = Facts::default();
        apply_cim(&serde_json::json!({"memory": null, "tpm": null, "tcpAutotuning": null}), &mut g);
        assert_eq!(g, Facts::default());
    }

    fn state_with(p: FakePlatform) -> (CoreState, std::sync::Arc<FakePlatform>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let j = crate::journal::Journal::open(dir.path()).unwrap();
        let p = std::sync::Arc::new(p);
        let st = CoreState::new(
            otx_protocol::CoreMode::Console,
            true,
            false,
            false,
            false,
            Default::default(),
            dir.path().into(),
            0,
            j,
        )
        .with_platform(p.clone());
        (st, p, dir)
    }

    #[test]
    fn registry_facts_from_the_fake() {
        let p = FakePlatform::default();
        {
            let g = p.tweaks.lock().unwrap();
            let sys = g.0.as_ref().unwrap();
            use otx_tweaks::Sys;
            sys.reg_set(
                Root::Hklm,
                r"SYSTEM\CurrentControlSet\Control\FileSystem",
                "DisableDeleteNotification",
                &RegValue::Dword(1),
            )
            .unwrap();
            sys.reg_set(
                Root::Hklm,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
                "PagingFiles",
                &RegValue::MultiSz(vec![]),
            )
            .unwrap();
            sys.services.borrow_mut().insert("wuauserv".into(), StartType::Disabled);
            *sys.scheme.borrow_mut() = otx_tweaks::engine::SAVER.into();
        }
        p.state.lock().unwrap().platformclock = Some("yes".into());
        let (st, _fp, _d) = state_with(p);
        let f = gather(&st, false);
        assert_eq!(f.storage.trim_enabled, Some(false));
        assert_eq!(f.memory.page_file, Some(PageFile::Disabled));
        assert_eq!(f.leftovers.wuauserv_start.as_deref(), Some("disabled"));
        assert_eq!(f.power.plan, Some(PlanKind::PowerSaver));
        assert_eq!(f.leftovers.useplatformclock, Some(true));
        // The facts produce the expected repairs end to end.
        let v = otx_checkup::evaluate(&f);
        for id in [
            "storage.trim",
            "memory.pagefile",
            "leftovers.wuauserv",
            "power.plan",
            "leftovers.platformclock",
        ] {
            assert_eq!(v.iter().find(|x| x.id == id).unwrap().status, CheckStatus::Problem, "{id}");
        }
    }

    /// Every machine repair: dry run changes nothing; apply is journaled as a Repair; undo
    /// restores the exact broken state.
    #[test]
    fn machine_repairs_round_trip() {
        let p = FakePlatform::default();
        {
            let g = p.tweaks.lock().unwrap();
            let sys = g.0.as_ref().unwrap();
            use otx_tweaks::Sys;
            sys.reg_set(
                Root::Hklm,
                r"SYSTEM\CurrentControlSet\Control\FileSystem",
                "DisableDeleteNotification",
                &RegValue::Dword(1),
            )
            .unwrap();
            sys.services.borrow_mut().insert("wuauserv".into(), StartType::Disabled);
        }
        {
            let mut s = p.state.lock().unwrap();
            s.tcp_autotuning = Some("disabled".into());
            s.platformclock = Some("yes".into());
            s.bitlocker = Some(false);
        }
        let (st, fp, _d) = state_with(p);
        let fake = || fp.clone();
        let before = fake().snapshot();
        let facts_before = gather(&st, false);
        for id in [
            RepairId::Trim,
            RepairId::Wuauserv,
            RepairId::TcpAutotuning,
            RepairId::Platformclock,
            RepairId::PowerSaver,
            RepairId::Pagefile,
        ] {
            repair(&st, id, true).unwrap();
        }
        assert_eq!(fake().snapshot(), before, "dry run changed something");
        assert_eq!(
            gather(&st, false),
            Facts {
                now_unix: gather(&st, false).now_unix,
                ..facts_before.clone()
            }
        );

        for id in [RepairId::Trim, RepairId::Wuauserv, RepairId::TcpAutotuning, RepairId::Platformclock] {
            repair(&st, id, false).unwrap_or_else(|e| panic!("{id:?}: {}", e.message));
        }
        let after = gather(&st, false);
        assert_eq!(after.storage.trim_enabled, Some(true));
        assert_eq!(after.leftovers.wuauserv_start.as_deref(), Some("manual"));
        assert_eq!(fake().snapshot().tcp_autotuning.as_deref(), Some("normal"));
        assert_eq!(after.leftovers.useplatformclock, Some(false));
        assert!(
            !fake().state.lock().unwrap().restore_points.is_empty(),
            "BCD repair needs a restore point"
        );
        {
            let j = st.journal.lock().unwrap();
            assert_eq!(j.entries().len(), 4);
            assert!(j.entries().iter().all(|e| e.scope == ChangeScope::Repair));
        }
        // Undo each repair on its own (Repair entries aren't in "Revert everything").
        let mut j = st.journal.lock().unwrap();
        let (ok, failed) = j.revert_where(&st.reverter(), |_| true).unwrap();
        assert_eq!((ok, failed), (4, 0));
        drop(j);
        let undone = gather(&st, false);
        assert_eq!(undone.storage.trim_enabled, Some(false));
        // Undo never switches Windows Update off again: Disabled comes back as Manual (D-v3-32).
        assert_eq!(undone.leftovers.wuauserv_start.as_deref(), Some("manual"));
        assert_eq!(fake().snapshot().tcp_autotuning.as_deref(), Some("disabled"));
        assert_eq!(fake().snapshot().platformclock.as_deref(), Some("yes"));
    }

    #[test]
    fn bcd_repair_refuses_with_bitlocker_or_without_restore_point() {
        for (bitlocker, rp, ok) in [
            (Some(true), RestorePoint::Created, false),
            (None, RestorePoint::Created, false),
            (Some(false), RestorePoint::ProtectionOff, false),
            (Some(false), RestorePoint::TooSoon, true),
        ] {
            let p = FakePlatform::default();
            {
                let mut s = p.state.lock().unwrap();
                s.platformclock = Some("yes".into());
                s.bitlocker = bitlocker;
            }
            *p.next_restore_point.lock().unwrap() = rp.clone();
            let (st, fp, _d) = state_with(p);
            assert_eq!(repair(&st, RepairId::Platformclock, false).is_ok(), ok, "{bitlocker:?} {rp:?}");
            assert_eq!(fp.snapshot().platformclock.is_none(), ok);
        }
    }

    #[test]
    fn user_repairs_and_safe_mode_are_refused() {
        let (st, _fp, _d) = state_with(FakePlatform::default());
        for id in [RepairId::GameMode, RepairId::WindowedOptimizations, RepairId::RefreshRate] {
            assert_eq!(repair(&st, id, false).unwrap_err().code, ErrorCode::NotAllowed);
        }
    }

    #[test]
    fn tampered_journal_values_are_refused() {
        let (st, _fp, _d) = state_with(FakePlatform::default());
        use crate::journal::Reverter;
        let r = st.reverter();
        assert!(r
            .revert(&RevertOp::TcpAutotuning {
                level: "normal & calc".into()
            })
            .is_err());
        assert!(r
            .revert(&RevertOp::BcdPlatformClock {
                value: Some("yes /set x".into())
            })
            .is_err());
        assert!(r.revert(&RevertOp::BcdPlatformClock { value: None }).is_ok());
    }

    /// Step 7 "Done when": a full scan on a CI runner completes without errors. Read-only, but it
    /// starts PowerShell, bcdedit and a kernel trace, so it runs only with `OTX_REAL_SCAN=1` (CI).
    #[test]
    fn checkup_full_scan_on_this_machine() {
        if !real_sources() {
            eprintln!("skipped: set OTX_REAL_SCAN=1 to scan this PC (read-only)");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let j = crate::journal::Journal::open(dir.path()).unwrap();
        let st = CoreState::new(
            otx_protocol::CoreMode::Console,
            true,
            false,
            true,
            true,
            Default::default(),
            dir.path().into(),
            0,
            j,
        );
        let t = std::time::Instant::now();
        let f = gather(&st, true);
        let v = otx_checkup::evaluate(&f);
        for x in &v {
            eprintln!("{:?} {:<28} {:<10?} {}", x.category, x.id, x.status, x.value);
        }
        eprintln!(
            "latency: ran={} error={:?} drivers={:?}",
            f.latency.ran,
            f.latency.error,
            f.latency.drivers.iter().take(3).collect::<Vec<_>>()
        );
        eprintln!("scan took {:?}", t.elapsed());
        assert!(f.security.windows_build.is_some(), "basic facts were read");
        assert!(f.power.plan.is_some() || f.power.modern_standby == Some(true));
        assert!(v.iter().any(|x| x.id == "latency.dpc"));
        assert!(st.journal.lock().unwrap().entries().is_empty(), "a scan never changes anything");
    }
}
