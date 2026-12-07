//! The per-user DirectX graphics preferences string (Settings → Display → Graphics → Default
//! graphics settings). Windows keeps every option in one REG_SZ, `Key=Value;Key=Value;`, so a
//! tweak changes one entry and keeps the others and their order (Appendix A).

pub const KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
pub const VALUE: &str = "DirectXUserGlobalSettings";
/// "Optimizations for windowed games" (Windows 11).
pub const SWAP_EFFECT_UPGRADE: &str = "SwapEffectUpgradeEnable";

/// Entry names and values are plain words or numbers; anything else is refused, so journal data
/// can never inject extra entries.
pub fn valid_part(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

pub fn get(s: &str, entry: &str) -> Option<String> {
    s.split(';').find_map(|e| {
        let (k, v) = e.split_once('=')?;
        k.trim().eq_ignore_ascii_case(entry).then(|| v.trim().to_string())
    })
}

/// Sets one entry (`None` removes it) and keeps every other entry and their order.
pub fn set(s: &str, entry: &str, value: Option<&str>) -> String {
    let mut found = false;
    let mut parts: Vec<String> = Vec::new();
    for e in s.split(';').filter(|e| !e.trim().is_empty()) {
        match e.split_once('=') {
            Some((k, _)) if k.trim().eq_ignore_ascii_case(entry) => {
                found = true;
                if let Some(v) = value {
                    parts.push(format!("{entry}={v}"));
                }
            }
            _ => parts.push(e.to_string()),
        }
    }
    if !found {
        if let Some(v) = value {
            parts.push(format!("{entry}={v}"));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("{};", parts.join(";"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_one_entry_keeping_the_rest() {
        assert_eq!(
            get("SwapEffectUpgradeEnable=1;VRROptimizeEnable=0;", SWAP_EFFECT_UPGRADE).as_deref(),
            Some("1")
        );
        assert_eq!(get("VRROptimizeEnable=0;", SWAP_EFFECT_UPGRADE), None);
        assert_eq!(set("", SWAP_EFFECT_UPGRADE, Some("1")), "SwapEffectUpgradeEnable=1;");
        assert_eq!(
            set("VRROptimizeEnable=0;AutoHDREnable=1;", SWAP_EFFECT_UPGRADE, Some("1")),
            "VRROptimizeEnable=0;AutoHDREnable=1;SwapEffectUpgradeEnable=1;"
        );
        assert_eq!(
            set("SwapEffectUpgradeEnable=0;VRROptimizeEnable=1;", SWAP_EFFECT_UPGRADE, Some("1")),
            "SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;"
        );
        assert_eq!(
            set("SwapEffectUpgradeEnable=1;VRROptimizeEnable=1;", SWAP_EFFECT_UPGRADE, None),
            "VRROptimizeEnable=1;"
        );
        assert_eq!(set("SwapEffectUpgradeEnable=1;", SWAP_EFFECT_UPGRADE, None), "");
    }

    #[test]
    fn refuses_values_that_could_add_entries() {
        assert!(valid_part("SwapEffectUpgradeEnable") && valid_part("1"));
        assert!(!valid_part("1;AutoHDREnable=1") && !valid_part("") && !valid_part("a=b"));
    }
}
