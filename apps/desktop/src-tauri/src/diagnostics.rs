//! Diagnostics export (Step 16). The ZIP itself is built and redacted in the UI
//! (`src/lib/diagnostics.ts`), where the user sees every file before saving. Here: the few facts
//! the UI can't read itself (the names to redact, the Core's recent log lines) and the save.

use crate::AppState;
use otx_protocol::{Request, Response};
use std::sync::atomic::{AtomicBool, Ordering};

/// Settings → Privacy → "Save crash reports" (off by default). Stored as a marker file so the
/// choice holds from the very start of the next run; the UI also sends it at start and on change.
static CRASH_REPORTS: AtomicBool = AtomicBool::new(false);

fn crash_dir() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("OTX.GNG")
            .join("crash"),
    )
}

const MARKER: &str = "reports-on";

/// `…\Users\<name>\…` → `…\Users\<user>\…` for any slash style (`\`, `/`, the doubled `\\` of
/// Debug output) and UNC paths, plus the account name wherever it appears.
pub fn redact_paths(text: &str) -> String {
    let user = std::env::var("USERNAME").ok().filter(|u| u.trim().len() >= 2);
    redact_with(text, user.as_deref())
}

fn redact_with(text: &str, user: Option<&str>) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(off) = lower[i..].find("users") {
        let at = i + off;
        let before = text[..at].chars().next_back();
        let after_word = at + "users".len();
        let seps = text[after_word..].chars().take_while(|c| *c == '\\' || *c == '/').count();
        if !matches!(before, Some('\\' | '/')) || seps == 0 {
            out.push_str(&text[i..after_word]);
            i = after_word;
            continue;
        }
        let start = after_word + seps;
        out.push_str(&text[i..start]);
        let tail = &text[start..];
        let end = tail.find(['\\', '/', '"', '\'', '\r', '\n']).unwrap_or(tail.len());
        let name = &tail[..end];
        let shared = ["public", "default", "all users"].iter().any(|s| name.eq_ignore_ascii_case(s));
        out.push_str(if shared || name.is_empty() { name } else { "<user>" });
        i = start + end;
    }
    out.push_str(&text[i..]);
    match user {
        Some(u) => replace_word_ci(&out, u, "<user>"),
        None => out,
    }
}

/// Case-insensitive replacement of `word` where it isn't part of a longer name.
fn replace_word_ci(text: &str, word: &str, with: &str) -> String {
    let (lt, lw) = (text.to_lowercase(), word.to_lowercase());
    if lt.len() != text.len() || lw.is_empty() {
        return text.to_string(); // non-ASCII case folding changed lengths: leave as is
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(off) = lt[i..].find(&lw) {
        let at = i + off;
        let end = at + lw.len();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(text[..at].chars().next_back()) && edge(text[end..].chars().next()) {
            out.push_str(&text[i..at]);
            out.push_str(with);
        } else {
            out.push_str(&text[i..end]);
        }
        i = end;
    }
    out.push_str(&text[i..]);
    out
}

/// Keeps the default panic output and, when the user turned crash reports on, also writes a
/// redacted text file on this PC (never sent anywhere). At most the 5 newest are kept. Panics a
/// background task recovers from are written too: each one is a bug worth reporting.
pub fn install_crash_hook() {
    if let Some(dir) = crash_dir() {
        CRASH_REPORTS.store(dir.join(MARKER).is_file(), Ordering::Relaxed);
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if CRASH_REPORTS.load(Ordering::Relaxed) {
            if let Some(dir) = crash_dir() {
                let _ = std::fs::create_dir_all(&dir);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                let text = format!(
                    "OTX.GNG {} crash report\nunix time {}\n{}\n",
                    env!("CARGO_PKG_VERSION"),
                    now.as_secs(),
                    redact_paths(&info.to_string())
                );
                // Seconds plus nanoseconds: two panics in one second keep both files.
                let name = format!("crash-{}-{:09}.txt", now.as_secs(), now.subsec_nanos());
                let _ = std::fs::write(dir.join(name), text);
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
    if let Some(dir) = crash_dir() {
        let marker = dir.join(MARKER);
        if on {
            let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&marker, b"1"));
        } else {
            let _ = std::fs::remove_file(&marker);
        }
    }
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
    /// The newest saved crash report, only while crash reports are on.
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
            .filter(|_| CRASH_REPORTS.load(Ordering::Relaxed))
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

/// Saves the ZIP the user previewed into Downloads (or the temp folder when there is none) and
/// returns the full path, which the UI shows. An existing file is never overwritten: " (2)" …
/// is added instead. The UI checks the 32 MB limit before sending.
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
    let path = free_path(&dir, &name);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes))
        .map_err(|e| format!("Could not save the export: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn free_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let stem = name.trim_end_matches(".zip");
    (1..100)
        .map(|n| dir.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}).zip") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{stem} ({}).zip", std::process::id())))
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
        let r = |t: &str| super::redact_with(t, Some("alice"));
        assert_eq!(r(r"at C:\\Users\\alice\\src"), r"at C:\\Users\\<user>\\src");
        assert_eq!(r("C:/Users/Joe Bloggs/x"), "C:/Users/<user>/x");
        assert_eq!(r(r"\\pc\c$\Users\bob\x"), r"\\pc\c$\Users\<user>\x");
        assert_eq!(r("user alice failed; malice stays"), "user <user> failed; malice stays");
        assert_eq!(r("no users here"), "no users here");
    }

    #[test]
    fn saving_never_overwrites() {
        let d = tempfile_dir("save");
        std::fs::write(d.join("a.zip"), "x").unwrap();
        assert!(super::free_path(&d, "a.zip").ends_with("a (2).zip"));
        assert!(super::free_path(&d, "b.zip").ends_with("b.zip"));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn tempfile_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("otx-diag-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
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
