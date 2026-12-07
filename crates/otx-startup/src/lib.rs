//! What starts with Windows (MASTER_PROMPT 8.4), and turning items off and on through the same
//! mechanism Task Manager uses, so Task Manager shows the same state.
//!
//! - Run / Run32 keys and Startup folders: the `StartupApproved` keys (the item itself is never
//!   touched or deleted).
//! - Scheduled tasks with a sign-in trigger: the Task Scheduler API (enable / disable).
//! - Services set to start automatically: view only, with an optional delayed start.
//! - RunOnce entries and packaged-app startup tasks: view only.
//!
//! The per-user side (HKCU, the user's Startup folder, packaged apps) is read and written by the
//! app in the user's session; the machine side by the Core.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[cfg(windows)]
pub mod win;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartupLocation {
    RunUser,
    Run32User,
    RunOnceUser,
    RunMachine,
    Run32Machine,
    RunOnceMachine,
    StartupFolderUser,
    StartupFolderCommon,
    Task,
    Service,
    Packaged,
}

impl StartupLocation {
    /// Read and written by the app in the user's session (HKCU, the user's own folder).
    pub fn per_user(self) -> bool {
        matches!(
            self,
            Self::RunUser | Self::Run32User | Self::RunOnceUser | Self::StartupFolderUser | Self::Packaged
        )
    }

    /// The `StartupApproved` subkey that holds this item's on/off flag, if it has one.
    pub fn approved_subkey(self) -> Option<&'static str> {
        match self {
            Self::RunUser | Self::RunMachine => Some("Run"),
            Self::Run32User | Self::Run32Machine => Some("Run32"),
            Self::StartupFolderUser | Self::StartupFolderCommon => Some("StartupFolder"),
            _ => None,
        }
    }

    /// Where the item itself lives (shown to the user).
    pub fn label(self) -> &'static str {
        match self {
            Self::RunUser => r"HKCU\…\CurrentVersion\Run",
            Self::Run32User => r"HKCU\…\WOW6432Node\…\Run",
            Self::RunOnceUser => r"HKCU\…\CurrentVersion\RunOnce",
            Self::RunMachine => r"HKLM\…\CurrentVersion\Run",
            Self::Run32Machine => r"HKLM\…\WOW6432Node\…\Run",
            Self::RunOnceMachine => r"HKLM\…\CurrentVersion\RunOnce",
            Self::StartupFolderUser => "Your Startup folder",
            Self::StartupFolderCommon => "All users' Startup folder",
            Self::Task => "Task Scheduler (at sign-in)",
            Self::Service => "Service (automatic start)",
            Self::Packaged => "Store app startup task",
        }
    }
}

/// How an item can be changed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartupControl {
    /// On/off through `StartupApproved` (same as Task Manager).
    Approved,
    /// On/off through the Task Scheduler API.
    Task,
    /// View only; the start can be delayed (services).
    DelayedStart,
    /// View only (RunOnce, packaged apps: Settings → Apps → Startup).
    ViewOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartupItem {
    pub location: StartupLocation,
    /// The value name, file name, task path, service name or package id: unique per location.
    pub name: String,
    /// What the user sees (value name, task name, service display name).
    pub display: String,
    pub command: String,
    /// The program file, when the command names one.
    pub exe: Option<String>,
    pub enabled: bool,
    pub control: StartupControl,
    /// Signer of the program file (`None` = unsigned or unknown).
    pub signer: Option<String>,
    /// Services only: start is delayed after sign-in.
    pub delayed: Option<bool>,
}

// ----- StartupApproved flags -----------------------------------------------------------------

/// `StartupApproved` values are 12 bytes: a flag (even = enabled: 0x02, 0x06; odd = disabled:
/// 0x03, 0x07) then the FILETIME when the user turned the item off (zero when on). No value =
/// enabled.
pub fn approved_enabled(flag: Option<&[u8]>) -> bool {
    !matches!(flag, Some([first, ..]) if first & 1 == 1)
}

/// The value to write: keeps the flag's other bits (0x02 vs 0x06) and sets the timestamp the
/// way Task Manager does. `None` = leave the value as it is (enabling an item with no value).
pub fn approved_value(prev: Option<&[u8]>, enable: bool, now_filetime: u64) -> Option<Vec<u8>> {
    let base = match prev {
        Some([first, ..]) => *first & !1,
        _ if enable => return None,
        _ => 0x02,
    };
    let mut v = vec![0u8; 12];
    if enable {
        v[0] = base;
    } else {
        v[0] = base | 1;
        v[4..12].copy_from_slice(&now_filetime.to_le_bytes());
    }
    Some(v)
}

/// A value read back from the journal must look like a StartupApproved flag before it is written.
pub fn approved_value_valid(v: &[u8]) -> bool {
    v.len() == 12 && matches!(v[0], 0x02 | 0x03 | 0x06 | 0x07)
}

/// Value names and file names from the journal: no path separators or control characters.
pub fn item_name_valid(name: &str) -> bool {
    !name.is_empty() && name.len() <= 260 && !name.contains(['\\', '/', '\0']) && !name.chars().any(char::is_control)
}

// ----- Commands --------------------------------------------------------------------------------

/// The program file a startup command runs: `"C:\a b\x.exe" --tray`, `C:\x.exe /min`,
/// `C:\Program Files\x.exe` (unquoted with spaces). `rundll32` and script hosts name the DLL or
/// script after them.
pub fn command_exe(cmd: &str) -> Option<String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return None;
    }
    let first = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let lower = cmd.to_ascii_lowercase();
        // Unquoted path with spaces: cut after the first ".exe".
        match lower.find(".exe") {
            Some(i) => cmd[..i + 4].to_string(),
            None => cmd.split_whitespace().next()?.to_string(),
        }
    };
    let file = first.rsplit(['\\', '/']).next().unwrap_or(&first).to_ascii_lowercase();
    if matches!(file.as_str(), "rundll32.exe" | "wscript.exe" | "cscript.exe" | "mshta.exe") {
        let after = cmd.get(cmd.to_ascii_lowercase().find(&file)? + file.len()..)?;
        let arg = after.trim_start_matches('"').trim();
        let target = if let Some(q) = arg.strip_prefix('"') {
            q.split('"').next().unwrap_or("")
        } else {
            let l = arg.to_ascii_lowercase();
            match [".dll", ".js", ".vbs", ".hta"].iter().find_map(|e| l.find(e).map(|i| i + e.len())) {
                Some(end) => &arg[..end],
                None => arg.split([',', ' ']).next().unwrap_or(""),
            }
        };
        if !target.is_empty() {
            return Some(target.to_string());
        }
    }
    Some(first)
}

/// Microsoft's own tasks live under `\Microsoft\`; everything else is third-party.
pub fn third_party_task(path: &str) -> bool {
    !path.to_ascii_lowercase().starts_with(r"\microsoft\")
}

/// Services whose program is outside the Windows folder, or that run inside svchost from a
/// third-party DLL, are third-party. `windir` is lower-case, e.g. `c:\windows`.
pub fn third_party_service(image_path: &str, windir: &str) -> bool {
    !expand_image(image_path, windir).starts_with(&format!(r"{windir}\"))
}

/// A service's ImagePath with `\??\`, `%SystemRoot%`, `\SystemRoot\` and a bare `system32\`
/// expanded, lower-case, without a leading quote. `windir` is lower-case.
pub fn expand_image(image_path: &str, windir: &str) -> String {
    let p = image_path.trim().trim_start_matches('"').to_ascii_lowercase();
    let p = p.strip_prefix(r"\??\").unwrap_or(&p);
    let p = p.replace("%systemroot%", windir).replace("%windir%", windir);
    let p = p.strip_prefix(r"\systemroot\").map(|r| format!(r"{windir}\{r}")).unwrap_or(p);
    if p.starts_with(r"system32\") {
        format!(r"{windir}\{p}")
    } else {
        p
    }
}

/// The program file of a service: its ImagePath expanded, then cut at the first argument.
pub fn service_exe(image_path: &str, windir: &str) -> Option<String> {
    let quoted = image_path.trim_start().starts_with('"');
    let p = expand_image(image_path, windir);
    command_exe(&if quoted { format!("\"{p}") } else { p })
}

/// The id the UI and the ledgers use for one item.
pub fn item_id(location: StartupLocation, name: &str) -> String {
    format!("startup:{location:?}:{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_flags_match_task_manager() {
        assert!(approved_enabled(None));
        assert!(approved_enabled(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(approved_enabled(Some(&[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(!approved_enabled(Some(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])));
        assert!(!approved_enabled(Some(&[7, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8])));
    }

    #[test]
    fn approved_values_round_trip() {
        let ft = 0x01DB_1234_5678_9ABC_u64;
        // Disabling an item with no flag writes 03 + timestamp.
        let off = approved_value(None, false, ft).unwrap();
        assert_eq!(off.len(), 12);
        assert_eq!(off[0], 3);
        assert_eq!(&off[4..], &ft.to_le_bytes());
        assert!(!approved_enabled(Some(&off)));
        // Enabling it again writes 02 and clears the timestamp.
        let on = approved_value(Some(&off), true, ft).unwrap();
        assert_eq!(on, vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // The 0x06 family keeps its bit.
        let off6 = approved_value(Some(&[6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), false, ft).unwrap();
        assert_eq!(off6[0], 7);
        // Enabling an item with no flag changes nothing.
        assert_eq!(approved_value(None, true, ft), None);
        for v in [&off, &on, &off6] {
            assert!(approved_value_valid(v));
        }
        assert!(!approved_value_valid(&[9; 12]) && !approved_value_valid(&[2; 4]));
    }

    #[test]
    fn program_files_from_commands() {
        assert_eq!(
            command_exe(r#""C:\Program Files\Steam\steam.exe" -silent"#).as_deref(),
            Some(r"C:\Program Files\Steam\steam.exe")
        );
        assert_eq!(command_exe(r"C:\Tools\x.exe /min").as_deref(), Some(r"C:\Tools\x.exe"));
        assert_eq!(
            command_exe(r"C:\Program Files\App\app.exe --tray").as_deref(),
            Some(r"C:\Program Files\App\app.exe")
        );
        assert_eq!(
            command_exe(r"C:\Windows\system32\rundll32.exe C:\Program Files\Vendor\helper.dll,Start").as_deref(),
            Some(r"C:\Program Files\Vendor\helper.dll")
        );
        assert_eq!(
            command_exe(r#"rundll32.exe "C:\Vendor\helper.dll",Start"#).as_deref(),
            Some(r"C:\Vendor\helper.dll")
        );
        assert_eq!(command_exe("  "), None);
    }

    #[test]
    fn third_party_tasks_and_services() {
        assert!(!third_party_task(r"\Microsoft\Windows\UpdateOrchestrator\Schedule Scan"));
        assert!(third_party_task(r"\GoogleUpdateTaskMachineUA"));
        let w = r"c:\windows";
        assert!(!third_party_service(r"C:\Windows\system32\svchost.exe -k netsvcs", w));
        assert!(!third_party_service(r"\SystemRoot\System32\drivers\x.sys", w));
        assert!(!third_party_service(r"%SystemRoot%\System32\svchost.exe -k LocalService", w));
        assert!(!third_party_service(r"system32\DriverStore\x.sys", w));
        assert!(third_party_service(r#""C:\Program Files\Vendor\svc.exe""#, w));
    }

    #[test]
    fn journal_names_are_plain() {
        assert!(item_name_valid("Steam") && item_name_valid("Discord.lnk"));
        assert!(!item_name_valid(r"..\x") && !item_name_valid("") && !item_name_valid("a\nb"));
    }
}
