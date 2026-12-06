//! Windows security helpers: pipe and directory DACLs, client identification, elevation.

use std::path::{Path, PathBuf};
use windows::core::{BOOL, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetTokenInformation, TokenElevation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Pipes::GetNamedPipeClientProcessId;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32};

/// Pipe DACL:
/// * SYSTEM, Administrators and the pipe's owner: full control (needed to create instances).
/// * Interactive users: read + FILE_WRITE_DATA only (0x12008b = FILE_GENERIC_READ | FILE_WRITE_DATA).
///   Deliberately NOT FILE_APPEND_DATA, which for pipes is FILE_CREATE_PIPE_INSTANCE: a normal
///   user must not be able to create a rogue instance of our pipe.
/// * Network logons get nothing (remote clients are also rejected by the pipe flags).
pub const PIPE_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12008b;;;IU)";

/// Data directory DACL (ProgramData\OTX.GNG): protected (no inheritance from ProgramData, where
/// normal users may create files), SYSTEM + Administrators only. The app never reads this folder
/// directly; it gets the journal and logs through the Core. Reapplied on every start, so an
/// upgraded v0.2.0 install (which granted Users read access) is tightened too.
pub const DATA_DIR_SDDL: &str = "D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

/// Privileges the Core keeps; every other privilege is removed from its token at start-up
/// (`SE_PRIVILEGE_REMOVED`, irreversible for the process lifetime). SeDebugPrivilege,
/// SeLoadDriverPrivilege, SeTcbPrivilege, SeIncreaseBasePriorityPrivilege (Realtime) and the
/// rest are gone.
pub const KEPT_PRIVILEGES: &[(&str, &str)] = &[
    (
        "SeChangeNotifyPrivilege",
        "path traversal; required by Windows for normal file access",
    ),
    ("SeProfileSingleProcessPrivilege", "RAM Cleaner: standby/modified list commands"),
    ("SeIncreaseQuotaPrivilege", "RAM Cleaner: system file cache trim"),
    (
        "SeSystemProfilePrivilege",
        "ETW kernel tracing for frame-time capture and per-app traffic",
    ),
];

/// Removes every privilege not in `KEPT_PRIVILEGES` from this process's token. Returns the
/// names removed.
pub fn drop_privileges() -> anyhow::Result<Vec<String>> {
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeNameW, TokenPrivileges, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_REMOVED, TOKEN_ADJUST_PRIVILEGES,
        TOKEN_PRIVILEGES,
    };
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)? };
    let token = Handle(token);
    let mut len = 0u32;
    let _ = unsafe { GetTokenInformation(token.0, TokenPrivileges, None, 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    unsafe { GetTokenInformation(token.0, TokenPrivileges, Some(buf.as_mut_ptr().cast()), len, &mut len)? };
    let tp = buf.as_ptr() as *const TOKEN_PRIVILEGES;
    let count = unsafe { (*tp).PrivilegeCount } as usize;
    let items = unsafe { std::slice::from_raw_parts((*tp).Privileges.as_ptr(), count) };
    let mut removed = Vec::new();
    for item in items {
        let mut name = [0u16; 128];
        let mut n = name.len() as u32;
        unsafe { LookupPrivilegeNameW(windows::core::PCWSTR::null(), &item.Luid, Some(PWSTR(name.as_mut_ptr())), &mut n)? };
        let name = String::from_utf16_lossy(&name[..n as usize]);
        if KEPT_PRIVILEGES.iter().any(|(k, _)| k.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let one = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: item.Luid,
                Attributes: SE_PRIVILEGE_REMOVED,
            }],
        };
        unsafe { AdjustTokenPrivileges(token.0, false, Some(&one), 0, None, None)? };
        removed.push(name);
    }
    Ok(removed)
}

/// Names of the privileges currently in this process's token.
pub fn held_privileges() -> anyhow::Result<Vec<String>> {
    use windows::Win32::Security::{LookupPrivilegeNameW, TokenPrivileges, TOKEN_PRIVILEGES};
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
    let token = Handle(token);
    let mut len = 0u32;
    let _ = unsafe { GetTokenInformation(token.0, TokenPrivileges, None, 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    unsafe { GetTokenInformation(token.0, TokenPrivileges, Some(buf.as_mut_ptr().cast()), len, &mut len)? };
    let tp = buf.as_ptr() as *const TOKEN_PRIVILEGES;
    let count = unsafe { (*tp).PrivilegeCount } as usize;
    let items = unsafe { std::slice::from_raw_parts((*tp).Privileges.as_ptr(), count) };
    let mut out = Vec::new();
    for item in items {
        let mut name = [0u16; 128];
        let mut n = name.len() as u32;
        unsafe { LookupPrivilegeNameW(windows::core::PCWSTR::null(), &item.Luid, Some(PWSTR(name.as_mut_ptr())), &mut n)? };
        out.push(String::from_utf16_lossy(&name[..n as usize]));
    }
    Ok(out)
}

/// An owned security descriptor allocated by LocalAlloc inside the SDDL converter.
pub struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    pub fn from_sddl(sddl: &str) -> windows::core::Result<Self> {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut sd, None)? };
        Ok(Self(sd))
    }

    /// SECURITY_ATTRIBUTES pointing at this descriptor. `self` must outlive every use.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0 .0,
            bInheritHandle: BOOL(0),
        }
    }

    fn dacl(&self) -> windows::core::Result<*mut ACL> {
        let mut present = BOOL(0);
        let mut defaulted = BOOL(0);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        unsafe { GetSecurityDescriptorDacl(self.0, &mut present, &mut dacl, &mut defaulted)? };
        Ok(dacl)
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0 .0)));
        }
    }
}

// SAFETY: the descriptor is immutable after creation and only read by the OS.
unsafe impl Send for SecurityDescriptor {}
unsafe impl Sync for SecurityDescriptor {}

/// Creates `dir` if needed and applies the protected data-directory DACL (service mode only).
pub fn secure_directory(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let sd = SecurityDescriptor::from_sddl(DATA_DIR_SDDL)?;
    let dacl = sd.dacl()?;
    let err = unsafe {
        SetNamedSecurityInfoW(
            &HSTRING::from(dir.as_os_str()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(dacl),
            None,
        )
    };
    if err.is_err() {
        anyhow::bail!("SetNamedSecurityInfoW failed: {err:?}");
    }
    Ok(())
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// What the kernel says about a process. Nothing here comes from the client's own claims.
#[derive(Debug, Clone)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub session_id: u32,
    pub image: PathBuf,
    pub user_sid: String,
}

pub fn identify_process(pid: u32) -> anyhow::Result<ProcessIdentity> {
    let proc = otx_monitor::access::open(pid, otx_monitor::access::Purpose::Identify).map_err(|e| anyhow::anyhow!(e.user_message()))?;

    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(proc.raw(), PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)? };
    let image = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));

    let mut session_id = 0u32;
    unsafe { ProcessIdToSessionId(pid, &mut session_id)? };

    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(proc.raw(), TOKEN_QUERY, &mut token)? };
    let token = Handle(token);
    let mut needed = 0u32;
    unsafe {
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut needed);
    }
    let mut tu = vec![0u8; needed.max(64) as usize];
    unsafe { GetTokenInformation(token.0, TokenUser, Some(tu.as_mut_ptr().cast()), tu.len() as u32, &mut needed)? };
    // SAFETY: the buffer was sized by the first call and filled with a TOKEN_USER.
    let user = unsafe { &*(tu.as_ptr() as *const TOKEN_USER) };
    let mut sid_str = PWSTR::null();
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid_str)? };
    let user_sid = unsafe { sid_str.to_string() }.unwrap_or_default();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(sid_str.0.cast())));
    }
    Ok(ProcessIdentity {
        pid,
        session_id,
        image,
        user_sid,
    })
}

pub fn pipe_client_pid(pipe: HANDLE) -> anyhow::Result<u32> {
    let mut pid = 0u32;
    unsafe { GetNamedPipeClientProcessId(pipe, &mut pid)? };
    Ok(pid)
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let token = Handle(token);
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some(&mut e as *mut _ as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok()
            && e.TokenIsElevated != 0
    }
}

/// UI executables allowed to talk to the Core in service mode. They must sit in the same
/// directory as the Core executable (Program Files, which only administrators can write).
pub const ALLOWED_UI_EXES: &[&str] = &["OTX.GNG.exe", "otx-gng.exe"];

/// Client policy (pure, unit-tested).
/// * Session 0 (services) is never a valid UI client.
/// * In service mode the client image must be an allowed UI exe in the Core's own directory.
/// * In dev console mode any interactive-session process is accepted (logged loudly).
pub fn client_allowed(id: &ProcessIdentity, core_dir: &Path, dev: bool) -> Result<(), String> {
    if id.session_id == 0 {
        return Err("clients in session 0 are not allowed".into());
    }
    if dev {
        return Ok(());
    }
    let dir_ok = id.image.parent().map(|p| p.eq_ignore_case(core_dir)).unwrap_or(false);
    let name_ok = id
        .image
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| ALLOWED_UI_EXES.iter().any(|a| a.eq_ignore_ascii_case(n)))
        .unwrap_or(false);
    if dir_ok && name_ok {
        Ok(())
    } else {
        Err(format!("client {} is not the installed OTX.GNG app", id.image.display()))
    }
}

trait EqIgnoreCase {
    fn eq_ignore_case(&self, other: &Path) -> bool;
}
impl EqIgnoreCase for Path {
    fn eq_ignore_case(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .trim_end_matches('\\')
            .eq_ignore_ascii_case(other.to_string_lossy().trim_end_matches('\\'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(session: u32, image: &str) -> ProcessIdentity {
        ProcessIdentity {
            pid: 1,
            session_id: session,
            image: image.into(),
            user_sid: "S-1-5-21-1".into(),
        }
    }

    #[test]
    fn client_policy() {
        let core = Path::new(r"C:\Program Files\OTX.GNG");
        assert!(client_allowed(&id(1, r"C:\Program Files\OTX.GNG\OTX.GNG.exe"), core, false).is_ok());
        assert!(client_allowed(&id(1, r"c:\program files\otx.gng\otx-gng.exe"), core, false).is_ok());
        assert!(client_allowed(&id(1, r"C:\Users\x\Downloads\OTX.GNG.exe"), core, false).is_err());
        assert!(client_allowed(&id(1, r"C:\Program Files\OTX.GNG\evil.exe"), core, false).is_err());
        assert!(client_allowed(&id(0, r"C:\Program Files\OTX.GNG\OTX.GNG.exe"), core, false).is_err());
        assert!(client_allowed(&id(1, r"C:\anything.exe"), core, true).is_ok());
        assert!(client_allowed(&id(0, r"C:\anything.exe"), core, true).is_err());
    }

    #[test]
    fn sddl_strings_parse() {
        assert!(SecurityDescriptor::from_sddl(PIPE_SDDL).is_ok());
        assert!(SecurityDescriptor::from_sddl(DATA_DIR_SDDL).is_ok());
    }

    /// Runs in a child copy of the test binary so dropping privileges never affects other tests.
    #[test]
    fn privilege_drop_removes_sedebug_and_everything_not_kept() {
        if std::env::var("OTX_PRIV_CHILD").is_ok() {
            drop_privileges().unwrap();
            let held = held_privileges().unwrap();
            assert!(!held.iter().any(|p| p.eq_ignore_ascii_case("SeDebugPrivilege")), "{held:?}");
            for p in &held {
                assert!(
                    KEPT_PRIVILEGES.iter().any(|(k, _)| k.eq_ignore_ascii_case(p)),
                    "unexpected privilege {p}"
                );
            }
            return;
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "security::tests::privilege_drop_removes_sedebug_and_everything_not_kept",
                "--nocapture",
            ])
            .env("OTX_PRIV_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn data_dir_grants_nothing_to_users() {
        assert!(!DATA_DIR_SDDL.contains(";;;BU)") && !DATA_DIR_SDDL.contains(";;;WD)") && !DATA_DIR_SDDL.contains(";;;IU)"));
    }

    #[test]
    fn identifies_own_process() {
        let me = identify_process(std::process::id()).unwrap();
        assert!(me.image.exists());
        assert!(me.user_sid.starts_with("S-1-5-"));
    }
}
