//! Windows 11 power mode ("Best performance"), set through the documented powrprof API:
//! `PowerGetUserConfiguredACPowerMode` / `PowerSetUserConfiguredACPowerMode` and the DC pair.
//! Source: https://learn.microsoft.com/en-us/windows/win32/api/powrprof/nf-powrprof-powersetuserconfiguredacpowermode
//!
//! The functions exist only on Windows 11, so they are looked up at run time; linking them would
//! stop the Core from starting on Windows 10. Only the three documented GUIDs are ever written.

use windows::core::{s, w, GUID};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// GUID_POWER_MODE_BEST_EFFICIENCY
pub const BEST_EFFICIENCY: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
/// GUID_POWER_MODE_NONE (the balanced default)
pub const BALANCED: &str = "00000000-0000-0000-0000-000000000000";
/// GUID_POWER_MODE_BEST_PERFORMANCE
pub const BEST_PERFORMANCE: &str = "ded574b5-45a0-4f42-8737-46345c09c238";

/// Only the documented modes may be written (also guards journal undo data, which is a file).
pub fn is_documented_mode(guid: &str) -> bool {
    [BEST_EFFICIENCY, BALANCED, BEST_PERFORMANCE].contains(&guid.to_ascii_lowercase().as_str())
}

pub fn name(guid: &str) -> &'static str {
    match guid.to_ascii_lowercase().as_str() {
        BEST_EFFICIENCY => "Best power efficiency",
        BALANCED => "Balanced",
        BEST_PERFORMANCE => "Best performance",
        _ => "unknown",
    }
}

type GetFn = unsafe extern "system" fn(*mut GUID) -> u32;
type SetFn = unsafe extern "system" fn(*const GUID) -> u32;

fn lookup(name: windows::core::PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    // SAFETY: loads a system DLL from System32 only; the module stays loaded for the process.
    unsafe {
        let m = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, name)
    }
}

/// The user-configured mode for AC (`ac = true`) or battery. `None` when the API is missing
/// (Windows 10) or fails.
pub fn get(ac: bool) -> Option<String> {
    let f = lookup(if ac {
        s!("PowerGetUserConfiguredACPowerMode")
    } else {
        s!("PowerGetUserConfiguredDCPowerMode")
    })?;
    // SAFETY: the export has the documented signature `DWORD (GUID*)`.
    let f: GetFn = unsafe { std::mem::transmute(f) };
    let mut g = GUID::zeroed();
    // SAFETY: `g` is a valid out pointer.
    (unsafe { f(&mut g) } == 0).then(|| format!("{g:?}").to_ascii_lowercase())
}

pub fn set(ac: bool, guid: &str) -> Result<(), String> {
    if !is_documented_mode(guid) {
        return Err(format!("refusing an undocumented power mode {guid}"));
    }
    let g = GUID::try_from(guid).map_err(|_| format!("bad GUID {guid}"))?;
    let f = lookup(if ac {
        s!("PowerSetUserConfiguredACPowerMode")
    } else {
        s!("PowerSetUserConfiguredDCPowerMode")
    })
    .ok_or("power modes need Windows 11")?;
    // SAFETY: the export has the documented signature `DWORD (const GUID*)`.
    let f: SetFn = unsafe { std::mem::transmute(f) };
    // SAFETY: `g` lives for the call.
    match unsafe { f(&g) } {
        0 => Ok(()),
        e => Err(format!("Windows refused the power mode change (error {e})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_documented_modes_are_accepted() {
        assert!(is_documented_mode(BEST_PERFORMANCE));
        assert!(is_documented_mode(&BALANCED.to_uppercase()));
        assert!(!is_documented_mode("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")); // a power plan, not a mode
        assert!(set(true, "not-a-guid").is_err());
        assert_eq!(name(BEST_EFFICIENCY), "Best power efficiency");
    }

    /// Read-only: works on Windows 11, returns None on Windows 10. Never writes.
    #[test]
    fn reading_the_mode_is_harmless() {
        if let Some(g) = get(true) {
            assert_eq!(g.len(), 36, "{g}");
        }
    }
}
