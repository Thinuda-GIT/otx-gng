//! Diagnostics export (Step 16). The ZIP itself is built and redacted in the UI
//! (`src/lib/diagnostics.ts`), where the user sees every file before saving. Here: the few facts
//! the UI can't read itself (the names to redact, the Core's recent log lines) and the save.

use crate::AppState;
use otx_protocol::{Request, Response};
use std::sync::atomic::{AtomicBool, Ordering};

/// Settings → Privacy → "Save crash reports" (off by default). The UI sets it at start and on change.
static CRASH_REPORTS: AtomicBool = AtomicBool::new(false);

fn crash_dir() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("OTX.GNG")
            .join("crash"),
    )
}

/// `C:\Users\<name>\…` → `C:\Users\<user>\…` (the same rule as the Core's log redaction).
pub fn redact_paths(text: &str) -> String {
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

/// Keeps the default panic output and, when the user turned crash reports on, also writes a
/// redacted text file on this PC (never sent anywhere). At most the 5 newest are kept.
pub fn install_crash_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if CRASH_REPORTS.load(Ordering::Relaxed) {
            if let Some(dir) = crash_dir() {
                let _ = std::fs::create_dir_all(&dir);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let text = format!(
                    "OTX.GNG {} crash report\nunix time {now}\n{}\n",
                    env!("CARGO_PKG_VERSION"),
                    redact_paths(&info.to_string())
                );
                let _ = std::fs::write(dir.join(format!("crash-{now}.txt")), text);
                prune(&dir, 5);
            }
        }
        previous(info);
    }));
}

fn crash_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("crash-") && n.ends_with(".txt"))
        })
        .collect();
    v.sort();
    v
}

fn prune(dir: &std::path::Path, keep: usize) {
    let v = crash_files(dir);
    for p in &v[..v.len().saturating_sub(keep)] {
        let _ = std::fs::remove_file(p);
    }
}

#[tauri::command]
pub fn set_crash_reports(on: bool) {
    CRASH_REPORTS.store(on, Ordering::Relaxed);
}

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
    /// The newest saved crash report, if crash reports are on and one exists.
    pub last_crash: Option<String>,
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
        last_crash: crash_dir()
            .and_then(|d| crash_files(&d).pop())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| redact_paths(&t)),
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
    fn crash_text_has_no_user_folder() {
        assert_eq!(
            super::redact_paths(r"panicked at C:\Users\alice\src\x.rs:1"),
            r"panicked at C:\Users\<user>\src\x.rs:1"
        );
        assert_eq!(super::redact_paths(r"C:\Users\Public\x"), r"C:\Users\Public\x");
    }

    #[test]
    fn prune_keeps_the_newest() {
        let d = std::env::temp_dir().join(format!("otx-crash-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for i in 10..17 {
            std::fs::write(d.join(format!("crash-{i}.txt")), "x").unwrap();
        }
        super::prune(&d, 5);
        let left = super::crash_files(&d);
        assert_eq!(left.len(), 5);
        assert!(left[0].ends_with("crash-12.txt"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_plain_zip_names_are_saved() {
        assert!(super::safe_name("OTX.GNG diagnostics 2026-12-07.zip").is_some());
        for bad in ["..\\x.zip", "a/b.zip", "x.exe", ".zip", "c:x.zip", ""] {
            assert!(super::safe_name(bad).is_none(), "{bad}");
        }
    }
}
