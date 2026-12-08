//! PC Boost → Background (MASTER_PROMPT 8.5), user side. "Close during play" runs here, in the
//! user's session, because a LocalSystem service can't see the user's windows: OTX asks each
//! chosen app's windows to close (WM_CLOSE, like clicking X), waits, and only ends the app when
//! the user picked "force" for it — through the Core, which refuses protected and kept apps.
//! Apps marked "relaunch" are started again after the session.

use crate::AppState;
use otx_protocol::{CoreLink, ProcessRef, Request, Response};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10);

/// Program files to start again when the session ends.
static RELAUNCH: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(serde::Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CloseApp {
    exe: String,
    #[serde(default)]
    force: bool,
    #[serde(default)]
    relaunch: bool,
}

#[derive(serde::Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Closed {
    exe: String,
    /// It is no longer running (or would be closed, in dry run).
    closed: bool,
    forced: bool,
    note: String,
}

pub fn exe_name_ok(n: &str) -> bool {
    n.len() < 128 && n.to_ascii_lowercase().ends_with(".exe") && !n.contains(['\\', '/', ':', '"', '*', '?', '<', '>', '|'])
}

/// Why OTX never closes this app, if it doesn't (3.3: protected apps, the game and launchers,
/// the user's keep-untouched list, OTX itself).
fn refusal(exe: &str, own: &str, keep: &[String], game: Option<&str>) -> Option<&'static str> {
    let category = otx_monitor::policy::lookup(exe).map(|k| k.category.as_str());
    if !exe_name_ok(exe) {
        Some("not a plain program name")
    } else if exe.eq_ignore_ascii_case(own) {
        Some("that's OTX.GNG itself")
    } else if otx_monitor::policy::is_anticheat(exe) {
        Some("anti-cheat software is never touched")
    } else if otx_monitor::policy::is_protected(exe) {
        Some("protected: Windows, security, voice chat, streaming, input and audio apps are never closed")
    } else if game.is_some_and(|g| g.eq_ignore_ascii_case(exe)) || matches!(category, Some("game" | "launcher")) {
        Some("games and game launchers are never closed")
    } else if keep.iter().any(|k| k.eq_ignore_ascii_case(exe)) {
        Some("it's on your Keep untouched list")
    } else {
        None
    }
}

/// The same check for one app with no session context (imported profiles, Step 10).
pub fn refusal_for(exe: &str) -> Option<&'static str> {
    let own = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_default();
    refusal(exe, &own, &[], None)
}

/// 3.3 matches by signer too: a security or anti-cheat vendor's program under another name.
fn signer_refusal(path: Option<&str>) -> Option<&'static str> {
    let signer = otx_monitor::details::signature(path?).1?;
    (otx_monitor::policy::is_protected_signer(&signer) || otx_monitor::policy::is_anticheat_signer(&signer))
        .then_some("signed by a security or anti-cheat vendor, so it's never closed")
}

/// This user's running instances of `exe`: (pid, create time).
fn running(exe: &str) -> Vec<(u32, u64)> {
    let ps = otx_monitor::nt::processes().unwrap_or_default();
    let me = std::process::id();
    let Some(session) = ps.iter().find(|p| p.pid == me).map(|p| p.session_id) else {
        return vec![];
    };
    ps.iter()
        .filter(|p| p.session_id == session && p.name.eq_ignore_ascii_case(exe))
        .map(|p| (p.pid, p.create_time))
        .collect()
}

/// Posts WM_CLOSE to the visible top-level windows of these processes. Returns how many.
fn ask_to_close(pids: &[u32]) -> usize {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    struct Ctx<'a> {
        pids: &'a [u32],
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(l.0 as *mut Ctx) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        if ctx.pids.contains(&pid) && unsafe { IsWindowVisible(h) }.as_bool() && !owned {
            ctx.found.push(h);
        }
        true.into()
    }
    let mut ctx = Ctx { pids, found: vec![] };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    for h in &ctx.found {
        let _ = unsafe { PostMessageW(Some(*h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    ctx.found.len()
}

fn path_of(pid: u32) -> Option<String> {
    let nt = otx_monitor::nt::image_nt_path(pid)?;
    let p = otx_monitor::calc::nt_to_dos(&nt, &otx_monitor::dos_device_map());
    (p.len() > 3 && p.as_bytes()[1] == b':').then_some(p)
}

fn wait_gone(exe: &str, set: &[(u32, u64)]) -> Vec<(u32, u64)> {
    let t = Instant::now();
    loop {
        let left: Vec<_> = running(exe).into_iter().filter(|p| set.contains(p)).collect();
        if left.is_empty() || t.elapsed() >= WAIT {
            return left;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[tauri::command]
pub async fn close_apps(
    state: tauri::State<'_, AppState>,
    apps: Vec<CloseApp>,
    keep: Vec<String>,
    game: Option<String>,
    dry_run: bool,
) -> Result<Vec<Closed>, String> {
    close_list(&state, apps, keep, game, dry_run).await
}

/// "Close during play" for these apps (also used by automatic Game Mode for a game's profile).
pub async fn close_list(
    state: &AppState,
    apps: Vec<CloseApp>,
    keep: Vec<String>,
    game: Option<String>,
    dry_run: bool,
) -> Result<Vec<Closed>, String> {
    let own = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let mut out = Vec::new();
    for a in apps.into_iter().take(50) {
        let mut r = Closed {
            exe: a.exe.clone(),
            closed: false,
            forced: false,
            note: String::new(),
        };
        if let Some(why) = refusal(&a.exe, &own, &keep, game.as_deref()) {
            r.note = format!("Left running: {why}");
            out.push(r);
            continue;
        }
        let exe = a.exe.clone();
        let pids = tokio::task::spawn_blocking(move || running(&exe))
            .await
            .map_err(|e| e.to_string())?;
        if pids.is_empty() {
            r.note = "Not running".into();
            out.push(r);
            continue;
        }
        let path = pids.iter().find_map(|p| path_of(p.0));
        let p2 = path.clone();
        if let Some(why) = tokio::task::spawn_blocking(move || signer_refusal(p2.as_deref()))
            .await
            .map_err(|e| e.to_string())?
        {
            r.note = format!("Left running: {why}");
            out.push(r);
            continue;
        }
        if dry_run {
            r.closed = true;
            r.note = format!("Would ask it to close{}", if a.force { ", then end it if it doesn't" } else { "" });
            out.push(r);
            continue;
        }
        let (exe, set) = (a.exe.clone(), pids.clone());
        let (asked, left) = tokio::task::spawn_blocking(move || {
            let asked = ask_to_close(&set.iter().map(|p| p.0).collect::<Vec<_>>());
            (asked, if asked > 0 { wait_gone(&exe, &set) } else { set })
        })
        .await
        .map_err(|e| e.to_string())?;
        if left.is_empty() {
            r.closed = true;
            r.note = "Closed".into();
        } else if a.force {
            let mut ended = 0;
            for (pid, create_time) in &left {
                let target = ProcessRef {
                    pid: *pid,
                    create_time: *create_time,
                };
                match state.core.call(Request::EndProcess { target, dry_run: false }).await {
                    Ok(Response::Action(_)) => ended += 1,
                    Err(e) if e.link != CoreLink::Connected => {
                        r.note = "It didn't close, and the Core service isn't running to end it".into();
                    }
                    Err(e) => r.note = e.message,
                    Ok(_) => {}
                }
            }
            r.closed = ended == left.len();
            r.forced = ended > 0;
            if r.closed {
                r.note = "Ended (it didn't close within 10 s)".into();
            }
        } else {
            r.note = if asked == 0 {
                "Left running: it has no window to close (force is off)".into()
            } else {
                "Left running: it didn't close within 10 s (it may be asking to save)".into()
            };
        }
        if r.closed && a.relaunch {
            if let Some(p) = path {
                RELAUNCH.lock().unwrap_or_else(|p| p.into_inner()).push(p);
            }
        }
        tracing::info!(exe = %r.exe, closed = r.closed, forced = r.forced, "close during play");
        out.push(r);
    }
    Ok(out)
}

/// Starts the apps closed for the session again (those marked "relaunch"). Returns their paths.
#[tauri::command]
pub fn relaunch_closed() -> Vec<String> {
    let paths: Vec<String> = std::mem::take(&mut *RELAUNCH.lock().unwrap_or_else(|p| p.into_inner()));
    let mut started = Vec::new();
    for p in paths {
        if std::path::Path::new(&p).is_file() {
            let dir = std::path::Path::new(&p).parent().map(|d| d.to_path_buf());
            let mut c = std::process::Command::new(&p);
            if let Some(d) = dir {
                c.current_dir(d);
            }
            match c.spawn() {
                Ok(_) => started.push(p),
                Err(e) => tracing::warn!(path = %p, error = %e, "relaunch failed"),
            }
        }
    }
    started
}

/// Sends the keep-untouched list to the Core, which stores and enforces it. `false` when the
/// Core isn't running (the app sends it again on the next session).
#[tauri::command]
pub async fn keep_set(state: tauri::State<'_, AppState>, exes: Vec<String>) -> Result<bool, String> {
    if exes.len() > 200 || !exes.iter().all(|e| exe_name_ok(e)) {
        return Err("the keep-untouched list must be plain program names (name.exe)".into());
    }
    match state.core.call(Request::SetKeepUntouched { exes }).await {
        Ok(_) => Ok(true),
        Err(e) if e.link != CoreLink::Connected => Ok(false),
        Err(e) => Err(e.message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_closes_protected_apps_or_itself() {
        let none: Vec<String> = vec![];
        assert_eq!(refusal("otx-gng.exe", "otx-gng.exe", &none, None), Some("that's OTX.GNG itself"));
        for p in [
            "explorer.exe",
            "MsMpEng.exe",
            "Discord.exe",
            "obs64.exe",
            "EasyAntiCheat.exe",
            "vgc.exe",
            "steam.exe",
            "EpicGamesLauncher.exe",
        ] {
            assert!(refusal(p, "otx-gng.exe", &none, None).is_some(), "{p}");
        }
        assert!(refusal(r"..\x.exe", "otx-gng.exe", &none, None).is_some());
        assert_eq!(refusal("OneDrive.exe", "otx-gng.exe", &none, None), None);
        // The session's game and the user's keep-untouched apps (Step 8 review B2, S5).
        assert!(refusal("MyIndieGame.exe", "otx-gng.exe", &none, Some("myindiegame.exe")).is_some());
        assert!(refusal("OneDrive.exe", "otx-gng.exe", &["onedrive.exe".into()], None).is_some());
    }

    /// Read-only: finds this test's own process in its session; never posts anything.
    #[test]
    fn finds_running_instances_read_only() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_string_lossy().into_owned();
        assert!(running(&name).iter().any(|p| p.0 == std::process::id()));
        assert!(path_of(std::process::id()).is_some_and(|p| p.to_ascii_lowercase().ends_with(&name.to_ascii_lowercase())));
    }
}
