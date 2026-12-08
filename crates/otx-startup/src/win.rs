//! Windows side: enumerate startup items and change them the way Task Manager does.

use crate::*;
use winreg::enums::*;
use winreg::RegKey;

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
const PACKAGED: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

fn hive(location: StartupLocation) -> RegKey {
    RegKey::predef(if location.per_user() {
        HKEY_CURRENT_USER
    } else {
        HKEY_LOCAL_MACHINE
    })
}

pub fn approved_flag(location: StartupLocation, name: &str) -> Option<Vec<u8>> {
    let sub = location.approved_subkey()?;
    let k = hive(location).open_subkey_with_flags(format!(r"{APPROVED}\{sub}"), KEY_READ).ok()?;
    k.get_raw_value(name).ok().map(|v| v.bytes.to_vec())
}

fn run_items(location: StartupLocation, key: &str, out: &mut Vec<StartupItem>) {
    let Ok(k) = hive(location).open_subkey_with_flags(key, KEY_READ) else {
        return;
    };
    for (name, value) in k.enum_values().filter_map(Result::ok) {
        let command = value.to_string().trim_matches('"').to_string();
        let command = if command.is_empty() { String::new() } else { value.to_string() };
        let once = matches!(location, StartupLocation::RunOnceUser | StartupLocation::RunOnceMachine);
        out.push(StartupItem {
            location,
            display: name.clone(),
            exe: command_exe(&command),
            enabled: once || approved_enabled(approved_flag(location, &name).as_deref()),
            control: if once { StartupControl::ViewOnly } else { StartupControl::Approved },
            name,
            command,
            signer: None,
            delayed: None,
        });
    }
}

fn folder_items(location: StartupLocation, out: &mut Vec<StartupItem>) {
    let id = if location == StartupLocation::StartupFolderUser {
        windows::Win32::UI::Shell::FOLDERID_Startup
    } else {
        windows::Win32::UI::Shell::FOLDERID_CommonStartup
    };
    let Some(dir) = known_folder(&id) else {
        return;
    };
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.filter_map(Result::ok) {
        let name = e.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("desktop.ini") || !e.path().is_file() {
            continue;
        }
        let path = e.path().to_string_lossy().to_string();
        let target = if name.to_ascii_lowercase().ends_with(".lnk") {
            shortcut_target(&path)
        } else {
            None
        };
        out.push(StartupItem {
            location,
            display: name.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or_else(|| name.clone()),
            command: target.clone().unwrap_or_else(|| path.clone()),
            exe: Some(target.unwrap_or(path)),
            enabled: approved_enabled(approved_flag(location, &name).as_deref()),
            control: StartupControl::Approved,
            name,
            signer: None,
            delayed: None,
        });
    }
}

fn known_folder(id: &windows::core::GUID) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// The program a shortcut points to (IShellLink; no resolution or network lookups).
fn shortcut_target(lnk: &str) -> Option<String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let _com = Com::init();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..n]);
        (!s.is_empty()).then_some(s)
    }
}

/// Store apps' startup tasks (view only: Settings → Apps → Startup changes them).
fn packaged_items(out: &mut Vec<StartupItem>) {
    let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(PACKAGED, KEY_READ) else {
        return;
    };
    for pkg in root.enum_keys().filter_map(Result::ok) {
        let Ok(pk) = root.open_subkey_with_flags(&pkg, KEY_READ) else {
            continue;
        };
        for task in pk.enum_keys().filter_map(Result::ok) {
            let Ok(tk) = pk.open_subkey_with_flags(&task, KEY_READ) else {
                continue;
            };
            let Ok(state) = tk.get_value::<u32, _>("State") else {
                continue;
            };
            let app = pkg.split('_').next().unwrap_or(&pkg).to_string();
            out.push(StartupItem {
                location: StartupLocation::Packaged,
                name: format!("{pkg}!{task}"),
                display: app,
                command: task,
                exe: None,
                // 2 = on, 4 = on by policy; 0 = off by default, 1 = turned off by the user.
                enabled: matches!(state, 2 | 4),
                control: StartupControl::ViewOnly,
                signer: None,
                delayed: None,
            });
        }
    }
}

/// Third-party services that start automatically (from the registry: read-only and cheap).
fn service_items(out: &mut Vec<StartupItem>) {
    let windir = std::env::var("SystemRoot")
        .unwrap_or_else(|_| r"C:\Windows".into())
        .to_ascii_lowercase();
    let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services", KEY_READ) else {
        return;
    };
    for name in root.enum_keys().filter_map(Result::ok) {
        let Ok(k) = root.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };
        let start: u32 = k.get_value("Start").unwrap_or(4);
        let kind: u32 = k.get_value("Type").unwrap_or(0);
        // Automatic start; own or shared Win32 process (not drivers).
        if start != 2 || kind & 0x30 == 0 {
            continue;
        }
        let image: String = k.get_value("ImagePath").unwrap_or_default();
        if image.is_empty() || !third_party_service(&image, &windir) {
            continue;
        }
        let display: String = k.get_value("DisplayName").unwrap_or_else(|_| name.clone());
        let display = if display.starts_with('@') { name.clone() } else { display };
        let delayed = k.get_value::<u32, _>("DelayedAutostart").unwrap_or(0) == 1;
        out.push(StartupItem {
            location: StartupLocation::Service,
            exe: command_exe(&image),
            command: image,
            display,
            name,
            enabled: true,
            control: StartupControl::DelayedStart,
            signer: None,
            delayed: Some(delayed),
        });
    }
}

/// Per-user items: run from the user's own process.
pub fn list_user() -> Vec<StartupItem> {
    let mut out = Vec::new();
    run_items(StartupLocation::RunUser, RUN, &mut out);
    run_items(StartupLocation::Run32User, RUN32, &mut out);
    run_items(StartupLocation::RunOnceUser, RUN_ONCE, &mut out);
    folder_items(StartupLocation::StartupFolderUser, &mut out);
    packaged_items(&mut out);
    out
}

/// Machine items: HKLM, the common Startup folder, third-party sign-in tasks and services.
pub fn list_machine() -> Vec<StartupItem> {
    let mut out = Vec::new();
    run_items(StartupLocation::RunMachine, RUN, &mut out);
    run_items(StartupLocation::Run32Machine, RUN32, &mut out);
    run_items(StartupLocation::RunOnceMachine, RUN_ONCE, &mut out);
    folder_items(StartupLocation::StartupFolderCommon, &mut out);
    if let Ok(t) = tasks::list() {
        out.extend(t);
    }
    service_items(&mut out);
    out
}

/// Does this item exist right now? Changes are only made to items that exist.
pub fn exists(location: StartupLocation, name: &str) -> bool {
    let all = if location.per_user() { list_user() } else { list_machine() };
    all.iter().any(|i| i.location == location && i.name.eq_ignore_ascii_case(name))
}

pub fn now_filetime() -> u64 {
    let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
}

/// Turns a Run or Startup-folder item on or off; returns the previous flag (for undo).
pub fn set_approved(location: StartupLocation, name: &str, enable: bool, dry_run: bool) -> Result<Option<Vec<u8>>, String> {
    if location.approved_subkey().is_none() {
        return Err("this item can't be turned off here".into());
    }
    if !item_name_valid(name) || !exists(location, name) {
        return Err(format!("{name} is no longer in {}", location.label()));
    }
    let prev = approved_flag(location, name);
    if !dry_run {
        if let Some(v) = approved_value(prev.as_deref(), enable, now_filetime()) {
            write_approved(location, name, Some(&v))?;
        }
    }
    Ok(prev)
}

/// Writes (or deletes, with `None`) the flag; used for changes and for undo.
pub fn write_approved(location: StartupLocation, name: &str, value: Option<&[u8]>) -> Result<(), String> {
    let sub = location.approved_subkey().ok_or("no StartupApproved key for this location")?;
    if !item_name_valid(name) || value.is_some_and(|v| !approved_value_valid(v)) {
        return Err("refused: unexpected startup data".into());
    }
    let (k, _) = hive(location)
        .create_subkey_with_flags(format!(r"{APPROVED}\{sub}"), KEY_READ | KEY_WRITE)
        .map_err(|e| e.to_string())?;
    match value {
        Some(v) => k
            .set_raw_value(
                name,
                &winreg::RegValue {
                    bytes: v.to_vec().into(),
                    vtype: REG_BINARY,
                },
            )
            .map_err(|e| e.to_string()),
        None => match k.delete_value(name) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
    }
}

/// COM for the calling thread, released on drop.
pub(crate) struct Com(bool);
impl Com {
    pub(crate) fn init() -> Com {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

pub mod tasks {
    //! Third-party scheduled tasks with a sign-in trigger (Task Scheduler 2.0 API).
    use super::Com;
    use crate::*;
    use windows::core::{Interface, BSTR};
    use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::{VARIANT, VT_I4};

    fn var_i32(i: i32) -> VARIANT {
        let mut v = VARIANT::default();
        unsafe {
            (*v.Anonymous.Anonymous).vt = VT_I4;
            (*v.Anonymous.Anonymous).Anonymous.lVal = i;
        }
        v
    }

    fn service() -> Result<ITaskService, String> {
        unsafe {
            let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
            s.Connect(&VARIANT::default(), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())
                .map_err(|e| e.to_string())?;
            Ok(s)
        }
    }

    fn has_logon_trigger(def: &ITaskDefinition) -> bool {
        unsafe {
            let Ok(triggers) = def.Triggers() else {
                return false;
            };
            let mut n = 0;
            if triggers.Count(&mut n).is_err() {
                return false;
            }
            (1..=n).any(|i| {
                triggers.get_Item(i).ok().is_some_and(|t| {
                    let mut ty = TASK_TRIGGER_TYPE2::default();
                    t.Type(&mut ty).is_ok() && ty == TASK_TRIGGER_LOGON
                })
            })
        }
    }

    fn first_exec(def: &ITaskDefinition) -> Option<(String, String)> {
        unsafe {
            let actions = def.Actions().ok()?;
            let mut n = 0;
            actions.Count(&mut n).ok()?;
            for i in 1..=n {
                let a = actions.get_Item(i).ok()?;
                if let Ok(e) = a.cast::<IExecAction>() {
                    let mut path = BSTR::new();
                    let mut args = BSTR::new();
                    e.Path(&mut path).ok()?;
                    let _ = e.Arguments(&mut args);
                    return Some((path.to_string(), args.to_string()));
                }
            }
            None
        }
    }

    fn walk(folder: &ITaskFolder, out: &mut Vec<StartupItem>, depth: u32) {
        unsafe {
            let path = folder.Path().map(|p| p.to_string()).unwrap_or_default();
            if third_party_task(&format!("{}\\", path.trim_end_matches('\\'))) || path == "\\" {
                if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
                    let n = tasks.Count().unwrap_or(0);
                    for i in 1..=n {
                        let Ok(t) = tasks.get_Item(&var_i32(i)) else {
                            continue;
                        };
                        let tp = t.Path().map(|p| p.to_string()).unwrap_or_default();
                        if !third_party_task(&tp) {
                            continue;
                        }
                        let Ok(def) = t.Definition() else {
                            continue;
                        };
                        if !has_logon_trigger(&def) {
                            continue;
                        }
                        let en = t.Enabled().unwrap_or(VARIANT_FALSE);
                        let (exe, args) = first_exec(&def).unwrap_or_default();
                        let display = t.Name().map(|n| n.to_string()).unwrap_or_else(|_| tp.clone());
                        out.push(StartupItem {
                            location: StartupLocation::Task,
                            name: tp,
                            display,
                            command: if args.is_empty() { exe.clone() } else { format!("{exe} {args}") },
                            exe: (!exe.is_empty()).then(|| exe.trim_matches('"').to_string()),
                            enabled: en.as_bool(),
                            control: StartupControl::Task,
                            signer: None,
                            delayed: None,
                        });
                    }
                }
            }
            if depth < 8 {
                if let Ok(subs) = folder.GetFolders(0) {
                    let n = subs.Count().unwrap_or(0);
                    for i in 1..=n {
                        if let Ok(f) = subs.get_Item(&var_i32(i)) {
                            let p = f.Path().map(|p| p.to_string()).unwrap_or_default();
                            if third_party_task(&format!("{p}\\")) {
                                walk(&f, out, depth + 1);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn list() -> Result<Vec<StartupItem>, String> {
        let _com = Com::init();
        let s = service()?;
        let root = unsafe { s.GetFolder(&BSTR::from("\\")) }.map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        walk(&root, &mut out, 0);
        Ok(out)
    }

    /// Enables or disables a third-party sign-in task; returns its previous state.
    pub fn set_enabled(path: &str, enable: bool, dry_run: bool) -> Result<bool, String> {
        if !third_party_task(path) || path.contains("..") {
            return Err("only third-party tasks can be changed".into());
        }
        let _com = Com::init();
        let s = service()?;
        let (dir, name) = path.rsplit_once('\\').ok_or("bad task path")?;
        let dir = if dir.is_empty() { "\\" } else { dir };
        unsafe {
            let folder = s.GetFolder(&BSTR::from(dir)).map_err(|e| e.to_string())?;
            let t = folder.GetTask(&BSTR::from(name)).map_err(|e| e.to_string())?;
            let def = t.Definition().map_err(|e| e.to_string())?;
            if !has_logon_trigger(&def) {
                return Err("only tasks that start at sign-in can be changed here".into());
            }
            let en = t.Enabled().map_err(|e| e.to_string())?;
            if !dry_run {
                t.SetEnabled(if enable { VARIANT_TRUE } else { VARIANT_FALSE })
                    .map_err(|e| e.to_string())?;
            }
            Ok(en.as_bool())
        }
    }
}

/// Delays (or stops delaying) an automatic third-party service; returns the previous setting.
pub fn set_service_delayed(name: &str, delayed: bool, dry_run: bool) -> Result<bool, String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Services::*;
    let item = list_machine()
        .into_iter()
        .find(|i| i.location == StartupLocation::Service && i.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("{name} is not an automatic third-party service"))?;
    let prev = item.delayed.unwrap_or(false);
    if dry_run {
        return Ok(prev);
    }
    unsafe {
        let scm = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(|e| e.to_string())?;
        let svc = OpenServiceW(scm, &HSTRING::from(name), SERVICE_CHANGE_CONFIG);
        let r = match svc {
            Ok(h) => {
                let mut info = SERVICE_DELAYED_AUTO_START_INFO {
                    fDelayedAutostart: delayed.into(),
                };
                let r = ChangeServiceConfig2W(h, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut info as *mut _ as *const _))
                    .map_err(|e| e.to_string());
                let _ = CloseServiceHandle(h);
                r
            }
            Err(e) => Err(e.to_string()),
        };
        let _ = CloseServiceHandle(scm);
        r.map(|_| prev)
    }
}

/// Services by name: state and program file, plus stop and start (PC Boost → Background, 8.5).
pub mod svc {
    use super::*;
    use windows::core::HSTRING;
    use windows::Win32::System::Services::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Svc {
        pub name: String,
        pub running: bool,
        /// The program file, expanded (lower-case).
        pub exe: Option<String>,
    }

    fn windir() -> String {
        std::env::var("SystemRoot")
            .unwrap_or_else(|_| r"C:\Windows".into())
            .to_ascii_lowercase()
    }

    /// Installed service names starting with `prefix` (case-insensitive), from the registry.
    pub fn names_with_prefix(prefix: &str) -> Vec<String> {
        let p = prefix.to_ascii_lowercase();
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services", KEY_READ)
            .map(|root| {
                root.enum_keys()
                    .filter_map(Result::ok)
                    .filter(|n| n.to_ascii_lowercase().starts_with(&p))
                    .collect()
            })
            .unwrap_or_default()
    }

    struct Handle(SC_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { CloseServiceHandle(self.0) };
        }
    }

    fn open(name: &str, access: u32) -> Result<Option<(Handle, Handle)>, String> {
        unsafe {
            let scm = Handle(OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(|e| e.to_string())?);
            match OpenServiceW(scm.0, &HSTRING::from(name), access) {
                Ok(h) => Ok(Some((scm, Handle(h)))),
                // ERROR_SERVICE_DOES_NOT_EXIST
                Err(e) if e.code().0 as u32 == 0x8007_0424 => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    fn running(h: &Handle) -> Result<u32, String> {
        let mut st = SERVICE_STATUS::default();
        unsafe { QueryServiceStatus(h.0, &mut st) }.map_err(|e| e.to_string())?;
        Ok(st.dwCurrentState.0)
    }

    /// None when the service isn't installed.
    pub fn query(name: &str) -> Result<Option<Svc>, String> {
        if !crate::item_name_valid(name) {
            return Err(format!("{name:?} is not a service name"));
        }
        let Some((_scm, h)) = open(name, SERVICE_QUERY_STATUS)? else {
            return Ok(None);
        };
        let state = running(&h)?;
        let image: String = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(format!(r"SYSTEM\CurrentControlSet\Services\{name}"), KEY_READ)
            .and_then(|k| k.get_value("ImagePath"))
            .unwrap_or_default();
        Ok(Some(Svc {
            name: name.into(),
            running: state != SERVICE_STOPPED.0,
            exe: crate::service_exe(&image, &windir()),
        }))
    }

    /// Stops (`run` false) or starts a service and waits up to 15 s for it to get there.
    pub fn run(name: &str, run: bool) -> Result<(), String> {
        if !crate::item_name_valid(name) {
            return Err(format!("{name:?} is not a service name"));
        }
        let access = SERVICE_QUERY_STATUS | if run { SERVICE_START } else { SERVICE_STOP };
        let (_scm, h) = open(name, access)?.ok_or_else(|| format!("{name} is not installed"))?;
        let want = if run { SERVICE_RUNNING.0 } else { SERVICE_STOPPED.0 };
        if running(&h)? == want {
            return Ok(());
        }
        unsafe {
            if run {
                StartServiceW(h.0, None).map_err(|e| e.to_string())?;
            } else {
                let mut st = SERVICE_STATUS::default();
                ControlService(h.0, SERVICE_CONTROL_STOP, &mut st).map_err(|e| e.to_string())?;
            }
        }
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(15) {
            if running(&h)? == want {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Err(format!("{name} did not {} within 15 s", if run { "start" } else { "stop" }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read-only: lists what starts with Windows on this machine.
    #[test]
    fn lists_startup_items_read_only() {
        let t = std::time::Instant::now();
        let user = list_user();
        let machine = list_machine();
        for i in user.iter().chain(&machine) {
            assert!(!i.name.is_empty());
            if i.control == StartupControl::Approved {
                assert!(i.location.approved_subkey().is_some());
            }
        }
        let count = |l: StartupLocation| user.iter().chain(&machine).filter(|i| i.location == l).count();
        eprintln!(
            "user {} machine {} (tasks {}, services {}, packaged {}) in {:?}",
            user.len(),
            machine.len(),
            count(StartupLocation::Task),
            count(StartupLocation::Service),
            count(StartupLocation::Packaged),
            t.elapsed()
        );
    }

    /// Read-only: Windows Search is a service in System32 on every Windows 11 PC.
    #[test]
    fn queries_a_service_read_only() {
        if let Some(w) = svc::query("WSearch").unwrap() {
            assert!(w.exe.as_deref().unwrap().ends_with(r"\system32\searchindexer.exe"), "{w:?}");
        }
        assert_eq!(svc::query("OtxNoSuchService123").unwrap(), None);
        assert!(svc::query(r"..\x").is_err());
        assert!(svc::names_with_prefix("WSearch").iter().any(|n| n.eq_ignore_ascii_case("WSearch")));
    }
}
