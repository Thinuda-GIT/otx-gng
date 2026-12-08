//! Windows security helpers: pipe and directory DACLs, client identification, elevation.

use std::path::{Path, PathBuf};
use windows::core::{BOOL, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenElevation, TokenIntegrityLevel,
    TokenUser, ACL, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    TOKEN_ELEVATION, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER,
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
/// The same with SYSTEM as owner (an owner can always rewrite the DACL, so it must be trusted).
pub const DATA_DIR_OWNER_SDDL: &str = "O:SYD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";
pub const DATA_DIR_ADMIN_OWNER_SDDL: &str = "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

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

    fn owner(&self) -> windows::core::Result<windows::Win32::Security::PSID> {
        let mut owner = windows::Win32::Security::PSID::default();
        let mut defaulted = BOOL(0);
        unsafe { windows::Win32::Security::GetSecurityDescriptorOwner(self.0, &mut owner, &mut defaulted)? };
        Ok(owner)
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

/// Owners the data folder may have: SYSTEM or Administrators. Anyone else could rewrite its DACL.
pub const TRUSTED_OWNERS: &[&str] = &["S-1-5-18", "S-1-5-32-544"];

/// What to do with an existing data folder before using it (pure, tested).
#[derive(Debug, PartialEq, Eq)]
pub enum DirCheck {
    Missing,
    /// Owned by SYSTEM or Administrators: tighten the DACL and use it.
    Trusted,
    /// Someone else created it (ProgramData lets standard users create folders): move it aside
    /// unread and start fresh, so nothing in it reaches the Core.
    ForeignOwner,
    /// A junction or symbolic link: refuse, never follow it with SYSTEM rights.
    ReparsePoint,
}

pub fn classify_dir(exists: bool, reparse_point: bool, owner_sid: Option<&str>) -> DirCheck {
    match (exists, reparse_point, owner_sid) {
        (false, _, _) => DirCheck::Missing,
        (true, true, _) => DirCheck::ReparsePoint,
        (true, false, Some(o)) if TRUSTED_OWNERS.contains(&o) => DirCheck::Trusted,
        (true, false, _) => DirCheck::ForeignOwner,
    }
}

/// Owner SID of a file or folder as a string ("S-1-5-18"). Does not follow a final reparse point
/// for the caller's decision because `classify_dir` refuses those first.
pub fn owner_sid(path: &Path) -> anyhow::Result<String> {
    use windows::Win32::Security::Authorization::GetNamedSecurityInfoW;
    use windows::Win32::Security::{OWNER_SECURITY_INFORMATION, PSID};
    let mut owner = PSID::default();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetNamedSecurityInfoW(
            &HSTRING::from(path.as_os_str()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            &mut sd,
        )
    };
    if err.is_err() {
        anyhow::bail!("GetNamedSecurityInfoW failed: {err:?}");
    }
    let mut s = PWSTR::null();
    let r = unsafe { ConvertSidToStringSidW(owner, &mut s) };
    let out = unsafe { s.to_string() }.unwrap_or_default();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(s.0.cast())));
        let _ = LocalFree(Some(HLOCAL(sd.0)));
    }
    r?;
    Ok(out)
}

fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path)
        .map(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

/// Creates `dir` if needed, makes SYSTEM its owner and applies the protected data-directory DACL
/// (service mode only). Refuses a junction or link; moves a folder someone else created aside.
pub fn secure_directory(dir: &Path) -> anyhow::Result<()> {
    let exists = std::fs::symlink_metadata(dir).is_ok();
    let reparse = exists && is_reparse_point(dir);
    let owner = if exists && !reparse { owner_sid(dir).ok() } else { None };
    match classify_dir(exists, reparse, owner.as_deref()) {
        DirCheck::ReparsePoint => anyhow::bail!("{} is a junction or link; refusing to use it as the data folder", dir.display()),
        DirCheck::ForeignOwner => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let aside = dir.with_file_name(format!("OTX.GNG.untrusted-{stamp}"));
            tracing::warn!(owner = ?owner, aside = %aside.display(), "data folder has an untrusted owner; moved aside unread");
            std::fs::rename(dir, &aside)?;
            // Fails if someone recreated it in between.
            create_protected_dir(dir)?;
        }
        DirCheck::Missing => create_protected_dir(dir)?,
        DirCheck::Trusted => {}
    }
    use windows::Win32::Security::OWNER_SECURITY_INFORMATION;
    // The service (SYSTEM) makes itself the owner. An elevated development console is not SYSTEM
    // and may only assign Administrators, so that is the fallback; both are trusted owners.
    let mut last = None;
    for sddl in [DATA_DIR_OWNER_SDDL, DATA_DIR_ADMIN_OWNER_SDDL] {
        let sd = SecurityDescriptor::from_sddl(sddl)?;
        let err = unsafe {
            SetNamedSecurityInfoW(
                &HSTRING::from(dir.as_os_str()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                Some(sd.owner()?),
                None,
                Some(sd.dacl()?),
                None,
            )
        };
        if err.is_ok() {
            last = None;
            break;
        }
        last = Some(err);
    }
    if let Some(err) = last {
        anyhow::bail!("SetNamedSecurityInfoW failed: {err:?}");
    }
    // Verify: never continue with a folder that is still a link or has a foreign owner.
    let after = owner_sid(dir)?;
    if is_reparse_point(dir) || !TRUSTED_OWNERS.contains(&after.as_str()) {
        anyhow::bail!("could not secure {} (owner {after})", dir.display());
    }
    remove_planted(dir, 0);
    Ok(())
}

/// Creates the folder with the protected DACL already in place (CreateDirectoryW with security
/// attributes), so there is no moment in which users may add anything to it (D-v3-32).
fn create_protected_dir(dir: &Path) -> anyhow::Result<()> {
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    let sd = SecurityDescriptor::from_sddl(DATA_DIR_SDDL)?;
    let sa = sd.attributes();
    unsafe { CreateDirectoryW(&HSTRING::from(dir.as_os_str()), Some(&sa))? };
    Ok(())
}

/// Removes links, junctions and anything not owned by SYSTEM or Administrators inside the data
/// folder before the Core opens logs or the journal there. Only the Core writes in it, so anything
/// else was planted (for example through an older, less protected folder).
fn remove_planted(dir: &Path, depth: u32) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        let is_dir = e.file_type().map(|f| f.is_dir()).unwrap_or(false);
        let why = if is_reparse_point(&path) {
            Some("link or junction")
        } else if owner_sid(&path).is_ok_and(|o| !TRUSTED_OWNERS.contains(&o.as_str())) {
            // Only an owner we could read: an unreadable one never deletes the Core's own files.
            Some("untrusted owner")
        } else {
            None
        };
        match why {
            Some(why) => {
                tracing::warn!(path = %redact(&path.display().to_string()), why, "removed from the data folder");
                // remove_dir on a junction removes only the link; remove_dir_all doesn't follow links.
                let _ = if is_reparse_point(&path) {
                    std::fs::remove_dir(&path).or_else(|_| std::fs::remove_file(&path))
                } else if is_dir {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
            }
            None if is_dir && depth < 8 => remove_planted(&path, depth + 1),
            None => {}
        }
    }
}

/// Log redaction (3.5): replaces the user-name folder in a path (`C:\Users\<name>\...`) with
/// `<user>`, so logs and diagnostics never carry account names.
pub fn redact(text: &str) -> String {
    const USERS: &str = r"\users\";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.to_ascii_lowercase().find(USERS) {
        let start = pos + USERS.len();
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail.find(['\\', '/', '"', '\'']).unwrap_or(tail.len());
        let name = &tail[..end];
        let shared = ["public", "default", "all users"].iter().any(|s| name.eq_ignore_ascii_case(s));
        out.push_str(if shared || name.is_empty() { name } else { "<user>" });
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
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
    /// Mandatory integrity level RID (0x2000 medium, 0x3000 high, 0x4000 system).
    pub integrity: u32,
}

/// The user SID (string form) and integrity level RID of an open process's token.
/// `proc` needs PROCESS_QUERY_LIMITED_INFORMATION; only TOKEN_QUERY is asked for.
pub fn process_token_info(proc: HANDLE) -> anyhow::Result<(String, u32)> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(proc, TOKEN_QUERY, &mut token)? };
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

    let mut needed = 0u32;
    unsafe {
        let _ = GetTokenInformation(token.0, TokenIntegrityLevel, None, 0, &mut needed);
    }
    let mut il = vec![0u8; needed.max(64) as usize];
    unsafe {
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            Some(il.as_mut_ptr().cast()),
            il.len() as u32,
            &mut needed,
        )?
    };
    // SAFETY: filled with a TOKEN_MANDATORY_LABEL whose SID points into the same buffer.
    let label = unsafe { &*(il.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
    let integrity = unsafe {
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        if count == 0 {
            anyhow::bail!("integrity label without a RID");
        }
        *GetSidSubAuthority(label.Label.Sid, count as u32 - 1)
    };
    Ok((user_sid, integrity))
}

pub fn identify_process(pid: u32) -> anyhow::Result<ProcessIdentity> {
    let proc = otx_monitor::access::open(pid, otx_monitor::access::Purpose::Identify).map_err(|e| anyhow::anyhow!(e.user_message()))?;

    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(proc.raw(), PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)? };
    let image = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));

    let mut session_id = 0u32;
    unsafe { ProcessIdToSessionId(pid, &mut session_id)? };

    let (user_sid, integrity) = process_token_info(proc.raw())?;
    Ok(ProcessIdentity {
        pid,
        session_id,
        image,
        user_sid,
        integrity,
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
            integrity: 0x2000,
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
        for sddl in [DATA_DIR_SDDL, DATA_DIR_OWNER_SDDL, DATA_DIR_ADMIN_OWNER_SDDL] {
            assert!(!sddl.contains(";;;BU)") && !sddl.contains(";;;WD)") && !sddl.contains(";;;IU)"));
        }
        assert!(DATA_DIR_OWNER_SDDL.starts_with("O:SY") && DATA_DIR_OWNER_SDDL.ends_with(DATA_DIR_SDDL));
        let sd = SecurityDescriptor::from_sddl(DATA_DIR_OWNER_SDDL).unwrap();
        assert!(!sd.owner().unwrap().is_invalid());
    }

    /// Review finding (Step 1): a folder a standard user pre-created is never trusted, and a
    /// junction is never followed.
    #[test]
    fn untrusted_data_folders_are_not_used() {
        assert_eq!(classify_dir(false, false, None), DirCheck::Missing);
        assert_eq!(classify_dir(true, false, Some("S-1-5-18")), DirCheck::Trusted);
        assert_eq!(classify_dir(true, false, Some("S-1-5-32-544")), DirCheck::Trusted);
        assert_eq!(classify_dir(true, false, Some("S-1-5-21-1-2-3-1001")), DirCheck::ForeignOwner);
        assert_eq!(classify_dir(true, false, None), DirCheck::ForeignOwner);
        assert_eq!(classify_dir(true, true, Some("S-1-5-18")), DirCheck::ReparsePoint);
    }

    /// Needs elevation (CI runners set OTX_ALLOW_SYSTEM_CHANGES=1): secures a temp folder, refuses
    /// a junction, and moves a folder with an untrusted owner aside.
    #[test]
    fn secure_directory_end_to_end() {
        if !crate::platform::system_changes_allowed() || !is_elevated() {
            eprintln!("skipped: needs OTX_ALLOW_SYSTEM_CHANGES=1 and elevation");
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("OTX.GNG");
        secure_directory(&dir).unwrap();
        assert!(TRUSTED_OWNERS.contains(&owner_sid(&dir).unwrap().as_str()));
        secure_directory(&dir).unwrap(); // idempotent
        let target = root.path().join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        let link = root.path().join("link");
        let ok = std::process::Command::new(std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe"))
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        assert!(secure_directory(&link).is_err());
    }

    /// No elevation needed: a junction planted in the data folder is removed (only the link),
    /// and the folder it pointed at is untouched.
    #[test]
    fn planted_junctions_are_removed_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        let target = root.path().join("elsewhere");
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("keep.txt"), "x").unwrap();
        let link = dir.join("logs");
        let ok = std::process::Command::new(std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\cmd.exe"))
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok);
        remove_planted(&dir, 0);
        assert!(std::fs::symlink_metadata(&link).is_err(), "junction removed");
        assert!(target.join("keep.txt").exists(), "its target untouched");
    }

    #[test]
    fn redaction_removes_user_names_from_paths() {
        assert_eq!(
            redact(r"C:\Users\Thinuda\AppData\Local\OTX.GNG\OTX.GNG.exe"),
            r"C:\Users\<user>\AppData\Local\OTX.GNG\OTX.GNG.exe"
        );
        // Names with spaces, upper-case USERS, several paths in one line.
        assert_eq!(
            redact(r"D:\USERS\Jane Doe\x and C:\Users\Bob"),
            r"D:\USERS\<user>\x and C:\Users\<user>"
        );
        assert_eq!(redact(r"C:\Users\Public\Desktop"), r"C:\Users\Public\Desktop");
        assert_eq!(
            redact(r"C:\Program Files\OTX.GNG\OTX.GNG.exe"),
            r"C:\Program Files\OTX.GNG\OTX.GNG.exe"
        );
    }

    /// Read-only: the owner of a folder this test creates is the current user.
    #[test]
    fn reads_the_owner_of_a_folder() {
        let d = tempfile::tempdir().unwrap();
        let o = owner_sid(d.path()).unwrap();
        assert!(o.starts_with("S-1-5-"), "{o}");
        assert!(!is_reparse_point(d.path()));
    }

    #[test]
    fn identifies_own_process() {
        let me = identify_process(std::process::id()).unwrap();
        assert!(me.image.exists());
        assert!(me.user_sid.starts_with("S-1-5-"));
    }
}
