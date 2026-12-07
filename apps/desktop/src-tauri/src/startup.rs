//! PC Boost → Startup (MASTER_PROMPT 8.4). Per-user items (HKCU, the user's Startup folder,
//! Store apps) are read and changed here, in the user's session, through the app's undo ledger;
//! machine items come from the Core, which journals its changes.

use crate::AppState;
use otx_protocol::{ActionResult, CoreLink, Request, Response};
use otx_startup::{StartupItem, StartupLocation};
use otx_tweaks::model::{Op, RegValue, Root};

const CORE_DOWN: &str = "The OTX.GNG Core service isn't running, so machine-wide startup items can't be changed.";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupView {
    items: Vec<StartupItem>,
    /// Machine items came from the Core and can be changed.
    core: bool,
}

/// A local drive path; UNC and device paths are never opened (no SMB authentication).
fn local_path(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' && !p.contains("..")
}

fn signer_of(exe: &str) -> Option<String> {
    (local_path(exe) && std::path::Path::new(exe).is_file())
        .then(|| otx_monitor::details::signature(exe).1)
        .flatten()
}

/// Anti-cheat and security software is listed but view-only (3.1.7, 3.3).
fn guard(i: &mut StartupItem) {
    if otx_monitor::policy::startup_protected(&i.name, i.exe.as_deref(), i.signer.as_deref()) {
        i.control = otx_startup::StartupControl::ViewOnly;
    }
}

fn with_signers(mut items: Vec<StartupItem>) -> Vec<StartupItem> {
    let mut cache = std::collections::HashMap::<String, Option<String>>::new();
    for i in &mut items {
        if let Some(exe) = i.exe.clone() {
            i.signer = cache.entry(exe.to_ascii_lowercase()).or_insert_with(|| signer_of(&exe)).clone();
        }
        guard(i);
    }
    items
}

#[tauri::command]
pub async fn startup_list(state: tauri::State<'_, AppState>) -> Result<StartupView, String> {
    let user = tokio::task::spawn_blocking(|| with_signers(otx_startup::win::list_user()));
    let (machine, core) = match state.core.call(Request::ListStartup).await {
        Ok(Response::Startup(v)) => (v, true),
        // Without the Core the machine list is still shown (read-only, as this user sees it).
        _ => (
            tokio::task::spawn_blocking(|| with_signers(otx_startup::win::list_machine()))
                .await
                .map_err(|e| e.to_string())?,
            false,
        ),
    };
    let mut items = user.await.map_err(|e| e.to_string())?;
    items.extend(machine);
    Ok(StartupView { items, core })
}

/// A per-user Run or Startup-folder item on or off, recorded in the app's undo ledger.
fn set_user(location: StartupLocation, name: String, enable: bool, dry_run: bool) -> Result<ActionResult, String> {
    let sub = location.approved_subkey().ok_or("this item can't be turned off here")?;
    if !otx_startup::item_name_valid(&name) || !otx_startup::win::exists(location, &name) {
        return Err(format!("{name} is no longer in {}", location.label()));
    }
    let protected = otx_startup::win::list_user()
        .into_iter()
        .find(|i| i.location == location && i.name.eq_ignore_ascii_case(&name))
        .map(|mut i| {
            i.signer = i.exe.as_deref().and_then(signer_of);
            guard(&mut i);
            i.control == otx_startup::StartupControl::ViewOnly
        })
        .unwrap_or(false);
    if protected {
        return Err(format!("{name} is anti-cheat or security software, so OTX.GNG doesn't change it"));
    }
    let prev = otx_startup::win::approved_flag(location, &name);
    let word = if enable { "on" } else { "off" };
    let changes = vec![format!("Startup: {name} ({}) → {word}", location.label())];
    if otx_startup::approved_enabled(prev.as_deref()) == enable {
        return Ok(ActionResult {
            dry_run: true,
            changes: vec![format!("Startup: {name} is already {word}")],
            change_id: None,
        });
    }
    if dry_run {
        return Ok(ActionResult {
            dry_run,
            changes,
            change_id: None,
        });
    }
    let id = otx_startup::item_id(location, &name);
    // The ledger keeps the original flag: undo returns to it, even after several changes.
    let ops = match otx_startup::approved_value(prev.as_deref(), enable, otx_startup::win::now_filetime()) {
        Some(v) => vec![Op::Reg {
            root: Root::Hkcu,
            key: format!(r"{APPROVED}\{sub}"),
            name: name.clone(),
            value: RegValue::Binary(v),
        }],
        None => vec![],
    };
    crate::boost::set_user_ops(&id, &format!("Startup: {name} {word}"), ops)?;
    Ok(ActionResult {
        dry_run,
        changes,
        change_id: Some(format!("user:{id}")),
    })
}

#[tauri::command]
pub async fn startup_set(
    state: tauri::State<'_, AppState>,
    location: StartupLocation,
    name: String,
    enable: bool,
    dry_run: bool,
) -> Result<ActionResult, String> {
    if location.per_user() {
        return tokio::task::spawn_blocking(move || set_user(location, name, enable, dry_run))
            .await
            .map_err(|e| e.to_string())?;
    }
    core_action(
        &state,
        Request::SetStartup {
            location,
            name,
            enable,
            dry_run,
        },
    )
    .await
}

#[tauri::command]
pub async fn startup_delay(state: tauri::State<'_, AppState>, name: String, delayed: bool, dry_run: bool) -> Result<ActionResult, String> {
    core_action(&state, Request::SetServiceDelayed { name, delayed, dry_run }).await
}

async fn core_action(state: &AppState, r: Request) -> Result<ActionResult, String> {
    match state.core.call(r).await {
        Ok(Response::Action(a)) => Ok(a),
        Ok(_) => Err("unexpected reply from the Core".into()),
        Err(e) if e.link != CoreLink::Connected => Err(CORE_DOWN.into()),
        Err(e) => Err(e.message),
    }
}
