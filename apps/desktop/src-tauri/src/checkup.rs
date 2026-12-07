//! PC Checkup in the app (Step 7): per-user facts (Game Mode, windowed-game optimizations,
//! displays, Wi-Fi, temporary files, running tools), merged with the Core's machine facts, and
//! the per-user repairs. Machine-wide repairs go to the Core.

use crate::AppState;
use otx_checkup::*;
use otx_protocol::{ActionResult, Request, Response};
use otx_tweaks::model::{Op, RegValue, Root};
use otx_tweaks::{win::WinSys, Scope, Sys};
use std::time::{Duration, Instant};

const GAMEBAR_KEY: &str = r"Software\Microsoft\GameBar";
const DX_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const DX_VALUE: &str = "DirectXUserGlobalSettings";
const DX_SWAP: &str = "SwapEffectUpgradeEnable";
const WINDOWED_LEDGER_ID: &str = "repair-windowed-optimizations";

/// Value of one entry in the `DirectXUserGlobalSettings` string ("Key=Value;Key=Value;").
pub fn dx_get(s: &str, key: &str) -> Option<String> {
    s.split(';').find_map(|e| {
        let (k, v) = e.split_once('=')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim().to_string())
    })
}

/// Sets one entry and keeps every other entry and their order (Appendix A: "preserve its other
/// entries").
pub fn dx_set(s: &str, key: &str, value: &str) -> String {
    let mut found = false;
    let mut parts: Vec<String> = s
        .split(';')
        .filter(|e| !e.trim().is_empty())
        .map(|e| match e.split_once('=') {
            Some((k, _)) if k.trim().eq_ignore_ascii_case(key) => {
                found = true;
                format!("{key}={value}")
            }
            _ => e.to_string(),
        })
        .collect();
    if !found {
        parts.push(format!("{key}={value}"));
    }
    format!("{};", parts.join(";"))
}

/// Tools that change the same settings as OTX (process name → display name).
const OPTIMIZERS: &[(&str, &str)] = &[
    ("razercortex.exe", "Razer Cortex"),
    ("wisegameboost.exe", "Wise Game Booster"),
    ("wisegamebooster.exe", "Wise Game Booster"),
    ("asc.exe", "Advanced SystemCare"),
    ("processlasso.exe", "Process Lasso"),
    ("gamefire.exe", "Game Fire"),
    ("ccleaner64.exe", "CCleaner"),
    ("ccleaner.exe", "CCleaner"),
];
const OVERLAYS: &[(&str, &str)] = &[
    ("rtss.exe", "RivaTuner Statistics Server"),
    ("nvidia overlay.exe", "NVIDIA overlay"),
    ("discord.exe", "Discord (its in-game overlay may be on)"),
    ("overwolf.exe", "Overwolf"),
    ("msiafterburner.exe", "MSI Afterburner"),
];

pub fn running_tools(names: &[String]) -> (Vec<String>, Vec<String>) {
    let pick = |list: &[(&str, &str)]| {
        let mut out: Vec<String> = Vec::new();
        for (exe, label) in list {
            if names.iter().any(|n| n.eq_ignore_ascii_case(exe)) && !out.iter().any(|o| o == label) {
                out.push((*label).to_string());
            }
        }
        out
    };
    (pick(OPTIMIZERS), pick(OVERLAYS))
}

/// Games whose install folder is on a hard drive.
pub fn games_on_hdd(games: &[(String, String)], volumes: &[Volume]) -> Vec<String> {
    let hdd: Vec<String> = volumes
        .iter()
        .filter(|v| v.media == Media::Hdd)
        .map(|v| v.letter.to_ascii_uppercase())
        .collect();
    let mut out: Vec<String> = games
        .iter()
        .filter(|(_, path)| path.len() >= 2 && hdd.contains(&path[..2].to_ascii_uppercase()))
        .map(|(name, _)| name.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Size of a folder tree, bounded in files and time (a huge %TEMP% must not stall the scan).
fn folder_size(dir: &std::path::Path) -> Option<u64> {
    let start = Instant::now();
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0u32;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 200_000 || start.elapsed() > Duration::from_secs(3) {
                return Some(total);
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() && !md.is_symlink() {
                stack.push(e.path());
            } else {
                total += md.len();
            }
        }
    }
    Some(total)
}

fn user_facts() -> Facts {
    let mut f = Facts::default();
    let sys = WinSys { scope: Scope::User };
    // Game Mode is on by default; only an explicit 0 turns it off.
    f.power.game_mode = match sys.reg_get(Root::Hkcu, GAMEBAR_KEY, "AutoGameModeEnabled") {
        Ok(Some(RegValue::Dword(d))) => Some(d != 0),
        Ok(None) => Some(true),
        _ => None,
    };
    f.power.windowed_optimizations = match sys.reg_get(Root::Hkcu, DX_KEY, DX_VALUE) {
        Ok(Some(RegValue::Sz(s))) => Some(dx_get(&s, DX_SWAP).as_deref() == Some("1")),
        Ok(None) => Some(false),
        _ => None,
    };
    let gpus = otx_sysinfo::gpu_info().unwrap_or_default();
    f.display.discrete_gpu = (!gpus.is_empty()).then(|| gpus.iter().any(|g| !g.integrated));
    f.display.displays = win::displays(&gpus);
    if let Ok(Some(n)) = otx_sysinfo::network_info() {
        f.network.link = Some(match n.kind {
            otx_protocol::LinkKind::Ethernet => NetLink::Ethernet,
            otx_protocol::LinkKind::Wifi => NetLink::WiFi,
            _ => NetLink::Other,
        });
        if f.network.link == Some(NetLink::WiFi) {
            let (band, signal) = win::wifi();
            f.network.wifi_band = band;
            f.network.wifi_signal = signal;
        }
    }
    if let Some(t) = std::env::var_os("TEMP") {
        f.storage.temp_bytes = folder_size(std::path::Path::new(&t));
    }
    if let Ok(ps) = otx_monitor::nt::processes() {
        let names: Vec<String> = ps.iter().map(|p| p.name.clone()).collect();
        let (opt, ov) = running_tools(&names);
        f.drivers.other_optimizers = opt;
        f.drivers.overlays = ov;
    }
    f
}

#[tauri::command]
pub async fn checkup_run(
    state: tauri::State<'_, AppState>,
    deep: bool,
    bufferbloat_grade: Option<String>,
) -> Result<CheckupReport, String> {
    let started = Instant::now();
    let user = tokio::task::spawn_blocking(user_facts);
    let core = state
        .core
        .call_long(Request::GetCheckupFacts { deep }, Duration::from_secs(if deep { 120 } else { 45 }))
        .await;
    let mut f = match core {
        Ok(Response::CheckupFacts(f)) => *f,
        _ => Facts::default(),
    };
    if deep && !f.latency.ran && f.latency.error.is_none() {
        f.latency.error = Some("needs the OTX.GNG Core service, which is not running".into());
    }
    let user = user.await.map_err(|e| e.to_string())?;
    let machine_startup = f.drivers.startup_apps.take();
    f.merge(user);
    // Startup apps: the Core counts machine-wide entries, the app adds the user's own.
    f.drivers.startup_apps = Some(machine_startup.unwrap_or(0) + otx_sysinfo::startup_apps_current_user());
    if f.network.bufferbloat_grade.is_none() {
        f.network.bufferbloat_grade = bufferbloat_grade.filter(|g| g.len() <= 2);
    }
    if f.now_unix == 0 {
        f.now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
    }
    let games: Vec<(String, String)> = state
        .library
        .games
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .map(|g| (g.name.clone(), g.install_path.clone()))
        .collect();
    f.storage.games_on_hdd = games_on_hdd(&games, &f.storage.volumes);
    let findings = evaluate(&f);
    Ok(CheckupReport {
        finished_unix: f.now_unix,
        deep,
        duration_ms: started.elapsed().as_millis() as u64,
        findings,
        facts: f,
        repairs: otx_checkup::repairs(),
    })
}

#[tauri::command]
pub async fn checkup_repair(state: tauri::State<'_, AppState>, repair: RepairId, dry_run: bool) -> Result<ActionResult, String> {
    let r = otx_checkup::repair(repair);
    if !r.user_scope {
        return match state.core.call(Request::CheckupRepair { repair, dry_run }).await {
            Ok(Response::Action(a)) => Ok(a),
            Ok(_) => Err("unexpected reply from the Core".into()),
            Err(e) if e.link != otx_protocol::CoreLink::Connected => {
                Err("Needs the OTX.GNG Core service, which is not running (General Settings → Core service).".into())
            }
            Err(e) => Err(e.message),
        };
    }
    tokio::task::spawn_blocking(move || {
        let sys = WinSys { scope: Scope::User };
        let (ledger_id, ops) = match repair {
            RepairId::GameMode => {
                let m = otx_tweaks::find("repair-game-mode").ok_or("repair missing")?;
                (m.id, m.ops)
            }
            RepairId::WindowedOptimizations => {
                let cur = match sys.reg_get(Root::Hkcu, DX_KEY, DX_VALUE)? {
                    Some(RegValue::Sz(s)) => s,
                    _ => String::new(),
                };
                let ops = vec![Op::Reg {
                    root: Root::Hkcu,
                    key: DX_KEY.into(),
                    name: DX_VALUE.into(),
                    value: RegValue::Sz(dx_set(&cur, DX_SWAP, "1")),
                }];
                (WINDOWED_LEDGER_ID.to_string(), ops)
            }
            _ => return Err("This repair runs with the keep-or-revert countdown.".to_string()),
        };
        if dry_run {
            let m = otx_tweaks::Manifest {
                id: ledger_id,
                scope: Scope::User,
                title: r.title.clone(),
                requires_reboot: false,
                in_high_performance: false,
                unsupported: None,
                ops,
            };
            let a = otx_tweaks::apply(&m, &sys, true)?;
            return Ok(ActionResult {
                dry_run: true,
                changes: a.changes,
                change_id: None,
            });
        }
        let changes = crate::boost::set_user_ops(&ledger_id, &r.title, ops)?;
        Ok(ActionResult {
            dry_run: false,
            changes,
            change_id: Some(format!("user:{ledger_id}")),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Switches one display's refresh rate at its current resolution and returns the previous rate.
/// The UI shows a 15-second "Keep these settings?" countdown and calls this again with the
/// previous rate unless the user keeps it (like Windows' own display settings).
#[tauri::command]
pub async fn display_refresh_set(device: String, hz: u32) -> Result<u32, String> {
    tokio::task::spawn_blocking(move || win::set_refresh(&device, hz))
        .await
        .map_err(|e| e.to_string())?
}

mod win {
    use otx_checkup::DisplayFact;
    use otx_protocol::GpuInfo;
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_TEST, CDS_UPDATEREGISTRY, DEVMODEW, DISPLAY_DEVICEW,
        DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
        ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE,
    };

    fn wstr(b: &[u16]) -> String {
        let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        String::from_utf16_lossy(&b[..n])
    }

    fn wz(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn current(device: &[u16]) -> Option<DEVMODEW> {
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        // SAFETY: device is NUL-terminated; dm is a correctly sized DEVMODEW.
        unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm) }
            .as_bool()
            .then_some(dm)
    }

    /// Highest refresh rate offered at the current resolution and colour depth.
    fn max_hz(device: &[u16], cur: &DEVMODEW) -> u32 {
        let mut best = cur.dmDisplayFrequency;
        for i in 0..4096u32 {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            // SAFETY: as above.
            if !unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), ENUM_DISPLAY_SETTINGS_MODE(i), &mut dm) }.as_bool() {
                break;
            }
            if dm.dmPelsWidth == cur.dmPelsWidth && dm.dmPelsHeight == cur.dmPelsHeight && dm.dmBitsPerPel == cur.dmBitsPerPel {
                best = best.max(dm.dmDisplayFrequency);
            }
        }
        best
    }

    pub fn displays(gpus: &[GpuInfo]) -> Vec<DisplayFact> {
        let mut out = Vec::new();
        for i in 0..16u32 {
            let mut dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            // SAFETY: dd is a correctly sized DISPLAY_DEVICEW.
            if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0) }.as_bool() {
                break;
            }
            if !dd.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
                continue;
            }
            let device = wstr(&dd.DeviceName);
            let dev_w = wz(&device);
            let Some(cur) = current(&dev_w) else { continue };
            let adapter = wstr(&dd.DeviceString);
            let mut mon = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            // SAFETY: as above; the first child of an adapter is its monitor.
            let name = if unsafe { EnumDisplayDevicesW(PCWSTR(dev_w.as_ptr()), 0, &mut mon, 0) }.as_bool() {
                wstr(&mon.DeviceString)
            } else {
                device.trim_start_matches(r"\\.\").to_string()
            };
            let on_integrated = gpus
                .iter()
                .find(|g| g.name.eq_ignore_ascii_case(adapter.trim()))
                .map(|g| g.integrated);
            out.push(DisplayFact {
                name: format!("{name} ({})", device.trim_start_matches(r"\\.\")),
                width: cur.dmPelsWidth,
                height: cur.dmPelsHeight,
                hz: cur.dmDisplayFrequency,
                max_hz: max_hz(&dev_w, &cur),
                primary: dd.StateFlags.contains(DISPLAY_DEVICE_PRIMARY_DEVICE),
                on_integrated,
                device,
            });
        }
        out.sort_by_key(|d| !d.primary);
        out
    }

    pub fn set_refresh(device: &str, hz: u32) -> Result<u32, String> {
        if !device.starts_with(r"\\.\DISPLAY") || !(24..=1000).contains(&hz) {
            return Err("invalid display or refresh rate".into());
        }
        let dev_w = wz(device);
        let cur = current(&dev_w).ok_or("display not found")?;
        let prev = cur.dmDisplayFrequency;
        if prev == hz {
            return Ok(prev);
        }
        if max_hz(&dev_w, &cur) < hz {
            return Err(format!("this display doesn't offer {hz} Hz at the current resolution"));
        }
        let mut dm = cur;
        dm.dmDisplayFrequency = hz;
        dm.dmFields = DM_DISPLAYFREQUENCY;
        // SAFETY: dm is a valid DEVMODEW; device is NUL-terminated.
        let test = unsafe { ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, CDS_TEST, None) };
        if test != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("Windows rejected {hz} Hz ({test:?})"));
        }
        // SAFETY: as above.
        let r = unsafe { ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, CDS_UPDATEREGISTRY, None) };
        if r != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("Windows could not switch to {hz} Hz ({r:?})"));
        }
        Ok(prev)
    }

    /// Band ("2.4 GHz", "5 GHz", "6 GHz") and signal quality of the connected Wi-Fi network.
    pub fn wifi() -> (Option<String>, Option<u32>) {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::NetworkManagement::WiFi::{
            wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
            WlanGetNetworkBssList, WlanOpenHandle, WlanQueryInterface, WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
        };
        let mut ver = 0u32;
        let mut h = HANDLE::default();
        // SAFETY: standard WLAN API use; every buffer the API allocates is freed below.
        unsafe {
            if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
                return (None, None);
            }
            let mut out = (None, None);
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
                let n = (*list).dwNumberOfItems as usize;
                let items = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), n);
                for it in items.iter().filter(|i| i.isState == wlan_interface_state_connected) {
                    let mut size = 0u32;
                    let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
                    if WlanQueryInterface(
                        h,
                        &it.InterfaceGuid,
                        wlan_intf_opcode_current_connection,
                        None,
                        &mut size,
                        &mut data,
                        None,
                    ) != 0
                        || data.is_null()
                    {
                        continue;
                    }
                    let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let assoc = &attrs.wlanAssociationAttributes;
                    let signal = Some(assoc.wlanSignalQuality);
                    let mut band = None;
                    let mut bss: *mut WLAN_BSS_LIST = std::ptr::null_mut();
                    if WlanGetNetworkBssList(
                        h,
                        &it.InterfaceGuid,
                        Some(&assoc.dot11Ssid),
                        assoc.dot11BssType,
                        true,
                        None,
                        &mut bss,
                    ) == 0
                        && !bss.is_null()
                    {
                        let entries = std::slice::from_raw_parts((*bss).wlanBssEntries.as_ptr(), (*bss).dwNumberOfItems as usize);
                        if let Some(e) = entries.iter().find(|e| e.dot11Bssid == assoc.dot11Bssid) {
                            let khz = e.ulChCenterFrequency;
                            band = Some(
                                if khz < 3_000_000 {
                                    "2.4 GHz"
                                } else if khz < 5_925_000 {
                                    "5 GHz"
                                } else {
                                    "6 GHz"
                                }
                                .to_string(),
                            );
                        }
                        WlanFreeMemory(bss as *const _);
                    }
                    WlanFreeMemory(data as *const _);
                    out = (band, signal);
                    break;
                }
                WlanFreeMemory(list as *const _);
            }
            let _ = WlanCloseHandle(h, None);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dx_string_keeps_other_entries() {
        assert_eq!(
            dx_get("SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;", DX_SWAP).as_deref(),
            Some("1")
        );
        assert_eq!(dx_get("VRROptimizeEnable=0;", DX_SWAP), None);
        assert_eq!(dx_set("", DX_SWAP, "1"), "SwapEffectUpgradeEnable=1;");
        assert_eq!(
            dx_set("VRROptimizeEnable=0;AutoHDREnable=1;", DX_SWAP, "1"),
            "VRROptimizeEnable=0;AutoHDREnable=1;SwapEffectUpgradeEnable=1;"
        );
        assert_eq!(
            dx_set("SwapEffectUpgradeEnable=0;VRROptimizeEnable=1;", DX_SWAP, "1"),
            "SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;"
        );
    }

    #[test]
    fn tools_and_games_on_hdd() {
        let (opt, ov) = running_tools(&["RazerCortex.exe".into(), "Discord.exe".into(), "explorer.exe".into()]);
        assert_eq!(opt, vec!["Razer Cortex"]);
        assert_eq!(ov.len(), 1);
        let vols = vec![
            Volume {
                letter: "C:".into(),
                total_bytes: 1,
                free_bytes: 1,
                media: Media::Ssd,
                health: None,
                system: true,
            },
            Volume {
                letter: "D:".into(),
                total_bytes: 1,
                free_bytes: 1,
                media: Media::Hdd,
                health: None,
                system: false,
            },
        ];
        let games = vec![
            ("Elden Ring".to_string(), r"d:\Games\ELDEN RING".to_string()),
            ("CS2".to_string(), r"C:\Steam\cs2".to_string()),
        ];
        assert_eq!(games_on_hdd(&games, &vols), vec!["Elden Ring"]);
    }

    /// Read-only: the per-user facts on a real PC (CI and manual runs with OTX_REAL_SCAN=1).
    #[test]
    fn user_facts_on_this_machine() {
        if std::env::var("OTX_REAL_SCAN").as_deref() != Ok("1") {
            return;
        }
        let t = Instant::now();
        let f = user_facts();
        eprintln!(
            "{:#?}",
            (
                &f.power.game_mode,
                &f.power.windowed_optimizations,
                &f.display,
                &f.network,
                &f.storage.temp_bytes,
                &f.drivers
            )
        );
        eprintln!("user facts took {:?}", t.elapsed());
        assert!(f.power.game_mode.is_some());
    }
}
