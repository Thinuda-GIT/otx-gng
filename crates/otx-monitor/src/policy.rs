//! Process knowledge and the protected-process policy. The Core uses `is_protected` as the
//! authoritative check before any process action; the UI uses it only to grey out buttons.

use otx_protocol::{ProcessCategory, SafeToClose};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct Knowledge {
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub publisher: String,
    pub safe: String,
    pub desc: String,
}

#[derive(Deserialize)]
struct KnowledgeFile {
    processes: HashMap<String, Knowledge>,
}

/// "What is this process?" data: `data/processes.json` (validated against its schema in CI).
pub fn knowledge() -> &'static HashMap<String, Knowledge> {
    static K: OnceLock<HashMap<String, Knowledge>> = OnceLock::new();
    K.get_or_init(|| {
        serde_json::from_str::<KnowledgeFile>(include_str!("../../../data/processes.json"))
            .map(|f| f.processes)
            .expect("data/processes.json is valid (checked by tests)")
    })
}

pub fn lookup(exe: &str) -> Option<&'static Knowledge> {
    knowledge().get(&exe.to_ascii_lowercase())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProtectedGroup {
    names: Vec<String>,
    signers: Vec<String>,
    categories: Vec<String>,
}

#[derive(Deserialize)]
struct ProtectedFile {
    groups: Vec<ProtectedGroup>,
}

#[derive(Deserialize)]
pub struct AntiCheatProduct {
    pub id: String,
    pub name: String,
    pub signers: Vec<String>,
    pub processes: Vec<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(rename = "kernelLevel")]
    pub kernel_level: bool,
}

#[derive(Deserialize)]
struct AntiCheatFile {
    products: Vec<AntiCheatProduct>,
}

/// `data/anticheat.json`.
pub fn anticheat_products() -> &'static [AntiCheatProduct] {
    static A: OnceLock<Vec<AntiCheatProduct>> = OnceLock::new();
    A.get_or_init(|| {
        serde_json::from_str::<AntiCheatFile>(include_str!("../../../data/anticheat.json"))
            .map(|f| f.products)
            .expect("data/anticheat.json is valid (checked by tests)")
    })
}

struct Protected {
    names: HashSet<String>,
    signers: Vec<String>,
}

/// The never-touch list (`data/protected.json`, MASTER_PROMPT 3.3), resolved once: names from
/// every group, plus every process in a protected category of processes.json, plus every
/// anti-cheat process; signers of security and anti-cheat vendors.
fn protected() -> &'static Protected {
    static P: OnceLock<Protected> = OnceLock::new();
    P.get_or_init(|| {
        let f: ProtectedFile =
            serde_json::from_str(include_str!("../../../data/protected.json")).expect("data/protected.json is valid (checked by tests)");
        let mut names = HashSet::new();
        let mut signers = Vec::new();
        let mut categories = HashSet::new();
        for g in f.groups {
            names.extend(g.names.into_iter().map(|n| n.to_ascii_lowercase()));
            signers.extend(g.signers);
            categories.extend(g.categories);
        }
        for (exe, k) in knowledge() {
            if categories.contains(&k.category) {
                names.insert(exe.clone());
            }
        }
        for a in anticheat_products() {
            names.extend(a.processes.iter().map(|p| p.to_ascii_lowercase()));
            signers.extend(a.signers.iter().cloned());
        }
        Protected { names, signers }
    })
}

/// Anti-cheat services by service name (`data/anticheat.json`).
pub fn is_anticheat_service(name: &str) -> bool {
    anticheat_products()
        .iter()
        .any(|a| a.services.iter().any(|s| s.eq_ignore_ascii_case(name)))
}

/// Startup items OTX.GNG lists but never turns off or delays (3.1.7, 3.3, 3.4): anti-cheat
/// services and programs, security software (by category or by its vendor's signature).
/// `name` is the service or entry name, `exe` the program path, `signer` its signature.
pub fn startup_protected(name: &str, exe: Option<&str>, signer: Option<&str>) -> bool {
    let file = exe.map(|e| e.rsplit(['\\', '/']).next().unwrap_or(e).to_ascii_lowercase());
    is_anticheat_service(name)
        || file.as_deref().is_some_and(|f| {
            is_anticheat(f) || lookup(f).is_some_and(|k| matches!(k.category.as_str(), "security" | "anticheat" | "system"))
        })
        || signer.is_some_and(|s| is_protected_signer(s) || is_anticheat_signer(s))
}

/// Anti-cheat processes: OTX.GNG never opens a handle to them at all.
pub fn is_anticheat(exe: &str) -> bool {
    let e = exe.to_ascii_lowercase();
    anticheat_products()
        .iter()
        .any(|a| a.processes.iter().any(|p| p.eq_ignore_ascii_case(&e)))
        || e.starts_with("easyanticheat")
        || e.starts_with("beservice")
        || e.contains("anticheat")
}

/// Signer check (3.3: match by path plus signer, not by name alone). A security or anti-cheat
/// vendor's signature protects a process whatever its file is called.
pub fn is_protected_signer(signer: &str) -> bool {
    protected().signers.iter().any(|s| s.eq_ignore_ascii_case(signer))
}

pub fn is_anticheat_signer(signer: &str) -> bool {
    anticheat_products()
        .iter()
        .any(|a| a.signers.iter().any(|s| s.eq_ignore_ascii_case(signer)))
}

/// Never ended, never re-prioritised, never trimmed, never shaped. Name matching is a safety
/// net on top of the signer check in `access::open`: protecting too much is the safe failure.
pub fn is_protected(exe: &str) -> bool {
    let e = exe.to_ascii_lowercase();
    protected().names.contains(&e) || is_anticheat(&e)
}

pub fn category_of(exe: &str, session_id: u32, path: Option<&str>) -> ProcessCategory {
    if let Some(k) = lookup(exe) {
        return match k.category.as_str() {
            "game" => ProcessCategory::Game,
            "launcher" => ProcessCategory::Launcher,
            "browser" => ProcessCategory::Browser,
            "voice" => ProcessCategory::Voice,
            "system" | "security" | "anticheat" => ProcessCategory::System,
            _ => ProcessCategory::Background,
        };
    }
    if session_id == 0 {
        return ProcessCategory::System;
    }
    match path {
        Some(p) if p.to_ascii_lowercase().starts_with(r"c:\windows\") => ProcessCategory::System,
        Some(_) => ProcessCategory::Background,
        None => ProcessCategory::Unknown,
    }
}

pub fn safe_to_close(exe: &str, category: ProcessCategory) -> SafeToClose {
    if is_protected(exe) {
        return SafeToClose::No;
    }
    if let Some(k) = lookup(exe) {
        return match k.safe.as_str() {
            "yes" => SafeToClose::Yes,
            "no" => SafeToClose::No,
            _ => SafeToClose::Caution,
        };
    }
    match category {
        ProcessCategory::System => SafeToClose::No,
        _ => SafeToClose::Caution,
    }
}

/// "Resource hog": a background app using a lot of CPU, memory or I/O.
pub fn is_hog(category: ProcessCategory, cpu: f32, memory_mb: f32, io_kbs: f32) -> bool {
    !matches!(category, ProcessCategory::Game | ProcessCategory::System) && (cpu >= 5.0 || memory_mb >= 1500.0 || io_kbs >= 5000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knowledge_file_parses_and_is_consistent() {
        let k = knowledge();
        assert!(k.len() > 80, "knowledge file should load ({} entries)", k.len());
        for (exe, e) in k {
            assert_eq!(exe, &exe.to_ascii_lowercase(), "keys must be lower-case");
            assert!(
                [
                    "system",
                    "security",
                    "game",
                    "launcher",
                    "browser",
                    "voice",
                    "streaming",
                    "peripheral",
                    "audio",
                    "accessibility",
                    "anticheat",
                    "updater",
                    "background"
                ]
                .contains(&e.category.as_str()),
                "{exe}"
            );
            assert!(["yes", "caution", "no"].contains(&e.safe.as_str()), "{exe}");
            // Anything protected must never be advertised as safe to close.
            if is_protected(exe) {
                assert_ne!(e.safe, "yes", "{exe} is protected but marked safe");
            }
        }
    }

    #[test]
    fn protected_processes() {
        for p in [
            "lsass.exe",
            "CSRSS.EXE",
            "svchost.exe",
            "audiodg.exe",
            "vgc.exe",
            "EasyAntiCheat_EOS.exe",
            "BEService_x64.exe",
            "otx-core.exe",
            "SomeGameAntiCheat.exe",
        ] {
            assert!(is_protected(p), "{p}");
        }
        // v0.3.0 (3.3): voice chat such as Discord is now on the never-touch list.
        assert!(is_protected("Discord.exe"));
        for p in ["chrome.exe", "steam.exe", "notepad.exe", "cs2.exe"] {
            assert!(!is_protected(p), "{p}");
        }
    }

    #[test]
    fn categories_and_safety() {
        assert_eq!(category_of("Chrome.exe", 1, None), ProcessCategory::Browser);
        assert_eq!(category_of("cs2.exe", 1, None), ProcessCategory::Game);
        assert_eq!(category_of("mystery.exe", 0, None), ProcessCategory::System);
        assert_eq!(
            category_of("tool.exe", 1, Some(r"C:\Windows\System32\tool.exe")),
            ProcessCategory::System
        );
        assert_eq!(category_of("tool.exe", 1, Some(r"C:\Apps\tool.exe")), ProcessCategory::Background);
        assert_eq!(category_of("tool.exe", 1, None), ProcessCategory::Unknown);
        assert_eq!(safe_to_close("lsass.exe", ProcessCategory::System), SafeToClose::No);
        assert_eq!(safe_to_close("spotify.exe", ProcessCategory::Background), SafeToClose::Yes);
        assert!(is_hog(ProcessCategory::Browser, 6.0, 100.0, 0.0));
        assert!(!is_hog(ProcessCategory::Game, 60.0, 9000.0, 0.0));
    }
}
