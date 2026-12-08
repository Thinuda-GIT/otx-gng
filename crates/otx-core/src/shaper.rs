//! Traffic Shaper, driver-free:
//! * Block: Windows Firewall rules (outbound + inbound) for the app's executable paths, grouped
//!   "OTX.GNG" and named so they can always be found and removed.
//! * Limit: Policy-based QoS throttle (outbound only), written as local QoS policy values and
//!   applied with a Group Policy refresh. UNVERIFIED on every Windows edition: if Windows ignores
//!   the policy, nothing breaks, the limit simply has no effect (the UI labels limits Experimental).
//!
//! Everything is journaled. Focus mode rules are `Persistent` (they stay across restarts until Focus
//! mode is turned off, "Restore normal internet" or Revert everything; D-v3-05). "Pause during
//! play" blocks are `Session` scope: the end of the session, or recovery after a crash, removes them.
//! Safeguards (`otx_monitor::policy::shape_verdict`): never Windows networking, anti-cheat, voice or
//! streaming apps, or programs signed by a protected or anti-cheat publisher; every running game
//! (the session's, the one the app detected, and any running program the process list calls a game)
//! and launchers while a game runs are suspended (Step 11.7). The rules are saved in the data
//! folder (`shaper_rules.json`) so suspension and re-application keep working after a Core restart.

use crate::journal::{Entry, RevertOp};
use crate::process::ActionError;
use crate::state::CoreState;
use otx_monitor::policy::ShapeVerdict;
use otx_protocol::{ActionResult, ErrorCode, Response, ShaperAction, ShaperRuleSpec};
use windows::core::BSTR;
use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, NetFwPolicy2, NetFwRule, NET_FW_ACTION_BLOCK, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_IN, NET_FW_RULE_DIR_OUT,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::GroupPolicy::RefreshPolicyEx;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS};
use winreg::RegKey;

pub const GROUP: &str = "OTX.GNG";
const QOS_KEY: &str = r"SOFTWARE\Policies\Microsoft\Windows\QoS";

/// Games running now: the session's game, the game the app detected (sent with the rules), and any
/// running program the process list marks as a game.
pub fn running_games(state: &CoreState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |e: String| {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&e)) {
            out.push(e);
        }
    };
    let session = state
        .session
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .and_then(|a| a.game_exe.clone());
    if let Some(g) = session {
        add(g);
    }
    if let Some(g) = state.focus_game.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        add(g);
    }
    for p in otx_monitor::nt::processes().unwrap_or_default() {
        if otx_monitor::policy::lookup(&p.name).is_some_and(|k| k.category == "game") {
            add(p.name);
        }
    }
    out
}

/// Why a rule for `exe` is left alone right now, if it is: a running game, launchers while a game
/// runs, or an app on the user's "keep untouched" list.
pub fn held_back(state: &CoreState, exe: &str, games: &[String]) -> Option<String> {
    for g in games {
        if let ShapeVerdict::Suspended(why) = otx_monitor::policy::shape_verdict(exe, Some(g)) {
            return Some(format!("{exe}: paused because {why}"));
        }
    }
    let lower = exe.to_ascii_lowercase();
    if state.keep.lock().unwrap_or_else(|p| p.into_inner()).contains(&lower) {
        return Some(format!("{exe}: left alone (on your keep-untouched list)"));
    }
    None
}

/// A program file signed by a protected (Windows, security) or anti-cheat publisher is never
/// blocked or limited, whatever it is called.
pub fn signer_refusal(state: &CoreState, path: &str) -> Option<&'static str> {
    let signer = state.platform.file_signer(path)?;
    if otx_monitor::policy::is_anticheat_signer(&signer) {
        Some("signed by an anti-cheat publisher")
    } else if otx_monitor::policy::is_protected_signer(&signer) {
        Some("signed by a protected publisher")
    } else {
        None
    }
}

const RULES_FILE: &str = "shaper_rules.json";

/// The saved Focus mode rules; a missing or broken file, or a rule that is never allowed, is dropped.
pub fn load_rules(dir: &std::path::Path) -> Vec<ShaperRuleSpec> {
    std::fs::read(dir.join(RULES_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<ShaperRuleSpec>>(&b).ok())
        .map(|v| {
            v.into_iter()
                .filter(|r| !matches!(otx_monitor::policy::shape_verdict(&r.exe, None), ShapeVerdict::Never(_)))
                .take(64)
                .collect()
        })
        .unwrap_or_default()
}

fn save_rules(state: &CoreState, rules: &[ShaperRuleSpec]) {
    *state.shaper_rules.lock().unwrap_or_else(|p| p.into_inner()) = rules.to_vec();
    let tmp = state.data_dir.join(format!("{RULES_FILE}.tmp"));
    let saved = serde_json::to_vec(rules)
        .map_err(|e| e.to_string())
        .and_then(|b| std::fs::write(&tmp, b).map_err(|e| e.to_string()))
        .and_then(|_| std::fs::rename(&tmp, state.data_dir.join(RULES_FILE)).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        tracing::warn!(error = %e, "could not save the Focus mode rules");
    }
}

fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn policy() -> Result<INetFwPolicy2, String> {
    com();
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.map_err(|e| format!("Windows Firewall is not available: {e}"))
}

pub fn rule_name(exe: &str, path_index: usize, inbound: bool) -> String {
    format!("{GROUP}: block {exe} #{path_index} {}", if inbound { "in" } else { "out" })
}

pub fn add_block(name: &str, path: &str, inbound: bool) -> Result<(), String> {
    let rules = unsafe { policy()?.Rules() }.map_err(|e| e.to_string())?;
    let rule: INetFwRule = unsafe { CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.to_string())?;
    unsafe {
        rule.SetName(&BSTR::from(name)).map_err(|e| e.to_string())?;
        rule.SetDescription(&BSTR::from(
            "Rule from OTX.GNG (Focus mode or pause during play). Removed when you turn Focus mode off or the game session ends; \"Restore normal internet\" in OTX.GNG removes all of them.",
        ))
        .map_err(|e| e.to_string())?;
        rule.SetApplicationName(&BSTR::from(path)).map_err(|e| e.to_string())?;
        rule.SetAction(NET_FW_ACTION_BLOCK).map_err(|e| e.to_string())?;
        rule.SetDirection(if inbound { NET_FW_RULE_DIR_IN } else { NET_FW_RULE_DIR_OUT })
            .map_err(|e| e.to_string())?;
        rule.SetProfiles(NET_FW_PROFILE2_ALL.0).map_err(|e| e.to_string())?;
        rule.SetGrouping(&BSTR::from(GROUP)).map_err(|e| e.to_string())?;
        rule.SetEnabled(VARIANT_TRUE).map_err(|e| e.to_string())?;
        rules.Add(&rule).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Removes every rule with this name (Remove deletes one match per call).
pub fn remove_rule(name: &str) -> Result<(), String> {
    let rules = unsafe { policy()?.Rules() }.map_err(|e| e.to_string())?;
    for _ in 0..16 {
        let Ok(rule) = (unsafe { rules.Item(&BSTR::from(name)) }) else {
            return Ok(());
        };
        // Only rules in OTX.GNG's own group: a rule someone else gave the same name stays.
        let group = unsafe { rule.Grouping() }.map(|g| g.to_string()).unwrap_or_default();
        if group != GROUP {
            return Err(format!("firewall rule {name:?} isn't in the {GROUP} group, so it was left alone"));
        }
        unsafe { rules.Remove(&BSTR::from(name)) }.map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
pub fn rule_exists(name: &str) -> bool {
    policy().ok().and_then(|p| unsafe { p.Rules() }.ok()).is_some_and(|r| {
        unsafe { r.Item(&BSTR::from(name)) }
            .is_ok_and(|rule| unsafe { rule.Enabled() }.is_ok_and(|e| e != windows::Win32::Foundation::VARIANT_FALSE))
    })
}

/// Session "pause during play" rules: same group, different name from Focus mode rules.
pub fn pause_rule_name(exe: &str, path_index: usize, inbound: bool) -> String {
    format!("{GROUP}: pause {exe} #{path_index} {}", if inbound { "in" } else { "out" })
}

pub fn qos_name(exe: &str) -> String {
    format!("OTX.GNG limit {exe}")
}

fn refresh_policy() {
    // RP_FORCE = 1: reapply even if unchanged.
    let _ = unsafe { RefreshPolicyEx(true, 1) };
}

pub fn add_qos(exe: &str, up_kbps: u32) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(format!(r"{QOS_KEY}\{}", qos_name(exe)))
        .map_err(|e| e.to_string())?;
    let set = |n: &str, v: &str| k.set_value(n, &v.to_string()).map_err(|e| e.to_string());
    set("Version", "1.0")?;
    set("Application Name", exe)?;
    set("Protocol", "*")?;
    set("Local Port", "*")?;
    set("Local IP", "*")?;
    set("Local IP Prefix Length", "*")?;
    set("Remote Port", "*")?;
    set("Remote IP", "*")?;
    set("Remote IP Prefix Length", "*")?;
    set("DSCP Value", "-1")?;
    set("Throttle Rate", &(up_kbps.clamp(64, 1_000_000)).to_string())?;
    refresh_policy();
    Ok(())
}

pub fn remove_qos(exe: &str) -> Result<(), String> {
    match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(QOS_KEY, KEY_ALL_ACCESS) {
        Ok(k) => match k.delete_subkey_all(qos_name(exe)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    refresh_policy();
    Ok(())
}

/// Uninstall clean-up (Step 17): removes every firewall rule in the OTX.GNG group whose name
/// starts with "OTX.GNG: " and every "OTX.GNG limit …" QoS policy, journaled or not (a journal
/// lost to a crash or a deleted data folder must not leave rules behind). Returns (rules, policies).
pub fn sweep() -> (u32, u32) {
    let mut rules_removed = 0;
    if let Ok(rules) = policy().and_then(|p| unsafe { p.Rules() }.map_err(|e| e.to_string())) {
        for name in otx_rule_names(&rules) {
            if remove_rule(&name).is_ok() {
                rules_removed += 1;
            }
        }
    }
    let mut policies_removed = 0;
    if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(QOS_KEY, KEY_ALL_ACCESS) {
        let ours: Vec<String> = k.enum_keys().flatten().filter(|n| n.starts_with("OTX.GNG limit ")).collect();
        for n in ours {
            if k.delete_subkey_all(&n).is_ok() {
                policies_removed += 1;
            }
        }
        if policies_removed > 0 {
            refresh_policy();
        }
    }
    (rules_removed, policies_removed)
}

/// Names of OTX.GNG's own rules: right group and our name prefix (a same-named rule in another
/// group is never touched).
fn otx_rule_names(rules: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwRules) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for_each_rule(rules, |name, group| {
        // Two rules can share a name; `remove_rule` removes by name, so list it once.
        if group == GROUP && name.starts_with("OTX.GNG: ") && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    });
    out
}

/// Calls `f(name, group)` for every firewall rule (read-only).
fn for_each_rule(rules: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwRules, mut f: impl FnMut(&str, &str)) {
    use windows::core::{IUnknown, Interface};
    use windows::Win32::System::Com::IDispatch;
    use windows::Win32::System::Ole::IEnumVARIANT;
    use windows::Win32::System::Variant::VARIANT;
    let Ok(en) = unsafe { rules._NewEnum() }.and_then(|u: IUnknown| u.cast::<IEnumVARIANT>()) else {
        return;
    };
    // A firewall holds a few thousand rules at most; the cap only guards against a broken enumerator.
    for _ in 0..200_000 {
        let mut v = [VARIANT::default()];
        let mut got = 0u32;
        if unsafe { en.Next(&mut v, &mut got) } != windows::Win32::Foundation::S_OK || got == 0 {
            break;
        }
        // The enumerator hands rules back as VT_DISPATCH; `TryFrom<&VARIANT> for IUnknown` only
        // accepts VT_UNKNOWN, so try IDispatch first and keep IUnknown as a fallback.
        let rule = IDispatch::try_from(&v[0])
            .and_then(|d| d.cast::<INetFwRule>())
            .or_else(|_| IUnknown::try_from(&v[0]).and_then(|u| u.cast::<INetFwRule>()));
        let Ok(rule) = rule else {
            continue;
        };
        let name = unsafe { rule.Name() }.map(|n| n.to_string()).unwrap_or_default();
        let group = unsafe { rule.Grouping() }.map(|g| g.to_string()).unwrap_or_default();
        f(&name, &group);
    }
}

/// Distinct full paths of running processes with this exe name.
pub fn paths_of(exe: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let devices = otx_monitor::dos_device_map();
    for p in otx_monitor::nt::processes().unwrap_or_default() {
        if p.name.eq_ignore_ascii_case(exe) {
            if let Some(nt) = otx_monitor::nt::image_nt_path(p.pid) {
                let dos = otx_monitor::calc::nt_to_dos(&nt, &devices);
                if !out.iter().any(|x| x.eq_ignore_ascii_case(&dos)) {
                    out.push(dos);
                }
            }
        }
    }
    out
}

fn err(code: ErrorCode, m: impl Into<String>) -> ActionError {
    ActionError { code, message: m.into() }
}

/// Replaces the active shaper rules with `rules`. `game` is the game the app detected (None = none),
/// held back like the session's game.
pub fn apply(state: &CoreState, rules: &[ShaperRuleSpec], game: Option<&str>, dry_run: bool) -> Result<Response, ActionError> {
    if game.is_some_and(|g| !crate::keep::name_ok(g)) {
        return Err(err(ErrorCode::Validation, "the game must be a plain exe name"));
    }
    if !(dry_run || state.dry_run) {
        *state.focus_game.lock().unwrap_or_else(|p| p.into_inner()) = game.map(str::to_string);
    }
    apply_rules(state, rules, dry_run)
}

fn apply_rules(state: &CoreState, rules: &[ShaperRuleSpec], dry_run: bool) -> Result<Response, ActionError> {
    if state.safe_mode {
        return Err(err(ErrorCode::SafeMode, "Safe Mode is on, so the Core makes no changes."));
    }
    if rules.len() > 64 {
        return Err(err(ErrorCode::Validation, "too many rules"));
    }
    for r in rules {
        if let ShapeVerdict::Never(why) = otx_monitor::policy::shape_verdict(&r.exe, None) {
            return Err(err(
                ErrorCode::ProtectedProcess,
                format!("{} is never blocked or limited: {why}.", r.exe),
            ));
        }
    }
    let dry = dry_run || state.dry_run;
    let _one_at_a_time = state.shaper_lock.lock().unwrap_or_else(|p| p.into_inner());
    let mut changes = Vec::new();
    if !dry {
        clear_focus(state);
        save_rules(state, rules);
    }
    let games = running_games(state);
    let held: Vec<Option<String>> = rules.iter().map(|r| held_back(state, &r.exe, &games)).collect();
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    for (r, held) in rules.iter().zip(held) {
        if let Some(why) = held {
            changes.push(why);
            continue;
        }
        match r.action {
            ShaperAction::Block => {
                let paths = paths_of(&r.exe);
                if paths.is_empty() {
                    changes.push(format!(
                        "{}: not running, nothing to block now (rules use the app's full path)",
                        r.exe
                    ));
                    continue;
                }
                for (i, path) in paths.iter().enumerate() {
                    if let Some(why) = signer_refusal(state, path) {
                        changes.push(format!("{}: left alone ({why})", r.exe));
                        continue;
                    }
                    for inbound in [false, true] {
                        let name = rule_name(&r.exe, i, inbound);
                        if dry {
                            changes.push(format!("Would add firewall rule \"{name}\""));
                            continue;
                        }
                        let id = crate::server::random_hex(8);
                        j.record(Entry {
                            id: id.clone(),
                            created_unix: crate::process::now_unix(),
                            title: format!("Blocked {} ({})", r.exe, if inbound { "in" } else { "out" }),
                            detail: path.clone(),
                            scope: crate::journal::ChangeScope::Persistent,
                            revert: RevertOp::FirewallRule { name: name.clone() },
                        })
                        .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
                        match state.platform.firewall_add_block(&name, path, inbound) {
                            Ok(()) => changes.push(format!("Blocked {} {}", r.exe, if inbound { "inbound" } else { "outbound" })),
                            Err(e) => {
                                let _ = j.forget(&id);
                                changes.push(format!("{}: firewall rule failed ({e})", r.exe));
                            }
                        }
                    }
                }
            }
            ShaperAction::Limit => {
                let up = r.up_kbps.unwrap_or(1000);
                if let Some(why) = paths_of(&r.exe).iter().find_map(|p| signer_refusal(state, p)) {
                    changes.push(format!("{}: left alone ({why})", r.exe));
                    continue;
                }
                if dry {
                    changes.push(format!("Would limit {} upload to {up} kbps (QoS policy)", r.exe));
                    continue;
                }
                let id = crate::server::random_hex(8);
                j.record(Entry {
                    id: id.clone(),
                    created_unix: crate::process::now_unix(),
                    title: format!("Limited {} upload to {up} kbps", r.exe),
                    detail: "Policy-based QoS (experimental)".into(),
                    scope: crate::journal::ChangeScope::Persistent,
                    revert: RevertOp::QosPolicy { exe: r.exe.clone() },
                })
                .map_err(|e| err(ErrorCode::Internal, e.to_string()))?;
                match state.platform.qos_add(&r.exe, up) {
                    Ok(()) => changes.push(format!("Limited {} upload to {up} kbps", r.exe)),
                    Err(e) => {
                        let _ = j.forget(&id);
                        changes.push(format!("{}: QoS policy failed ({e})", r.exe));
                    }
                }
            }
        }
    }
    Ok(Response::Action(ActionResult {
        dry_run: dry,
        changes,
        change_id: None,
    }))
}

/// Removes the Focus mode rules (persistent scope) but not a session's "pause during play" blocks.
fn clear_focus(state: &CoreState) -> u32 {
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    let (ok, _) = j
        .revert_where(&state.reverter(), |e| {
            e.scope == crate::journal::ChangeScope::Persistent
                && matches!(e.revert, RevertOp::FirewallRule { .. } | RevertOp::QosPolicy { .. })
        })
        .unwrap_or((0, 0));
    ok
}

/// Removes every shaper rule OTX.GNG added (the "Restore normal internet" button), including a
/// session's "pause during play" blocks, and forgets the Focus rules.
pub fn restore(state: &CoreState) -> u32 {
    let _one_at_a_time = state.shaper_lock.lock().unwrap_or_else(|p| p.into_inner());
    save_rules(state, &[]);
    let mut j = state.journal.lock().unwrap_or_else(|p| p.into_inner());
    let (ok, _) = j
        .revert_where(&state.reverter(), |e| {
            matches!(e.revert, RevertOp::FirewallRule { .. } | RevertOp::QosPolicy { .. })
        })
        .unwrap_or((0, 0));
    ok
}

/// Focus mode is on and a game started or ended (or the keep-untouched list changed): apply the
/// same rules again, so a rule for the
/// game or its launcher is suspended while it runs and comes back when it closes.
pub fn reapply(state: &CoreState) {
    let rules = state.shaper_rules.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if rules.is_empty() || state.dry_run {
        return;
    }
    if let Err(e) = apply_rules(state, &rules, false) {
        tracing::warn!(error = %e.message, "could not re-apply Focus mode rules");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read-only: the enumerator must hand back real rules (Windows ships hundreds), or the uninstall
    /// sweep would silently find nothing. Regression test for the VT_DISPATCH conversion.
    #[test]
    fn rule_enumerator_reads_rules() {
        let Ok(rules) = policy().and_then(|p| unsafe { p.Rules() }.map_err(|e| e.to_string())) else {
            eprintln!("Windows Firewall isn't available here; skipped");
            return;
        };
        let mut seen = 0;
        for_each_rule(&rules, |name, _| {
            if !name.is_empty() {
                seen += 1;
            }
        });
        let count = unsafe { rules.Count() }.unwrap_or(0);
        assert!(count == 0 || seen > 0, "{count} rules exist but the enumerator returned none");
    }

    #[test]
    fn essential_apps_are_never_shaped() {
        for e in [
            "svchost.exe",
            "lsass.exe",
            "vgc.exe",
            "EasyAntiCheat.exe",
            "otx-core.exe",
            "System",
            "C:\\x\\a.exe",
            "a\"b.exe",
        ] {
            assert!(matches!(otx_monitor::policy::shape_verdict(e, None), ShapeVerdict::Never(_)), "{e}");
        }
        for e in ["OneDrive.exe", "steam.exe", "chrome.exe"] {
            assert_eq!(otx_monitor::policy::shape_verdict(e, None), ShapeVerdict::Allowed, "{e}");
        }
        assert_eq!(rule_name("x.exe", 0, true), "OTX.GNG: block x.exe #0 in");
    }

    /// Adds and removes a real firewall rule for a throwaway exe path that is never run.
    /// Needs an elevated shell: `cargo test -p otx-core -- --ignored firewall`.
    #[test]
    #[ignore]
    fn firewall_rule_round_trip() {
        if !crate::platform::system_changes_allowed() {
            eprintln!("skipped: changes the real firewall; set OTX_ALLOW_SYSTEM_CHANGES=1 (CI runners only)");
            return;
        }
        let name = "OTX.GNG: test rule (safe to delete)";
        add_block(name, r"C:\otx-gng-test\does-not-exist.exe", false).unwrap();
        assert!(rule_exists(name));
        remove_rule(name).unwrap();
        assert!(!rule_exists(name));
    }

    /// The uninstaller's sweep finds rules and policies the journal doesn't know about.
    /// CI only (elevated runner, `OTX_ALLOW_SYSTEM_CHANGES=1`).
    #[test]
    #[ignore]
    fn sweep_removes_unjournaled_rules_and_policies() {
        if !crate::platform::system_changes_allowed() {
            eprintln!("skipped: changes the real firewall; set OTX_ALLOW_SYSTEM_CHANGES=1 (CI runners only)");
            return;
        }
        let name = rule_name("otx-sweep-test.exe", 0, false);
        add_block(&name, r"C:\otx-gng-test\otx-sweep-test.exe", false).unwrap();
        add_qos("otx-sweep-test.exe", 512).unwrap();
        let (rules, policies) = sweep();
        assert!(rules >= 1 && policies >= 1, "{rules} {policies}");
        assert!(!rule_exists(&name));
        let left = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(format!(r"{QOS_KEY}\{}", qos_name("otx-sweep-test.exe")));
        assert!(left.is_err());
    }
}
