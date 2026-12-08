//! `ProcessAccess`: the ONLY place in OTX.GNG that opens a handle to another process.
//!
//! Rules (MASTER_PROMPT 3.1.1, 3.2, 3.4):
//! * each operation asks for a fixed, minimal set of rights (`Purpose::rights`);
//! * `PROCESS_VM_READ`, `PROCESS_VM_WRITE`, `PROCESS_VM_OPERATION`, `PROCESS_CREATE_THREAD`,
//!   `PROCESS_DUP_HANDLE` and `PROCESS_ALL_ACCESS` can never be requested (tested below);
//! * anti-cheat processes get no handle at all: their image name is read from the kernel
//!   (`NtQuerySystemInformation`, no handle) before anything is opened;
//! * access denied is final: report "Protected by anti-cheat — skipped (this is normal)" and
//!   never retry or escalate;
//! * open, use, close: the handle closes when `ProcessHandle` drops.
//!
//! A test scans the workspace and fails on any direct `OpenProcess` call outside this file.

use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
};

/// Why a handle is opened. Each purpose maps to exactly one set of rights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Image path, creation time, session, exit code: reading only.
    Identify,
    /// Priority, I/O and memory priority, power throttling (EcoQoS), affinity.
    Tune,
    /// Trim a background app's working set.
    TrimWorkingSet,
    /// End task the user explicitly chose.
    Terminate,
}

impl Purpose {
    pub const ALL: [Purpose; 4] = [Purpose::Identify, Purpose::Tune, Purpose::TrimWorkingSet, Purpose::Terminate];

    pub const fn rights(self) -> PROCESS_ACCESS_RIGHTS {
        let q = PROCESS_QUERY_LIMITED_INFORMATION.0;
        PROCESS_ACCESS_RIGHTS(match self {
            Purpose::Identify => q,
            Purpose::Tune => PROCESS_SET_INFORMATION.0 | q,
            Purpose::TrimWorkingSet => PROCESS_SET_QUOTA.0 | q,
            Purpose::Terminate => PROCESS_TERMINATE.0 | q,
        })
    }
}

/// VM_OPERATION 0x8, VM_READ 0x10, VM_WRITE 0x20, DUP_HANDLE 0x40, CREATE_THREAD 0x2.
pub const FORBIDDEN_RIGHTS: u32 = 0x0002 | 0x0008 | 0x0010 | 0x0020 | 0x0040;
/// PROCESS_ALL_ACCESS.
pub const ALL_ACCESS: u32 = 0x001F_FFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// An anti-cheat process: no handle was opened.
    AntiCheat(String),
    /// Signed by a security or anti-cheat vendor on the never-touch list: no handle was opened.
    ProtectedSigner(String),
    /// Windows refused (often anti-cheat or a protected process). Never retried.
    Denied,
    /// The process has exited or the PID is invalid.
    Gone,
    /// The kernel did not report the image path, so anti-cheat could not be ruled out. Fails
    /// closed: no handle was opened.
    Unidentified,
    Other(String),
}

impl OpenError {
    pub fn user_message(&self) -> String {
        match self {
            OpenError::AntiCheat(exe) => format!("{exe} is anti-cheat software. OTX.GNG never touches it."),
            OpenError::ProtectedSigner(s) => format!("Signed by {s}, which is on OTX.GNG's never-touch list."),
            OpenError::Denied => "Protected by anti-cheat — skipped (this is normal).".into(),
            OpenError::Gone => "That process is no longer running.".into(),
            OpenError::Unidentified => "OTX.GNG could not identify this process, so it left it alone.".into(),
            OpenError::Other(e) => format!("Windows did not allow access to this process ({e})."),
        }
    }
}

/// An open process handle; closed on drop.
pub struct ProcessHandle(HANDLE);

impl ProcessHandle {
    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Signer of an image file, cached by path (WinVerifyTrust is not free).
fn signer_of(dos_path: &str) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = dos_path.to_ascii_lowercase();
    if let Some(v) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return v.clone();
    }
    let signer = crate::details::signature(dos_path).1;
    let mut c = cache.lock().unwrap_or_else(|p| p.into_inner());
    if c.len() > 512 {
        c.clear();
    }
    c.insert(key, signer.clone());
    signer
}

/// Exe file name from the kernel's image path, without opening the process.
pub fn exe_name_without_handle(pid: u32) -> Option<String> {
    let path = crate::nt::image_nt_path(pid)?;
    Some(path.rsplit('\\').next().unwrap_or(&path).to_string())
}

pub fn open(pid: u32, purpose: Purpose) -> Result<ProcessHandle, OpenError> {
    let rights = purpose.rights();
    debug_assert!(rights.0 & FORBIDDEN_RIGHTS == 0 && rights.0 != ALL_ACCESS);
    if pid == 0 {
        return Err(OpenError::Gone);
    }
    // Anti-cheat gets no handle at all. The kernel name lookup needs no handle.
    let nt = crate::nt::image_nt_path(pid);
    if nt.is_none() && purpose != Purpose::Identify {
        // Fail closed: without the image path anti-cheat cannot be ruled out.
        return Err(OpenError::Unidentified);
    }
    if let Some(nt) = nt {
        let exe = nt.rsplit('\\').next().unwrap_or(&nt).to_string();
        if crate::policy::is_anticheat(&exe) {
            return Err(OpenError::AntiCheat(exe));
        }
        // Anything that changes a process is also refused by signer (3.3), whatever the file is
        // called. Reading identity does not need this.
        if purpose != Purpose::Identify {
            let dos = crate::calc::nt_to_dos(&nt, &crate::dos_device_map());
            if let Some(signer) = signer_of(&dos) {
                if crate::policy::is_anticheat_signer(&signer) {
                    return Err(OpenError::AntiCheat(exe));
                }
                if crate::policy::is_protected_signer(&signer) {
                    return Err(OpenError::ProtectedSigner(signer));
                }
            }
        }
    }
    match unsafe { OpenProcess(rights, false, pid) } {
        Ok(h) => Ok(ProcessHandle(h)),
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Err(OpenError::Denied),
        // ERROR_INVALID_PARAMETER: no such PID.
        Err(e) if e.code().0 as u32 == 0x8007_0057 => Err(OpenError::Gone),
        Err(e) => Err(OpenError::Other(e.message())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_rights_can_never_be_requested() {
        use windows::Win32::System::Threading::{
            PROCESS_ALL_ACCESS, PROCESS_CREATE_THREAD, PROCESS_DUP_HANDLE, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
        };
        let forbidden = [
            PROCESS_VM_READ,
            PROCESS_VM_WRITE,
            PROCESS_VM_OPERATION,
            PROCESS_CREATE_THREAD,
            PROCESS_DUP_HANDLE,
        ];
        assert_eq!(forbidden.iter().fold(0, |a, r| a | r.0), FORBIDDEN_RIGHTS);
        assert_eq!(PROCESS_ALL_ACCESS.0, ALL_ACCESS);
        for p in Purpose::ALL {
            let r = p.rights().0;
            assert_eq!(r & FORBIDDEN_RIGHTS, 0, "{p:?} asks for a forbidden right");
            assert_ne!(r, ALL_ACCESS);
            // Only the rights MASTER_PROMPT 3.2 allows.
            let allowed = PROCESS_QUERY_LIMITED_INFORMATION.0 | PROCESS_SET_INFORMATION.0 | PROCESS_SET_QUOTA.0 | PROCESS_TERMINATE.0;
            assert_eq!(r & !allowed, 0, "{p:?} asks for a right outside the allow-list");
        }
    }

    #[test]
    fn identify_own_process_and_refuse_missing_pids() {
        let h = open(std::process::id(), Purpose::Identify).unwrap();
        assert!(!h.raw().is_invalid());
        assert!(exe_name_without_handle(std::process::id()).is_some());
        assert!(matches!(open(0, Purpose::Identify), Err(OpenError::Gone)));
    }

    #[test]
    fn never_touch_list_covers_every_group_of_3_3() {
        use crate::policy::{is_anticheat_signer, is_protected, is_protected_signer};
        for exe in [
            "csrss.exe",
            "lsass.exe",
            "dwm.exe",
            "audiodg.exe",
            "sihost.exe",
            "ctfmon.exe",
            "explorer.exe", // Windows critical
            "MsMpEng.exe",
            "NisSrv.exe",
            "smartscreen.exe",
            "avp.exe", // security
            "vgc.exe",
            "sguard64.exe",
            "gamemon.des", // anti-cheat
            "discord.exe",
            "ts3client_win64.exe",
            "mumble.exe", // voice
            "obs64.exe",
            "streamlabs obs.exe",
            "nvidia overlay.exe",
            "gamebar.exe", // streaming
            "lghub.exe",
            "razer synapse 3.exe",
            "icue.exe",
            "steelseriesgg.exe", // peripherals
            "voicemeeter.exe",
            "narrator.exe",
            "nvda.exe", // audio, accessibility
            "otx-core.exe",
            "OTX.GNG.exe", // OTX itself
        ] {
            assert!(is_protected(exe), "{exe} must be protected");
        }
        assert!(!is_protected("notepad.exe") && !is_protected("chrome.exe"));
        assert!(is_protected_signer("Bitdefender SRL") && is_anticheat_signer("BattlEye Innovations e.K."));
        assert!(!is_protected_signer("Google LLC"));
    }

    /// Review finding (Step 1): game publishers also sign their games and launchers, so their
    /// certificates must never make a game look like anti-cheat. Only vendor-only signers do.
    #[test]
    fn publisher_signed_games_are_not_anticheat() {
        use crate::policy::{is_anticheat, is_anticheat_signer, is_protected, is_protected_signer};
        for signer in [
            "Valve Corp.",
            "Riot Games, Inc.",
            "Epic Games, Inc.",
            "Electronic Arts, Inc.",
            "Activision Publishing Inc.",
            "Roblox Corporation",
            "Tencent Technology (Shenzhen) Company Limited",
        ] {
            assert!(!is_anticheat_signer(signer), "{signer} signs games, not only anti-cheat");
            assert!(!is_protected_signer(signer), "{signer}");
        }
        for game in [
            "cs2.exe",
            "valorant-win64-shipping.exe",
            "fortniteclient-win64-shipping.exe",
            "steam.exe",
        ] {
            assert!(!is_anticheat(game) && !is_protected(game), "{game} must stay tunable");
        }
        // Their anti-cheat processes are still recognised by name.
        assert!(is_anticheat("vgc.exe") && is_anticheat("EasyAntiCheat_EOS.exe"));
        assert!(is_anticheat_signer("Kamu Oy") && is_anticheat_signer("BattlEye Innovations e.K."));
    }

    #[test]
    fn anticheat_names_are_recognised() {
        for n in ["vgc.exe", "EasyAntiCheat_EOS.exe", "BEService_x64.exe", "FACEIT.exe"] {
            assert!(crate::policy::is_anticheat(n), "{n}");
            assert!(crate::policy::is_protected(n), "{n}");
        }
        assert!(!crate::policy::is_anticheat("notepad.exe"));
    }

    /// CI grep (3.4): no direct OpenProcess call anywhere in the workspace except this file.
    #[test]
    fn no_direct_open_process_calls_outside_process_access() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut offenders = Vec::new();
        let mut stack = vec![root.join("crates"), root.join("apps/desktop/src-tauri/src")];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_dir() {
                    if name != "target" && name != "node_modules" {
                        stack.push(p);
                    }
                } else if name.ends_with(".rs") && !p.ends_with("otx-monitor/src/access.rs") {
                    let src = std::fs::read_to_string(&p).unwrap_or_default();
                    for (i, line) in src.lines().enumerate() {
                        let code = line.split("//").next().unwrap_or("");
                        if code.contains("OpenProcess(")
                            || code.contains("OpenProcess,")
                            || code.contains("OpenProcess}")
                            || code.contains("OpenProcess as")
                            || code.contains("OpenProcess;")
                        {
                            offenders.push(format!("{}:{}", p.display(), i + 1));
                        }
                    }
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "direct OpenProcess calls (use otx_monitor::access): {offenders:#?}"
        );
    }
}
