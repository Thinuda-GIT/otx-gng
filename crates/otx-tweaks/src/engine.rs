//! The one generic tweak engine: check → snapshot → apply → verify → (rollback on failure);
//! revert restores the snapshot, never a guessed default.

use crate::model::{Manifest, Op, Prev, Root, Scope, StartType};

/// System access. `WinSys` implements it for real; tests use `FakeSys`.
pub trait Sys {
    fn scope(&self) -> Scope;
    fn reg_get(&self, root: Root, key: &str, name: &str) -> Result<Option<crate::model::RegValue>, String>;
    fn reg_set(&self, root: Root, key: &str, name: &str, value: &crate::model::RegValue) -> Result<(), String>;
    fn reg_delete(&self, root: Root, key: &str, name: &str) -> Result<(), String>;
    /// None when the service is not installed.
    fn service_start(&self, name: &str) -> Result<Option<StartType>, String>;
    fn set_service_start(&self, name: &str, start: StartType) -> Result<(), String>;
    fn active_scheme(&self) -> Result<String, String>;
    fn set_active_scheme(&self, scheme: &str) -> Result<(), String>;
    /// Creates (or finds) a high-performance scheme and returns its GUID.
    fn performance_scheme(&self) -> Result<String, String>;
    fn power_ac(&self, scheme: &str, subgroup: &str, setting: &str) -> Result<u32, String>;
    fn set_power_ac(&self, scheme: &str, subgroup: &str, setting: &str, value: u32) -> Result<(), String>;
    fn spi_get(&self, setting: crate::model::SpiSetting) -> Result<Vec<u32>, String>;
    fn spi_set(&self, setting: crate::model::SpiSetting, value: &[u32]) -> Result<(), String>;
    /// Resolves `$adapterGuid` / `$adapterClassKey`.
    fn resolve(&self, placeholder: &str) -> Result<String, String>;
}

pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Applied,
    NotApplied,
    Partial,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: State,
    pub reason: Option<String>,
}

fn expand(sys: &dyn Sys, key: &str) -> Result<String, String> {
    let mut k = key.to_string();
    for p in ["$adapterClassKey", "$adapterGuid"] {
        if k.contains(p) {
            k = k.replace(p, &sys.resolve(p)?);
        }
    }
    Ok(k)
}

/// Is this single operation already in its desired state?
fn op_applied(sys: &dyn Sys, op: &Op) -> Result<bool, String> {
    Ok(match op {
        Op::Reg { root, key, name, value } => sys.reg_get(*root, &expand(sys, key)?, name)?.as_ref() == Some(value),
        Op::Service { name, start } => match sys.service_start(name)? {
            Some(s) => s == *start,
            None => return Err(format!("the {name} service is not installed")),
        },
        Op::PowerAc { subgroup, setting, value } => {
            let scheme = sys.active_scheme()?;
            sys.power_ac(&scheme, subgroup, setting)? == *value
        }
        Op::PerformanceScheme => {
            let s = sys.active_scheme()?.to_ascii_lowercase();
            s != BALANCED && s != SAVER
        }
        Op::Scheme { guid } => sys.active_scheme()?.eq_ignore_ascii_case(guid),
        Op::Spi { setting, value } => sys.spi_get(*setting)? == *value,
        Op::DxPref { entry, value } => crate::dx::get(&dx_string(sys)?, entry).as_deref() == Some(value.as_str()),
    })
}

fn check_scope(m: &Manifest, sys: &dyn Sys) -> Result<(), String> {
    if m.scope != sys.scope() {
        return Err(format!("{} must be applied from the {:?} side", m.id, m.scope));
    }
    Ok(())
}

pub fn check(m: &Manifest, sys: &dyn Sys) -> Status {
    if let Some(r) = &m.unsupported {
        return Status {
            state: State::Unsupported,
            reason: Some(r.clone()),
        };
    }
    let mut applied = 0;
    for op in &m.ops {
        match op_applied(sys, op) {
            Ok(true) => applied += 1,
            Ok(false) => {}
            Err(e) => {
                return Status {
                    state: State::Unsupported,
                    reason: Some(format!("Not available on this PC: {e}.")),
                }
            }
        }
    }
    let state = if applied == m.ops.len() {
        State::Applied
    } else if applied == 0 {
        State::NotApplied
    } else {
        State::Partial
    };
    Status { state, reason: None }
}

/// Reads the current value for one op (the snapshot).
fn snapshot(sys: &dyn Sys, op: &Op) -> Result<Prev, String> {
    Ok(match op {
        Op::Reg { root, key, name, .. } => {
            let key = expand(sys, key)?;
            Prev::Reg {
                root: *root,
                value: sys.reg_get(*root, &key, name)?,
                key,
                name: name.clone(),
            }
        }
        Op::Service { name, .. } => Prev::Service {
            name: name.clone(),
            start: sys
                .service_start(name)?
                .ok_or_else(|| format!("the {name} service is not installed"))?,
        },
        Op::PowerAc { subgroup, setting, .. } => {
            let scheme = sys.active_scheme()?;
            Prev::PowerAc {
                value: sys.power_ac(&scheme, subgroup, setting)?,
                scheme,
                subgroup: subgroup.clone(),
                setting: setting.clone(),
            }
        }
        Op::PerformanceScheme | Op::Scheme { .. } => Prev::Scheme {
            scheme: sys.active_scheme()?,
        },
        Op::Spi { setting, .. } => Prev::Spi {
            setting: *setting,
            value: sys.spi_get(*setting)?,
        },
        Op::DxPref { entry, .. } => Prev::DxPref {
            entry: entry.clone(),
            value: crate::dx::get(&dx_string(sys)?, entry),
        },
    })
}

/// The DirectX preferences string (empty when Windows has none yet).
fn dx_string(sys: &dyn Sys) -> Result<String, String> {
    if sys.scope() != crate::model::Scope::User {
        return Err("DirectX graphics preferences are per user".into());
    }
    Ok(match sys.reg_get(crate::model::Root::Hkcu, crate::dx::KEY, crate::dx::VALUE)? {
        Some(crate::model::RegValue::Sz(s)) => s,
        _ => String::new(),
    })
}

/// Writes one entry (`None` removes it); removes the value when nothing is left.
fn dx_write(sys: &dyn Sys, entry: &str, value: Option<&str>) -> Result<(), String> {
    if !crate::dx::valid_part(entry) || value.is_some_and(|v| !crate::dx::valid_part(v)) {
        return Err("refused: unexpected DirectX preference data".into());
    }
    let next = crate::dx::set(&dx_string(sys)?, entry, value);
    if next.is_empty() {
        sys.reg_delete(crate::model::Root::Hkcu, crate::dx::KEY, crate::dx::VALUE)
    } else {
        sys.reg_set(
            crate::model::Root::Hkcu,
            crate::dx::KEY,
            crate::dx::VALUE,
            &crate::model::RegValue::Sz(next),
        )
    }
}

fn describe(op: &Op, prev: &Prev) -> String {
    match (op, prev) {
        (Op::Reg { root, name, value, .. }, Prev::Reg { key, value: old, .. }) => format!(
            "{}\\{key}\\{name}: {} → {}",
            if *root == Root::Hklm { "HKLM" } else { "HKCU" },
            old.as_ref().map(show).unwrap_or_else(|| "(not set)".into()),
            show(value)
        ),
        (Op::Service { name, start }, Prev::Service { start: old, .. }) => format!("Service {name}: {old:?} → {start:?}"),
        (Op::PowerAc { value, .. }, Prev::PowerAc { value: old, .. }) => format!("Active power plan setting: {old} → {value}"),
        (Op::PerformanceScheme, Prev::Scheme { scheme }) => format!("Power plan: {scheme} → high-performance plan"),
        (Op::Scheme { guid }, Prev::Scheme { scheme }) => format!("Power plan: {scheme} → {guid}"),
        (Op::Spi { setting, value }, Prev::Spi { value: old, .. }) => format!("{setting:?}: {old:?} → {value:?}"),
        (Op::DxPref { entry, value }, Prev::DxPref { value: old, .. }) => format!(
            "HKCU\\{}\\{} entry {entry}: {} → {value}",
            crate::dx::KEY,
            crate::dx::VALUE,
            old.as_deref().unwrap_or("not set")
        ),
        _ => "change".into(),
    }
}

fn show(v: &crate::model::RegValue) -> String {
    match v {
        crate::model::RegValue::Dword(d) => format!("0x{d:X}"),
        crate::model::RegValue::Sz(s) => format!("\"{s}\""),
        crate::model::RegValue::MultiSz(v) if v.is_empty() => "(empty list)".into(),
        crate::model::RegValue::MultiSz(v) => format!("{v:?}"),
        crate::model::RegValue::Binary(b) => b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" "),
    }
}

fn write(sys: &dyn Sys, op: &Op, prev: &Prev) -> Result<(), String> {
    match (op, prev) {
        (Op::Reg { root, name, value, .. }, Prev::Reg { key, .. }) => sys.reg_set(*root, key, name, value),
        (Op::Service { name, start }, _) => sys.set_service_start(name, *start),
        (Op::PowerAc { subgroup, setting, value }, Prev::PowerAc { scheme, .. }) => sys.set_power_ac(scheme, subgroup, setting, *value),
        (Op::PerformanceScheme, _) => {
            let s = sys.performance_scheme()?;
            sys.set_active_scheme(&s)
        }
        (Op::Scheme { guid }, _) => sys.set_active_scheme(guid),
        (Op::Spi { setting, value }, _) => sys.spi_set(*setting, value),
        (Op::DxPref { entry, value }, _) => dx_write(sys, entry, Some(value)),
        _ => Err("internal: snapshot does not match operation".into()),
    }
}

/// Restores one snapshot.
pub fn restore(sys: &dyn Sys, prev: &Prev) -> Result<(), String> {
    match prev {
        Prev::Reg {
            root,
            key,
            name,
            value: Some(v),
        } => sys.reg_set(*root, key, name, v),
        Prev::Reg {
            root,
            key,
            name,
            value: None,
        } => sys.reg_delete(*root, key, name),
        // Rule 3.1.7: an undo never switches Windows Update off again. If it was Disabled before
        // the repair, it goes back to Manual (its default) instead (D-v3-32).
        Prev::Service { name, start } if name.eq_ignore_ascii_case("wuauserv") && *start == StartType::Disabled => {
            sys.set_service_start(name, StartType::Manual)
        }
        Prev::Service { name, start } => sys.set_service_start(name, *start),
        Prev::PowerAc {
            scheme,
            subgroup,
            setting,
            value,
        } => sys.set_power_ac(scheme, subgroup, setting, *value),
        Prev::Scheme { scheme } => sys.set_active_scheme(scheme),
        Prev::Spi { setting, value } => sys.spi_set(*setting, value),
        Prev::DxPref { entry, value } => dx_write(sys, entry, value.as_deref()),
    }
}

pub struct Applied {
    pub prev: Vec<Prev>,
    pub changes: Vec<String>,
}

/// Applies a manifest. On any failure, already-written operations are rolled back.
pub fn apply(m: &Manifest, sys: &dyn Sys, dry_run: bool) -> Result<Applied, String> {
    check_scope(m, sys)?;
    if let Some(r) = &m.unsupported {
        return Err(r.clone());
    }
    let mut prev = Vec::new();
    let mut changes = Vec::new();
    for op in &m.ops {
        let p = snapshot(sys, op)?;
        changes.push(describe(op, &p));
        prev.push(p);
    }
    if dry_run {
        return Ok(Applied { prev, changes });
    }
    for (i, (op, p)) in m.ops.iter().zip(&prev).enumerate() {
        if let Err(e) = write(sys, op, p) {
            for q in prev[..i].iter().rev() {
                let _ = restore(sys, q);
            }
            return Err(format!("{e} (earlier steps were rolled back)"));
        }
    }
    // Verify.
    let status = check(m, sys);
    if status.state != State::Applied {
        for q in prev.iter().rev() {
            let _ = restore(sys, q);
        }
        return Err("Windows did not keep the new values, so they were rolled back.".into());
    }
    Ok(Applied { prev, changes })
}

/// Journal id of the boost's power-plan change on Windows without power modes (Windows 10).
pub const SESSION_POWER: &str = "session-power";

/// Undo data comes from the journal file. Before the Core (SYSTEM) writes it back, every snapshot
/// must name a setting the tweak's own manifest touches, so an edited journal cannot turn
/// "revert" into an arbitrary registry, service or power write (Step 1 review; rule 3.1.11).
pub fn prev_matches_manifest(id: &str, prev: &[Prev]) -> Result<(), String> {
    // The boost's power-plan fallback (no Windows 11 power modes) journals only the previous
    // scheme GUID under this id; it has no manifest, so check exactly that shape.
    if id == SESSION_POWER {
        return match prev {
            [Prev::Scheme { scheme }] if is_guid(scheme) => Ok(()),
            _ => Err(format!(
                "the journal's undo data for {id} is not one power plan, so it was not reverted"
            )),
        };
    }
    let all = crate::model::all_manifests();
    let m = all.iter().find(|m| m.id == id).ok_or_else(|| format!("unknown tweak {id}"))?;
    for p in prev {
        let ok = m.ops.iter().any(|op| match (op, p) {
            (
                Op::Reg { root, key, name, .. },
                Prev::Reg {
                    root: r2,
                    key: k2,
                    name: n2,
                    ..
                },
            ) => root == r2 && name.eq_ignore_ascii_case(n2) && key_matches(key, k2),
            (Op::Service { name, .. }, Prev::Service { name: n2, .. }) => name.eq_ignore_ascii_case(n2),
            (
                Op::PowerAc { subgroup, setting, .. },
                Prev::PowerAc {
                    subgroup: s2, setting: t2, ..
                },
            ) => subgroup.eq_ignore_ascii_case(s2) && setting.eq_ignore_ascii_case(t2),
            (Op::PerformanceScheme | Op::Scheme { .. }, Prev::Scheme { scheme }) => is_guid(scheme),
            (Op::Spi { setting, .. }, Prev::Spi { setting: s2, .. }) => setting == s2,
            (Op::DxPref { entry, .. }, Prev::DxPref { entry: e2, value }) => {
                entry.eq_ignore_ascii_case(e2) && value.as_deref().is_none_or(crate::dx::valid_part)
            }
            _ => false,
        });
        if !ok {
            return Err(format!(
                "the journal's undo data for {id} does not match the tweak, so it was not reverted"
            ));
        }
    }
    Ok(())
}

fn is_guid(s: &str) -> bool {
    let t = s.strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap_or(s);
    t.len() == 36 && t.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Manifest key (may end in a placeholder) against a resolved key from the journal.
fn key_matches(pattern: &str, key: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix("$adapterGuid") {
        return key.len() > prefix.len()
            && key.is_char_boundary(prefix.len())
            && key[..prefix.len()].eq_ignore_ascii_case(prefix)
            && is_guid(&key[prefix.len()..]);
    }
    if pattern == "$adapterClassKey" {
        let class = crate::win::NET_CLASS;
        return key.len() == class.len() + 5
            && key.is_char_boundary(class.len())
            && key[..class.len()].eq_ignore_ascii_case(class)
            && key[class.len()..].starts_with('\\')
            && key[class.len() + 1..].chars().all(|c| c.is_ascii_digit());
    }
    pattern.eq_ignore_ascii_case(key)
}

/// Reverts from a snapshot, newest first. Returns the first error after trying every step.
pub fn revert(sys: &dyn Sys, prev: &[Prev]) -> Result<(), String> {
    let mut first_err = None;
    for p in prev.iter().rev() {
        if let Err(e) = restore(sys, p) {
            first_err.get_or_insert(e);
        }
    }
    first_err.map_or(Ok(()), Err)
}

#[cfg(test)]
mod prev_tests {
    use super::*;
    use crate::model::{RegValue, Root, StartType};

    fn reg(key: &str, name: &str) -> Prev {
        Prev::Reg {
            root: Root::Hklm,
            key: key.into(),
            name: name.into(),
            value: Some(RegValue::Dword(1)),
        }
    }

    #[test]
    fn undo_never_disables_windows_update() {
        let sys = crate::fake::FakeSys::new(crate::model::Scope::Machine);
        let prev = [Prev::Service {
            name: "wuauserv".into(),
            start: StartType::Disabled,
        }];
        revert(&sys, &prev).unwrap();
        assert_eq!(sys.service_start("wuauserv").unwrap(), Some(StartType::Manual));
        let other = [Prev::Service {
            name: "WSearch".into(),
            start: StartType::Disabled,
        }];
        revert(&sys, &other).unwrap();
        assert_eq!(sys.service_start("WSearch").unwrap(), Some(StartType::Disabled));
    }

    #[test]
    fn edited_undo_data_is_refused() {
        let iface = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\";
        let guid = format!("{iface}{{0b6a3c1e-1111-2222-3333-444455556666}}");
        assert!(prev_matches_manifest("nagle", &[reg(&guid, "TcpAckFrequency"), reg(&guid, "TCPNoDelay")]).is_ok());
        let class = format!(r"{}\0007", crate::win::NET_CLASS);
        assert!(prev_matches_manifest("nic-power", &[reg(&class, "PnPCapabilities")]).is_ok());
        // An IFEO write smuggled into a tweak entry is refused.
        let ifeo = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\x.exe";
        assert!(prev_matches_manifest("nagle", &[reg(ifeo, "Debugger")]).is_err());
        assert!(prev_matches_manifest("nagle", &[reg(&format!(r"{iface}..\..\x"), "TCPNoDelay")]).is_err());
        assert!(prev_matches_manifest("nic-power", &[reg(&format!(r"{}\..\x", crate::win::NET_CLASS), "PnPCapabilities")]).is_err());
        assert!(prev_matches_manifest("no-such-tweak", &[]).is_err());
        // The boost's power-plan fallback: exactly one valid scheme GUID, nothing else.
        let scheme = |s: &str| Prev::Scheme { scheme: s.into() };
        assert!(prev_matches_manifest(SESSION_POWER, &[scheme("381b4222-f694-41f0-9685-ff5bb260df2e")]).is_ok());
        assert!(prev_matches_manifest(SESSION_POWER, &[scheme("{381b4222-f694-41f0-9685-ff5bb260df2e}")]).is_ok());
        assert!(prev_matches_manifest(SESSION_POWER, &[scheme("not-a-guid")]).is_err());
        assert!(prev_matches_manifest(SESSION_POWER, &[]).is_err());
        assert!(prev_matches_manifest(SESSION_POWER, &[reg(ifeo, "Debugger")]).is_err());
        assert!(prev_matches_manifest(
            SESSION_POWER,
            &[
                scheme("381b4222-f694-41f0-9685-ff5bb260df2e"),
                scheme("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
            ]
        )
        .is_err());
        let svc = Prev::Service {
            name: "WinDefend".into(),
            start: StartType::Disabled,
        };
        assert!(prev_matches_manifest("sysmain", &[svc]).is_err());
    }

    /// Every snapshot `apply` produces for every manifest passes the check (no false refusals).
    #[test]
    fn genuine_undo_data_always_passes() {
        for m in crate::model::manifests().iter().filter(|m| m.unsupported.is_none()) {
            let sys = crate::fake::FakeSys::new(m.scope);
            if let Ok(a) = apply(m, &sys, false) {
                prev_matches_manifest(&m.id, &a.prev).unwrap_or_else(|e| panic!("{}: {e}", m.id));
            }
        }
    }
}
