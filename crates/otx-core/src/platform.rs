//! System layer (MASTER_PROMPT Step 1.1): every OS side effect the Core makes goes through
//! `Platform`, which has a real Windows implementation (`Windows`) and an in-memory fake
//! (`fake::FakePlatform`) for tests. Tweak operations (registry, services, power plans, SPI)
//! use the `otx_tweaks::Sys` trait, which `Platform::with_tweaks` exposes.
//!
//! Display settings, BCD, WLAN, WMI and scheduled tasks get their methods with the features
//! that need them (PC Checkup, Network 2.0); none of those features exist yet.

use crate::journal::{RevertOp, Reverter};
use otx_protocol::{PriorityLevel, ProcessRef};

/// Tests that change the real system (firewall rules, services…) refuse to run unless
/// `OTX_ALLOW_SYSTEM_CHANGES=1`. CI's disposable runners set it; local runs never do (rule 2.6).
#[cfg(test)]
pub fn system_changes_allowed() -> bool {
    std::env::var("OTX_ALLOW_SYSTEM_CHANGES").as_deref() == Ok("1")
}

/// Outcome of a System Restore request, reported honestly (Step 1.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestorePoint {
    Created,
    /// System Protection is off for the system drive.
    ProtectionOff,
    /// Windows refused because a restore point was created recently (frequency limit).
    TooSoon,
    Failed(String),
}

pub trait Platform: Send + Sync {
    // Processes (a process that has exited counts as reverted).
    fn set_priority(&self, t: ProcessRef, level: PriorityLevel) -> Result<(), String>;
    fn set_throttling(&self, t: ProcessRef, control: u32, state: u32) -> Result<(), String>;
    fn set_memory_priorities(&self, targets: &[(ProcessRef, u32)]) -> Result<(), String>;
    // Tweaks (registry, services, power, SPI) through the engine's Sys trait.
    fn with_tweaks(&self, f: &mut dyn FnMut(&dyn otx_tweaks::Sys) -> Result<(), String>) -> Result<(), String>;
    // Firewall and QoS (always in the OTX.GNG rule group / key).
    fn firewall_add_block(&self, name: &str, path: &str, inbound: bool) -> Result<(), String>;
    fn firewall_remove(&self, name: &str) -> Result<(), String>;
    fn qos_add(&self, exe: &str, up_kbps: u32) -> Result<(), String>;
    fn qos_remove(&self, exe: &str) -> Result<(), String>;
    // DNS and interface metrics.
    fn dns_get(&self, adapter: &str, ipv6: bool) -> Result<String, String>;
    fn dns_set(&self, adapter: &str, ipv6: bool, servers: &str) -> Result<(), String>;
    fn dns_flush(&self) -> bool;
    fn metric_get(&self, luid: u64) -> Result<(bool, u32), String>;
    fn metric_set(&self, luid: u64, automatic: bool, metric: u32) -> Result<(), String>;
    // System Restore.
    fn restore_point(&self, description: &str) -> RestorePoint;
    // Windows 11 power mode (documented GUIDs only).
    fn power_mode_get(&self, ac: bool) -> Option<String>;
    fn power_mode_set(&self, ac: bool, guid: &str) -> Result<(), String>;
    // PC Checkup repairs.
    fn tcp_autotuning_get(&self) -> Result<String, String>;
    fn tcp_autotuning_set(&self, level: &str) -> Result<(), String>;
    /// `useplatformclock` in the current boot entry (None = not set).
    fn bcd_platformclock_get(&self) -> Result<Option<String>, String>;
    /// None deletes the value.
    fn bcd_platformclock_set(&self, value: Option<&str>) -> Result<(), String>;
    /// BitLocker protects the OS drive (None = couldn't tell).
    fn bitlocker_os(&self) -> Option<bool>;
    // PC Boost → Startup (machine items).
    fn startup_list(&self) -> Vec<otx_startup::StartupItem>;
    fn startup_flag(&self, location: otx_startup::StartupLocation, name: &str) -> Option<Vec<u8>>;
    /// Writes (None deletes) a StartupApproved flag.
    fn startup_flag_set(&self, location: otx_startup::StartupLocation, name: &str, value: Option<&[u8]>) -> Result<(), String>;
    fn startup_task_set(&self, path: &str, enabled: bool) -> Result<(), String>;
    fn service_delayed_set(&self, name: &str, delayed: bool) -> Result<(), String>;
    // PC Boost → Background: pause curated services during play.
    fn service_query(&self, name: &str) -> Result<Option<otx_startup::win::svc::Svc>, String>;
    fn service_names(&self, prefix: &str) -> Vec<String>;
    /// Starts (true) or stops a service and waits for it.
    fn service_run(&self, name: &str, run: bool) -> Result<(), String>;
    // Wi-Fi game mode (WlanQueryInterface / WlanSetInterface; Step 11.4).
    /// (interface GUID, "backgroundScan" | "mediaStreaming", current value) per connected interface.
    fn wlan_settings(&self) -> Result<Vec<(String, String, bool)>, String>;
    /// Sets a value for the session (the handle stays open while the session runs).
    fn wlan_set(&self, interface: &str, setting: &str, value: bool) -> Result<(), String>;
    /// Writes a saved value back (a disconnected interface counts as restored).
    fn wlan_restore(&self, interface: &str, setting: &str, value: bool) -> Result<(), String>;
    /// The signer of a program file (embedded Authenticode signature), if any.
    fn file_signer(&self, path: &str) -> Option<String>;
}

/// The real Windows implementation.
pub struct Windows;

impl Platform for Windows {
    fn set_priority(&self, t: ProcessRef, level: PriorityLevel) -> Result<(), String> {
        crate::process::revert_priority(t, level)
    }
    fn set_throttling(&self, t: ProcessRef, control: u32, state: u32) -> Result<(), String> {
        crate::process::revert_efficiency(t, control, state)
    }
    fn set_memory_priorities(&self, targets: &[(ProcessRef, u32)]) -> Result<(), String> {
        crate::ram::restore_memory_priority(targets)
    }
    fn with_tweaks(&self, f: &mut dyn FnMut(&dyn otx_tweaks::Sys) -> Result<(), String>) -> Result<(), String> {
        f(&otx_tweaks::win::WinSys {
            scope: otx_tweaks::Scope::Machine,
        })
    }
    fn firewall_add_block(&self, name: &str, path: &str, inbound: bool) -> Result<(), String> {
        crate::shaper::add_block(name, path, inbound)
    }
    fn firewall_remove(&self, name: &str) -> Result<(), String> {
        crate::shaper::remove_rule(name)
    }
    fn qos_add(&self, exe: &str, up_kbps: u32) -> Result<(), String> {
        crate::shaper::add_qos(exe, up_kbps)
    }
    fn qos_remove(&self, exe: &str) -> Result<(), String> {
        crate::shaper::remove_qos(exe)
    }
    fn dns_get(&self, adapter: &str, ipv6: bool) -> Result<String, String> {
        crate::dns::get(adapter, ipv6)
    }
    fn dns_set(&self, adapter: &str, ipv6: bool, servers: &str) -> Result<(), String> {
        crate::dns::set(adapter, ipv6, servers)
    }
    fn dns_flush(&self) -> bool {
        crate::dns::flush_cache()
    }
    fn metric_get(&self, luid: u64) -> Result<(bool, u32), String> {
        crate::netif::get(luid)
    }
    fn metric_set(&self, luid: u64, automatic: bool, metric: u32) -> Result<(), String> {
        crate::netif::set(luid, automatic, metric)
    }
    fn power_mode_get(&self, ac: bool) -> Option<String> {
        crate::power_mode::get(ac)
    }
    fn power_mode_set(&self, ac: bool, guid: &str) -> Result<(), String> {
        crate::power_mode::set(ac, guid)
    }
    fn tcp_autotuning_get(&self) -> Result<String, String> {
        crate::checkup::win::tcp_autotuning_get()
    }
    fn tcp_autotuning_set(&self, level: &str) -> Result<(), String> {
        crate::checkup::win::tcp_autotuning_set(level)
    }
    fn bcd_platformclock_get(&self) -> Result<Option<String>, String> {
        crate::checkup::win::bcd_platformclock_get()
    }
    fn bcd_platformclock_set(&self, value: Option<&str>) -> Result<(), String> {
        crate::checkup::win::bcd_platformclock_set(value)
    }
    fn bitlocker_os(&self) -> Option<bool> {
        crate::checkup::win::bitlocker_os()
    }
    fn startup_list(&self) -> Vec<otx_startup::StartupItem> {
        otx_startup::win::list_machine()
    }
    fn startup_flag(&self, location: otx_startup::StartupLocation, name: &str) -> Option<Vec<u8>> {
        otx_startup::win::approved_flag(location, name)
    }
    fn startup_flag_set(&self, location: otx_startup::StartupLocation, name: &str, value: Option<&[u8]>) -> Result<(), String> {
        otx_startup::win::write_approved(location, name, value)
    }
    fn startup_task_set(&self, path: &str, enabled: bool) -> Result<(), String> {
        otx_startup::win::tasks::set_enabled(path, enabled, false).map(|_| ())
    }
    fn service_delayed_set(&self, name: &str, delayed: bool) -> Result<(), String> {
        otx_startup::win::set_service_delayed(name, delayed, false).map(|_| ())
    }
    fn service_query(&self, name: &str) -> Result<Option<otx_startup::win::svc::Svc>, String> {
        otx_startup::win::svc::query(name)
    }
    fn service_names(&self, prefix: &str) -> Vec<String> {
        otx_startup::win::svc::names_with_prefix(prefix)
    }
    fn service_run(&self, name: &str, run: bool) -> Result<(), String> {
        otx_startup::win::svc::run(name, run)
    }
    fn wlan_settings(&self) -> Result<Vec<(String, String, bool)>, String> {
        Ok(otx_net::wlan::settings()?
            .into_iter()
            .map(|v| (v.interface, otx_net::wlan::setting_name(v.setting).to_string(), v.was))
            .collect())
    }
    fn wlan_set(&self, interface: &str, setting: &str, value: bool) -> Result<(), String> {
        let s = otx_net::wlan::parse_setting(setting).ok_or("unknown Wi-Fi setting")?;
        otx_net::wlan::set(interface, s, value)
    }
    fn wlan_restore(&self, interface: &str, setting: &str, value: bool) -> Result<(), String> {
        let s = otx_net::wlan::parse_setting(setting).ok_or("unknown Wi-Fi setting")?;
        otx_net::wlan::restore(interface, s, value)
    }
    fn file_signer(&self, path: &str) -> Option<String> {
        otx_monitor::details::signature(path).1
    }
    fn restore_point(&self, description: &str) -> RestorePoint {
        crate::boost::create_restore_point(description)
    }
}

/// `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` (WLAN interface ids).
pub fn valid_guid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 38
        && b[0] == b'{'
        && b[37] == b'}'
        && b[1..37].iter().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// Executes journal undo operations on a platform.
pub struct PlatformReverter<'a> {
    pub platform: &'a dyn Platform,
    pub dry_run: bool,
}

impl Reverter for PlatformReverter<'_> {
    fn dry_run(&self) -> bool {
        self.dry_run
    }
    fn revert(&self, op: &RevertOp) -> Result<(), String> {
        let p = self.platform;
        match op {
            RevertOp::Marker { note } => {
                tracing::info!(note, dry_run = self.dry_run, "revert marker");
                Ok(())
            }
            _ if self.dry_run => {
                tracing::info!(?op, "dry run: would revert");
                Ok(())
            }
            RevertOp::ProcessPriority { target, level } => p.set_priority(*target, *level),
            RevertOp::ProcessEfficiency { target, control, state } => p.set_throttling(*target, *control, *state),
            RevertOp::MemoryPriority { targets } => p.set_memory_priorities(targets),
            RevertOp::Tweak { id, prev } => {
                // The journal is a file: only undo data that matches the tweak is written back.
                otx_tweaks::engine::prev_matches_manifest(id, prev)?;
                p.with_tweaks(&mut |sys| otx_tweaks::revert(sys, prev))
            }
            RevertOp::WlanSetting { interface, setting, value } => {
                if otx_net::wlan::parse_setting(setting).is_none() || !valid_guid(interface) {
                    return Err(format!("journal Wi-Fi setting {setting:?} on {interface:?} is not valid"));
                }
                p.wlan_restore(interface, setting, *value)
            }
            RevertOp::FirewallRule { name } => {
                // Only rules OTX.GNG named itself: a tampered journal can't remove the user's own rules.
                if !name.starts_with(crate::shaper::GROUP) {
                    return Err(format!("journal firewall rule {name:?} is not an OTX.GNG rule"));
                }
                p.firewall_remove(name)
            }
            RevertOp::QosPolicy { exe } => {
                // A plain program name only: it becomes a registry key name under OTX.GNG's QoS policies.
                if !crate::keep::name_ok(exe) {
                    return Err(format!("journal QoS entry {exe:?} is not a program name"));
                }
                p.qos_remove(exe)
            }
            RevertOp::InterfaceMetric { luid, automatic, metric } => {
                p.metric_set(luid.parse().map_err(|_| "bad luid".to_string())?, *automatic, *metric)
            }
            RevertOp::PowerMode { ac, guid } => {
                if !crate::power_mode::is_documented_mode(guid) {
                    return Err(format!("journal power mode {guid} is not a documented mode"));
                }
                p.power_mode_set(*ac, guid)
            }
            RevertOp::Dns { adapter, v4, v6 } => {
                p.dns_set(adapter, false, v4)?;
                let _ = p.dns_set(adapter, true, v6);
                p.dns_flush();
                Ok(())
            }
            RevertOp::TcpAutotuning { level } => {
                if !crate::checkup::TCP_LEVELS.contains(&level.as_str()) {
                    return Err(format!("journal auto-tuning level {level:?} is not a known level"));
                }
                p.tcp_autotuning_set(level)
            }
            RevertOp::StartupApproved { location, name, value } => {
                // The journal is a file: only plain names and real flag values are written back.
                if location.per_user()
                    || location.approved_subkey().is_none()
                    || !otx_startup::item_name_valid(name)
                    || value.as_deref().is_some_and(|v| !otx_startup::approved_value_valid(v))
                {
                    return Err("the journal's startup undo data is not valid, so it was not reverted".into());
                }
                crate::startup::revert_allowed(p, *location, name)?;
                p.startup_flag_set(*location, name, value.as_deref())
            }
            RevertOp::StartupTask { path, enabled } => {
                if !otx_startup::third_party_task(path) {
                    return Err("the journal names a Windows task, so it was not reverted".into());
                }
                crate::startup::revert_allowed(p, otx_startup::StartupLocation::Task, path)?;
                p.startup_task_set(path, *enabled)
            }
            RevertOp::ServiceDelayed { name, delayed } => {
                if !otx_startup::item_name_valid(name) {
                    return Err("the journal's service name is not valid".into());
                }
                crate::startup::revert_allowed(p, otx_startup::StartupLocation::Service, name)?;
                p.service_delayed_set(name, *delayed)
            }
            RevertOp::ServiceRunning { name, running } => {
                // Only services on the curated list are ever started or stopped from the journal.
                if crate::services::entry_for(name).is_none() {
                    return Err(format!(
                        "{name} is not on the list of services OTX.GNG may pause, so it was not changed"
                    ));
                }
                p.service_run(name, *running)
            }
            RevertOp::BcdPlatformClock { value } => {
                if value.as_deref().is_some_and(|v| !crate::checkup::BCD_BOOLS.contains(&v)) {
                    return Err(format!("journal useplatformclock value {value:?} is not a boolean"));
                }
                p.bcd_platformclock_set(value.as_deref())
            }
        }
    }
}

#[cfg(test)]
pub mod fake {
    //! In-memory system for tests. Every method records into plain maps; nothing touches Windows.
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;

    #[derive(Default, Debug, Clone, PartialEq)]
    pub struct FakeState {
        pub priority: BTreeMap<u32, PriorityLevel>,
        pub throttling: BTreeMap<u32, (u32, u32)>,
        pub mem_priority: BTreeMap<u32, u32>,
        pub firewall: BTreeMap<String, (String, bool)>,
        pub qos: BTreeMap<String, u32>,
        pub dns: BTreeMap<(String, bool), String>,
        pub metrics: BTreeMap<u64, (bool, u32)>,
        /// Power mode per power source (true = AC). Missing = Balanced.
        pub power_mode: BTreeMap<bool, String>,
        pub restore_points: Vec<String>,
        pub tcp_autotuning: Option<String>,
        pub platformclock: Option<String>,
        pub bitlocker: Option<bool>,
        pub startup: Vec<otx_startup::StartupItem>,
        pub startup_flags: BTreeMap<String, Vec<u8>>,
        pub tasks_enabled: BTreeMap<String, bool>,
        pub services_delayed: BTreeMap<String, bool>,
        pub services: BTreeMap<String, otx_startup::win::svc::Svc>,
        /// (interface, setting) → value of connected Wi-Fi interfaces.
        pub wlan: BTreeMap<(String, String), bool>,
        /// File path → signer.
        pub signers: BTreeMap<String, String>,
        pub dns_flushes: u32,
        /// Operations whose name contains this text fail.
        pub fail_on: BTreeSet<String>,
    }

    pub struct FakePlatform {
        pub state: Mutex<FakeState>,
        pub tweaks: Mutex<TweakStore>,
        pub next_restore_point: Mutex<RestorePoint>,
    }

    /// Owned copy of the tweak fake's data so it can live behind a Mutex (FakeSys uses RefCell).
    #[derive(Default)]
    pub struct TweakStore(pub Option<otx_tweaks::fake::FakeSys>);
    // SAFETY: only ever accessed while holding the Mutex.
    unsafe impl Send for TweakStore {}

    impl Default for FakePlatform {
        fn default() -> Self {
            Self {
                state: Mutex::default(),
                tweaks: Mutex::new(TweakStore(Some(otx_tweaks::fake::FakeSys::new(otx_tweaks::Scope::Machine)))),
                next_restore_point: Mutex::new(RestorePoint::Created),
            }
        }
    }

    impl FakePlatform {
        pub fn snapshot(&self) -> FakeState {
            let mut s = self.state.lock().unwrap().clone();
            s.restore_points.clear();
            s.dns_flushes = 0;
            s
        }
        fn guard(&self, op: &str) -> Result<std::sync::MutexGuard<'_, FakeState>, String> {
            let s = self.state.lock().unwrap();
            if s.fail_on.iter().any(|f| op.contains(f.as_str())) {
                return Err(format!("injected failure: {op}"));
            }
            Ok(s)
        }
    }

    impl Platform for FakePlatform {
        fn set_priority(&self, t: ProcessRef, level: PriorityLevel) -> Result<(), String> {
            self.guard("priority")?.priority.insert(t.pid, level);
            Ok(())
        }
        fn set_throttling(&self, t: ProcessRef, control: u32, state: u32) -> Result<(), String> {
            self.guard("throttling")?.throttling.insert(t.pid, (control, state));
            Ok(())
        }
        fn set_memory_priorities(&self, targets: &[(ProcessRef, u32)]) -> Result<(), String> {
            let mut s = self.guard("memory")?;
            for (t, p) in targets {
                s.mem_priority.insert(t.pid, *p);
            }
            Ok(())
        }
        fn with_tweaks(&self, f: &mut dyn FnMut(&dyn otx_tweaks::Sys) -> Result<(), String>) -> Result<(), String> {
            let g = self.tweaks.lock().unwrap();
            f(g.0.as_ref().unwrap())
        }
        fn firewall_add_block(&self, name: &str, path: &str, inbound: bool) -> Result<(), String> {
            self.guard("firewall_add")?.firewall.insert(name.into(), (path.into(), inbound));
            Ok(())
        }
        fn firewall_remove(&self, name: &str) -> Result<(), String> {
            self.guard("firewall_remove")?.firewall.remove(name);
            Ok(())
        }
        fn qos_add(&self, exe: &str, up_kbps: u32) -> Result<(), String> {
            self.guard("qos_add")?.qos.insert(exe.into(), up_kbps);
            Ok(())
        }
        fn qos_remove(&self, exe: &str) -> Result<(), String> {
            self.guard("qos_remove")?.qos.remove(exe);
            Ok(())
        }
        fn dns_get(&self, adapter: &str, ipv6: bool) -> Result<String, String> {
            Ok(self.guard("dns_get")?.dns.get(&(adapter.into(), ipv6)).cloned().unwrap_or_default())
        }
        fn dns_set(&self, adapter: &str, ipv6: bool, servers: &str) -> Result<(), String> {
            let mut s = self.guard(if ipv6 { "dns_set_v6" } else { "dns_set_v4" })?;
            if servers.is_empty() {
                s.dns.remove(&(adapter.into(), ipv6));
            } else {
                s.dns.insert((adapter.into(), ipv6), servers.into());
            }
            Ok(())
        }
        fn dns_flush(&self) -> bool {
            self.state.lock().unwrap().dns_flushes += 1;
            true
        }
        fn metric_get(&self, luid: u64) -> Result<(bool, u32), String> {
            Ok(*self.guard("metric_get")?.metrics.get(&luid).unwrap_or(&(true, 25)))
        }
        fn metric_set(&self, luid: u64, automatic: bool, metric: u32) -> Result<(), String> {
            let mut s = self.guard("metric_set")?;
            if automatic {
                s.metrics.remove(&luid);
            } else {
                s.metrics.insert(luid, (false, metric));
            }
            Ok(())
        }
        fn power_mode_get(&self, ac: bool) -> Option<String> {
            let s = self.state.lock().unwrap();
            Some(s.power_mode.get(&ac).cloned().unwrap_or_else(|| crate::power_mode::BALANCED.into()))
        }
        fn power_mode_set(&self, ac: bool, guid: &str) -> Result<(), String> {
            self.guard("power_mode")?.power_mode.insert(ac, guid.into());
            Ok(())
        }
        fn tcp_autotuning_get(&self) -> Result<String, String> {
            Ok(self.guard("tcp_get")?.tcp_autotuning.clone().unwrap_or_else(|| "normal".into()))
        }
        fn tcp_autotuning_set(&self, level: &str) -> Result<(), String> {
            self.guard("tcp_set")?.tcp_autotuning = Some(level.into());
            Ok(())
        }
        fn bcd_platformclock_get(&self) -> Result<Option<String>, String> {
            Ok(self.guard("bcd_get")?.platformclock.clone())
        }
        fn bcd_platformclock_set(&self, value: Option<&str>) -> Result<(), String> {
            self.guard("bcd_set")?.platformclock = value.map(Into::into);
            Ok(())
        }
        fn bitlocker_os(&self) -> Option<bool> {
            self.state.lock().unwrap().bitlocker
        }
        fn startup_list(&self) -> Vec<otx_startup::StartupItem> {
            let s = self.state.lock().unwrap();
            s.startup
                .iter()
                .cloned()
                .map(|mut i| {
                    let key = format!("{:?}:{}", i.location, i.name);
                    match i.control {
                        otx_startup::StartupControl::Approved => {
                            i.enabled = otx_startup::approved_enabled(s.startup_flags.get(&key).map(|v| v.as_slice()))
                        }
                        otx_startup::StartupControl::Task => i.enabled = s.tasks_enabled.get(&i.name).copied().unwrap_or(i.enabled),
                        otx_startup::StartupControl::DelayedStart => {
                            i.delayed = Some(s.services_delayed.get(&i.name).copied().unwrap_or(false))
                        }
                        otx_startup::StartupControl::ViewOnly => {}
                    }
                    i
                })
                .collect()
        }
        fn startup_flag(&self, location: otx_startup::StartupLocation, name: &str) -> Option<Vec<u8>> {
            self.state
                .lock()
                .unwrap()
                .startup_flags
                .get(&format!("{location:?}:{name}"))
                .cloned()
        }
        fn startup_flag_set(&self, location: otx_startup::StartupLocation, name: &str, value: Option<&[u8]>) -> Result<(), String> {
            let mut s = self.guard("startup_flag_set")?;
            let key = format!("{location:?}:{name}");
            match value {
                Some(v) => s.startup_flags.insert(key, v.to_vec()),
                None => s.startup_flags.remove(&key),
            };
            Ok(())
        }
        fn startup_task_set(&self, path: &str, enabled: bool) -> Result<(), String> {
            self.guard("startup_task_set")?.tasks_enabled.insert(path.into(), enabled);
            Ok(())
        }
        fn service_delayed_set(&self, name: &str, delayed: bool) -> Result<(), String> {
            self.guard("service_delayed_set")?.services_delayed.insert(name.into(), delayed);
            Ok(())
        }
        fn service_query(&self, name: &str) -> Result<Option<otx_startup::win::svc::Svc>, String> {
            Ok(self.guard("service_query")?.services.get(name).cloned())
        }
        fn service_names(&self, prefix: &str) -> Vec<String> {
            let p = prefix.to_ascii_lowercase();
            let s = self.state.lock().unwrap();
            s.services
                .keys()
                .filter(|n| n.to_ascii_lowercase().starts_with(&p))
                .cloned()
                .collect()
        }
        fn service_run(&self, name: &str, run: bool) -> Result<(), String> {
            let mut s = self.guard(if run { "service_start" } else { "service_stop" })?;
            let svc = s.services.get_mut(name).ok_or_else(|| format!("{name} is not installed"))?;
            svc.running = run;
            Ok(())
        }
        fn wlan_settings(&self) -> Result<Vec<(String, String, bool)>, String> {
            Ok(self
                .guard("wlan_query")?
                .wlan
                .iter()
                .map(|((i, n), v)| (i.clone(), n.clone(), *v))
                .collect())
        }
        fn wlan_set(&self, interface: &str, setting: &str, value: bool) -> Result<(), String> {
            let mut s = self.guard("wlan_set")?;
            let v = s.wlan.get_mut(&(interface.into(), setting.into())).ok_or("not connected")?;
            *v = value;
            Ok(())
        }
        fn wlan_restore(&self, interface: &str, setting: &str, value: bool) -> Result<(), String> {
            let mut s = self.guard("wlan_restore")?;
            if let Some(v) = s.wlan.get_mut(&(interface.into(), setting.into())) {
                *v = value; // disconnected (absent) counts as restored, as on Windows
            }
            Ok(())
        }
        fn file_signer(&self, path: &str) -> Option<String> {
            self.state.lock().unwrap().signers.get(path).cloned()
        }
        fn restore_point(&self, description: &str) -> RestorePoint {
            let r = self.next_restore_point.lock().unwrap().clone();
            if r == RestorePoint::Created {
                self.state.lock().unwrap().restore_points.push(description.into());
            }
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakePlatform;
    use super::*;

    fn r(pid: u32) -> ProcessRef {
        ProcessRef { pid, create_time: 1 }
    }

    /// Power mode undo restores the documented previous mode and refuses anything else.
    #[test]
    fn power_mode_revert_is_limited_to_documented_modes() {
        let p = FakePlatform::default();
        let rev = PlatformReverter {
            platform: &p,
            dry_run: false,
        };
        p.power_mode_set(true, crate::power_mode::BEST_PERFORMANCE).unwrap();
        rev.revert(&RevertOp::PowerMode {
            ac: true,
            guid: crate::power_mode::BALANCED.into(),
        })
        .unwrap();
        assert_eq!(p.power_mode_get(true).as_deref(), Some(crate::power_mode::BALANCED));
        // A tampered journal cannot make the Core write an arbitrary GUID.
        assert!(rev
            .revert(&RevertOp::PowerMode {
                ac: true,
                guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into(),
            })
            .is_err());
        assert_eq!(p.power_mode_get(true).as_deref(), Some(crate::power_mode::BALANCED));
    }

    /// Every RevertOp variant undoes exactly what it describes on the fake system.
    #[test]
    fn every_revert_op_restores_the_fake_system() {
        let p = FakePlatform::default();
        let rev = PlatformReverter {
            platform: &p,
            dry_run: false,
        };
        p.set_priority(r(10), PriorityLevel::High).unwrap();
        p.firewall_add_block("OTX.GNG x out", r"C:\x.exe", false).unwrap();
        p.qos_add("x.exe", 500).unwrap();
        p.dns_set("{A}", false, "1.1.1.1").unwrap();
        p.metric_set(7, false, 5).unwrap();
        let ops = [
            RevertOp::ProcessPriority {
                target: r(10),
                level: PriorityLevel::Normal,
            },
            RevertOp::ProcessEfficiency {
                target: r(10),
                control: 0,
                state: 0,
            },
            RevertOp::MemoryPriority { targets: vec![(r(11), 5)] },
            RevertOp::FirewallRule {
                name: "OTX.GNG x out".into(),
            },
            RevertOp::QosPolicy { exe: "x.exe".into() },
            RevertOp::Dns {
                adapter: "{A}".into(),
                v4: String::new(),
                v6: String::new(),
            },
            RevertOp::InterfaceMetric {
                luid: "7".into(),
                automatic: true,
                metric: 0,
            },
        ];
        for op in &ops {
            rev.revert(op).unwrap();
        }
        let s = p.snapshot();
        assert_eq!(s.priority[&10], PriorityLevel::Normal);
        assert_eq!(s.throttling[&10], (0, 0));
        assert_eq!(s.mem_priority[&11], 5);
        assert!(s.firewall.is_empty() && s.qos.is_empty() && s.dns.is_empty() && s.metrics.is_empty());
        assert_eq!(p.state.lock().unwrap().dns_flushes, 1);
    }

    #[test]
    fn dry_run_reverter_changes_nothing() {
        let p = FakePlatform::default();
        p.qos_add("x.exe", 500).unwrap();
        let before = p.snapshot();
        PlatformReverter {
            platform: &p,
            dry_run: true,
        }
        .revert(&RevertOp::QosPolicy { exe: "x.exe".into() })
        .unwrap();
        assert_eq!(p.snapshot(), before);
    }

    #[test]
    fn tweak_reverts_run_on_the_fake_tweak_system() {
        let p = FakePlatform::default();
        let m = otx_tweaks::find("fg-boost").unwrap();
        let mut prev = Vec::new();
        p.with_tweaks(&mut |sys| {
            prev = otx_tweaks::apply(&m, sys, false)?.prev;
            Ok(())
        })
        .unwrap();
        PlatformReverter {
            platform: &p,
            dry_run: false,
        }
        .revert(&RevertOp::Tweak {
            id: m.id.clone(),
            prev: prev.clone(),
        })
        .unwrap();
        p.with_tweaks(&mut |sys| {
            assert_eq!(otx_tweaks::check(&m, sys).state, otx_tweaks::State::NotApplied);
            Ok(())
        })
        .unwrap();
    }

    // ----- Whole feature flows on the fake system layer ----------------------------------------

    use crate::state::CoreState;
    use otx_protocol::{CoreMode, Response, ShaperAction, ShaperRuleSpec};
    use std::sync::Arc;

    fn fake_state() -> (CoreState, Arc<FakePlatform>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let j = crate::journal::Journal::open(dir.path()).unwrap();
        let p = Arc::new(FakePlatform::default());
        let st = CoreState::new(
            CoreMode::Console,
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
    fn tweak_apply_and_revert_through_the_core_on_the_fake() {
        let (st, p, _d) = fake_state();
        *p.next_restore_point.lock().unwrap() = RestorePoint::ProtectionOff;
        let Response::Action(a) = crate::boost::set_tweak(&st, "fg-boost", true, false).unwrap() else {
            panic!()
        };
        assert!(a.changes.iter().any(|c| c.contains("System Protection is off")), "{:?}", a.changes);
        assert_eq!(st.journal.lock().unwrap().entries().len(), 1);
        let Response::Tweaks(list) = crate::boost::list_tweaks(&st) else {
            panic!()
        };
        let fg = list.iter().find(|t| t.id == "fg-boost").unwrap();
        assert!(fg.by_otx && fg.state == otx_protocol::TweakState::Applied);
        crate::boost::set_tweak(&st, "fg-boost", false, false).unwrap();
        assert!(st.journal.lock().unwrap().entries().is_empty());
        p.with_tweaks(&mut |sys| {
            assert_eq!(
                otx_tweaks::check(&otx_tweaks::find("fg-boost").unwrap(), sys).state,
                otx_tweaks::State::NotApplied
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn restore_point_outcomes_are_reported_honestly() {
        use crate::boost::restore_point_message as msg;
        // Never claims more than Windows confirms (it may skip a point within 24 hours).
        assert!(msg(&RestorePoint::Created).starts_with("System Restore point requested"));
        for r in [
            RestorePoint::Created,
            RestorePoint::ProtectionOff,
            RestorePoint::TooSoon,
            RestorePoint::Failed("x".into()),
        ] {
            assert!(!msg(&r).contains("  "), "no stray runs of spaces: {r:?}");
        }
        for r in [RestorePoint::ProtectionOff, RestorePoint::TooSoon, RestorePoint::Failed("x".into())] {
            assert!(msg(&r).contains("journal still records this change"), "{r:?}");
        }
        assert!(msg(&RestorePoint::TooSoon).contains("24 hours"));
        // A second change the same day does not ask Windows again.
        let (st, p, _d) = fake_state();
        crate::boost::set_tweak(&st, "fg-boost", true, false).unwrap();
        let Response::Action(a) = crate::boost::set_tweak(&st, "mmcss-games", true, false).unwrap() else {
            panic!()
        };
        assert_eq!(p.state.lock().unwrap().restore_points.len(), 1);
        assert!(a.changes.iter().any(|c| c.contains("24 hours")));
    }

    #[test]
    fn dns_keeps_the_oldest_original_and_reverts_to_it() {
        let Some(adapter) = otx_sysinfo::primary_adapter_guid() else {
            return;
        }; // read-only lookup
        let (st, p, _d) = fake_state();
        p.dns_set(&adapter, false, "192.168.1.1").unwrap();
        crate::boost::set_dns(&st, &["1.1.1.1".into()], false).unwrap();
        crate::boost::set_dns(&st, &["8.8.8.8".into()], false).unwrap();
        assert_eq!(p.dns_get(&adapter, false).unwrap(), "8.8.8.8");
        assert_eq!(st.journal.lock().unwrap().entries().len(), 1, "one DNS entry, holding the original");
        let id = st.journal.lock().unwrap().entries()[0].id.clone();
        crate::actions::revert(&st, Some(&id)).unwrap();
        assert_eq!(p.dns_get(&adapter, false).unwrap(), "192.168.1.1");
    }

    #[test]
    fn shaper_rules_are_journaled_and_restore_removes_them() {
        // Block this test binary itself: it is running, so its full path is found.
        let exe = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        let (st, p, _d) = fake_state();
        let rules = [ShaperRuleSpec {
            exe: exe.clone(),
            action: ShaperAction::Block,
            up_kbps: None,
        }];
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        assert_eq!(p.snapshot().firewall.len(), 2, "outbound and inbound");
        assert_eq!(st.journal.lock().unwrap().entries().len(), 2);
        assert_eq!(crate::shaper::restore(&st), 2);
        assert!(p.snapshot().firewall.is_empty());
        // A failed rule is not left in the journal.
        p.state.lock().unwrap().fail_on.insert("firewall_add".into());
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        assert!(st.journal.lock().unwrap().entries().is_empty());
    }

    #[test]
    fn focus_rules_for_the_running_game_are_suspended_and_come_back() {
        let exe = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        let (st, p, _d) = fake_state();
        *st.session.lock().unwrap() = Some(crate::session::Active {
            entries: vec![],
            generation: 1,
            game_exe: Some(exe.clone()),
        });
        let rules = [ShaperRuleSpec {
            exe: exe.clone(),
            action: ShaperAction::Block,
            up_kbps: None,
        }];
        let Response::Action(a) = crate::shaper::apply(&st, &rules, None, false).unwrap() else {
            panic!()
        };
        assert!(p.snapshot().firewall.is_empty(), "the game is never blocked while it runs");
        assert!(a.changes[0].contains("paused because it's the game"), "{:?}", a.changes);
        // The session ends: the rule applies again.
        crate::session::end(&st);
        assert_eq!(p.snapshot().firewall.len(), 2);
        // The keep-untouched list wins too.
        st.keep.lock().unwrap().push(exe.to_ascii_lowercase());
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        assert!(p.snapshot().firewall.is_empty());
        st.keep.lock().unwrap().clear();
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        assert_eq!(crate::shaper::restore(&st), 2);
        assert!(
            st.shaper_rules.lock().unwrap().is_empty(),
            "Restore normal internet forgets the rules"
        );
        crate::session::end(&st);
        assert!(p.snapshot().firewall.is_empty());
        // Never-shaped apps are refused outright.
        let bad = [ShaperRuleSpec {
            exe: "Discord.exe".into(),
            action: ShaperAction::Block,
            up_kbps: None,
        }];
        assert!(crate::shaper::apply(&st, &bad, None, false).is_err());
    }

    #[test]
    fn focus_rules_hold_back_a_game_without_a_session_and_survive_a_core_restart() {
        let exe = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        let (st, p, d) = fake_state();
        let rules = [ShaperRuleSpec {
            exe: exe.clone(),
            action: ShaperAction::Block,
            up_kbps: None,
        }];
        // No Boost session: the game the app detected is still held back.
        crate::shaper::apply(&st, &rules, Some(&exe), false).unwrap();
        assert!(p.snapshot().firewall.is_empty(), "a running game is never blocked");
        // The app reports the game closed: the rule applies.
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        assert_eq!(p.snapshot().firewall.len(), 2);
        assert!(crate::shaper::apply(&st, &rules, Some("bad\\name.exe"), false).is_err());
        // A Core restart keeps the rules, so a later game start still suspends them.
        let j = crate::journal::Journal::open(d.path()).unwrap();
        let again = CoreState::new(
            CoreMode::Console,
            true,
            false,
            false,
            false,
            Default::default(),
            d.path().into(),
            0,
            j,
        );
        assert_eq!(*again.shaper_rules.lock().unwrap(), rules.to_vec());
        crate::shaper::restore(&st);
        assert!(crate::shaper::load_rules(d.path()).is_empty(), "Restore forgets the saved rules");
        // A session that restarts doesn't bring the game's rule back in between.
        crate::shaper::apply(&st, &rules, None, false).unwrap();
        *st.session.lock().unwrap() = Some(crate::session::Active {
            entries: vec![],
            generation: 1,
            game_exe: Some(exe.clone()),
        });
        crate::shaper::reapply(&st);
        assert!(p.snapshot().firewall.is_empty());
        crate::session::end_inner(&st, false);
        assert!(p.snapshot().firewall.is_empty(), "no re-apply while a session restarts");
        *st.session.lock().unwrap() = Some(crate::session::Active {
            entries: vec![],
            generation: 2,
            game_exe: Some(exe.clone()),
        });
        crate::session::end(&st);
        assert_eq!(p.snapshot().firewall.len(), 2);
        crate::shaper::restore(&st);
    }

    #[test]
    fn programs_signed_by_protected_or_anticheat_publishers_are_never_shaped() {
        use crate::pipeline::BoostEnv;
        let me = std::env::current_exe().unwrap();
        let exe = me.file_name().unwrap().to_string_lossy().to_string();
        let path = crate::shaper::paths_of(&exe).pop().unwrap();
        let mut signers: Vec<String> = otx_monitor::policy::anticheat_products()
            .iter()
            .find_map(|a| a.signers.first().cloned())
            .into_iter()
            .collect();
        if otx_monitor::policy::is_protected_signer("Microsoft Windows") {
            signers.push("Microsoft Windows".into());
        }
        assert!(!signers.is_empty(), "the anti-cheat list names signers");
        for signer in signers {
            let (st, p, _d) = fake_state();
            p.state.lock().unwrap().signers.insert(path.clone(), signer.clone());
            for action in [ShaperAction::Block, ShaperAction::Limit] {
                let rules = [ShaperRuleSpec {
                    exe: exe.clone(),
                    action,
                    up_kbps: Some(500),
                }];
                let Response::Action(a) = crate::shaper::apply(&st, &rules, None, false).unwrap() else {
                    panic!()
                };
                assert!(a.changes[0].contains("left alone (signed by"), "{:?}", a.changes);
            }
            let snap = p.snapshot();
            assert!(snap.firewall.is_empty() && snap.qos.is_empty(), "{signer}");
            let env = crate::pipeline::CoreEnv { state: &st };
            let r = env.pause_network(std::slice::from_ref(&exe), false);
            assert!(r.paused.is_empty() && r.refused[0].contains("signed by"), "{:?}", r.refused);
            assert!(p.snapshot().firewall.is_empty());
        }
    }

    #[test]
    fn wifi_game_mode_is_journaled_and_restored() {
        use crate::journal::Reverter;
        use crate::pipeline::BoostEnv;
        let (st, p, _d) = fake_state();
        let g = "{01234567-89AB-CDEF-0123-456789ABCDEF}";
        let key = |n: &str| (g.to_string(), n.to_string());
        {
            let mut s = p.state.lock().unwrap();
            s.wlan.insert(key("backgroundScan"), true);
            s.wlan.insert(key("mediaStreaming"), false);
        }
        let env = crate::pipeline::CoreEnv { state: &st };
        let o = env.wifi_game_mode(false).unwrap();
        assert_eq!(o.changed, ["background scanning off", "media streaming mode on"]);
        assert_eq!(o.ids.len(), 2);
        let w = p.snapshot().wlan;
        assert_eq!((w[&key("backgroundScan")], w[&key("mediaStreaming")]), (false, true));
        // Crash recovery or session end: the journal puts both back.
        let (ok, failed) = st.journal.lock().unwrap().revert_where(&st.reverter(), |_| true).unwrap();
        assert_eq!((ok, failed), (2, 0));
        let w = p.snapshot().wlan;
        assert_eq!((w[&key("backgroundScan")], w[&key("mediaStreaming")]), (true, false));
        // Already in game mode: nothing changes. No Wi-Fi: says so.
        p.state.lock().unwrap().wlan.insert(key("backgroundScan"), false);
        p.state.lock().unwrap().wlan.insert(key("mediaStreaming"), true);
        assert!(env.wifi_game_mode(false).unwrap().changed.is_empty());
        p.state.lock().unwrap().wlan.clear();
        assert!(env.wifi_game_mode(false).unwrap().no_wifi);
        // A tampered journal entry is refused.
        for (i, s) in [("x", "backgroundScan"), (g, "somethingElse")] {
            let op = RevertOp::WlanSetting {
                interface: i.into(),
                setting: s.into(),
                value: true,
            };
            assert!(st.reverter().revert(&op).is_err(), "{i} {s}");
        }
        assert!(st
            .reverter()
            .revert(&RevertOp::FirewallRule {
                name: "User's own rule".into()
            })
            .is_err());
        assert!(st
            .reverter()
            .revert(&RevertOp::QosPolicy {
                exe: r"..\..\Other".into()
            })
            .is_err());
        assert!(valid_guid(g) && !valid_guid("{0123}"));
    }
}
