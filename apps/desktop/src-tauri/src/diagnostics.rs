//! Diagnostics export (Step 16). The ZIP itself is built and redacted in the UI
//! (`src/lib/diagnostics.ts`), where the user sees every file before saving. Here: the few facts
//! the UI can't read itself (the names to redact, the Core's recent log lines) and the save.

use crate::AppState;
use otx_protocol::{Request, Response};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsContext {
    /// Replaced by `<user>` everywhere in the export.
    pub user_name: Option<String>,
    /// Replaced by `<pc>` everywhere in the export.
    pub computer_name: Option<String>,
    /// The Core's last log lines (already redacted by the Core), or None when it isn't reachable.
    pub core_log: Option<Vec<String>>,
    /// Why the log is missing, in plain words.
    pub core_log_note: Option<String>,
}

#[tauri::command]
pub async fn diagnostics_context(state: tauri::State<'_, AppState>) -> Result<DiagnosticsContext, String> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let (core_log, core_log_note) = match state.core.call(Request::GetLogTail { lines: 300 }).await {
        Ok(Response::LogTail(lines)) => (Some(lines), None),
        Ok(_) => (None, Some("The Core sent an unexpected reply.".to_string())),
        Err(e) => (None, Some(format!("The Core's log wasn't available: {}", e.message))),
    };
    Ok(DiagnosticsContext {
        user_name: env("USERNAME"),
        computer_name: env("COMPUTERNAME"),
        core_log,
        core_log_note,
    })
}

/// A file name the export may use: letters, digits, space, dot, dash and underscore, ending .zip.
fn safe_name(name: &str) -> Option<String> {
    let ok = !name.is_empty()
        && name.len() <= 80
        && name.ends_with(".zip")
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c));
    ok.then(|| name.to_string())
}

/// Saves the ZIP the user previewed into Downloads and returns the path.
#[tauri::command]
pub async fn diagnostics_save(name: String, bytes: Vec<u8>) -> Result<String, String> {
    let name = safe_name(&name).ok_or("That file name isn't allowed.")?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("The export is larger than 32 MB.".into());
    }
    let dir = std::env::var_os("USERPROFILE")
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(name);
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save the export: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_zip_names_are_saved() {
        assert!(super::safe_name("OTX.GNG diagnostics 2026-12-07.zip").is_some());
        for bad in ["..\\x.zip", "a/b.zip", "x.exe", ".zip", "c:x.zip", ""] {
            assert!(super::safe_name(bad).is_none(), "{bad}");
        }
    }
}
