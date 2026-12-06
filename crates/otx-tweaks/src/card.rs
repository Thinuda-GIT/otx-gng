//! Tweak Cards (MASTER_PROMPT Part 5.1): the single source of truth for what each tweak is,
//! why it exists, what it changes, its risks and how success is measured. The operations
//! themselves stay in `manifests.json`; a card and its manifest share the same `id`.
//!
//! Life cycle of a switchable tweak, all through the `Sys` trait (real or fake):
//! `detect` → `plan` (dry run, exact changes) → `apply` → `verify` → `revert`.
//!
//! `docs/TWEAKS.md` is generated from the cards (`render_markdown`); a test fails when it is
//! out of date. Regenerate with `OTX_BLESS=1 cargo test -p otx-tweaks`.

use crate::engine::{self, Applied, State, Status, Sys};
use crate::model::{Manifest, Prev};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    System,
    Input,
    Network,
    Power,
    Game,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Safe,
    Moderate,
    Advanced,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Evidence {
    Documented,
    Community,
    Experimental,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MetricKind {
    Fps,
    Latency,
    Input,
    Storage,
    Network,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardScope {
    Session,
    Persistent,
    Repair,
    UserChoice,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Restart {
    None,
    Game,
    App,
    Reboot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AppliedFrom {
    /// Switched on PC Boost.
    PcBoost,
    /// Set per game in the Library.
    GameProfile,
    /// Part of a Game Mode session.
    GameSession,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CardStatus {
    Works,
    Experimental,
    NotAvailable,
    HeldBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mechanism {
    pub summary: String,
    /// Exact keys, values or APIs.
    pub changes: Vec<String>,
    pub docs_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SuccessMetric {
    pub kind: MetricKind,
    pub measure: String,
    pub test_plan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TweakCard {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: Category,
    /// Lucide icon name, resolved by the UI.
    pub icon: String,
    pub problem: String,
    pub mechanism: Mechanism,
    pub helps_when: Vec<String>,
    pub does_not_help_when: Vec<String>,
    pub risk: Risk,
    pub side_effects: Vec<String>,
    pub evidence: Evidence,
    pub sources: Vec<String>,
    pub success_metric: SuccessMetric,
    pub scope: CardScope,
    pub restart: Restart,
    pub preconditions: Vec<String>,
    pub applies_to: Vec<String>,
    pub applied_from: AppliedFrom,
    pub status: CardStatus,
    pub status_reason: Option<String>,
    pub in_high_performance: bool,
    #[serde(default)]
    pub note: Option<String>,
}

pub fn cards() -> Vec<TweakCard> {
    serde_json::from_str(include_str!("../data/cards.json")).expect("embedded cards are valid (checked by tests)")
}

pub fn card(id: &str) -> Option<TweakCard> {
    cards().into_iter().find(|c| c.id == id)
}

impl TweakCard {
    /// Every Part 5.1 field is filled in.
    pub fn complete(&self) -> Result<(), String> {
        let empty = |s: &str| s.trim().is_empty();
        let checks = [
            ("name", empty(&self.name)),
            ("description", empty(&self.description)),
            ("problem", empty(&self.problem)),
            ("mechanism.summary", empty(&self.mechanism.summary)),
            ("mechanism.changes", self.mechanism.changes.is_empty()),
            ("mechanism.docsUrl", !self.mechanism.docs_url.starts_with("https://")),
            ("helpsWhen", self.helps_when.is_empty()),
            ("doesNotHelpWhen", self.does_not_help_when.is_empty()),
            ("sideEffects", self.side_effects.is_empty()),
            (
                "sources",
                self.sources.is_empty() || self.sources.iter().any(|s| !s.starts_with("https://")),
            ),
            ("successMetric.measure", empty(&self.success_metric.measure)),
            ("successMetric.testPlan", empty(&self.success_metric.test_plan)),
            ("preconditions", self.preconditions.is_empty()),
            ("appliesTo", self.applies_to.is_empty()),
        ];
        match checks.iter().find(|(_, bad)| *bad) {
            Some((field, _)) => Err(format!("{}: {field} is missing", self.id)),
            None => Ok(()),
        }
    }

    /// Part 5.2 gate: shown as a switch on PC Boost only when the card is complete, works or is
    /// experimental, and is applied from PC Boost. Everything else is greyed with its reason.
    pub fn switchable(&self) -> bool {
        self.complete().is_ok()
            && matches!(self.status, CardStatus::Works | CardStatus::Experimental)
            && self.applied_from == AppliedFrom::PcBoost
    }

    /// Why the card is not switchable here (shown greyed).
    pub fn greyed_reason(&self) -> Option<String> {
        if self.switchable() {
            return None;
        }
        Some(
            self.status_reason
                .clone()
                .unwrap_or_else(|| "Held back: this card is incomplete.".into()),
        )
    }
}

// ----- Life cycle over the Sys trait -----------------------------------------------------------

/// What is true on this system right now.
pub fn detect(m: &Manifest, sys: &dyn Sys) -> Status {
    engine::check(m, sys)
}

/// The exact changes `apply` would make, and the snapshot to undo them. Changes nothing.
pub fn plan(m: &Manifest, sys: &dyn Sys) -> Result<Applied, String> {
    engine::apply(m, sys, true)
}

pub fn apply(m: &Manifest, sys: &dyn Sys) -> Result<Applied, String> {
    engine::apply(m, sys, false)
}

/// After `apply`: every operation reads back as applied.
pub fn verify(m: &Manifest, sys: &dyn Sys) -> Result<(), String> {
    match engine::check(m, sys).state {
        State::Applied => Ok(()),
        other => Err(format!("{}: expected Applied after apply, found {other:?}", m.id)),
    }
}

pub fn revert(sys: &dyn Sys, prev: &[Prev]) -> Result<(), String> {
    engine::revert(sys, prev)
}

// ----- docs/TWEAKS.md ----------------------------------------------------------------------------

fn label<T: Serialize>(v: T) -> String {
    let raw = serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    // The labels users see (MASTER_PROMPT 3.6).
    let shown = match raw.as_str() {
        "works" => "Works",
        "experimental" => "Experimental",
        "notAvailable" => "Not available",
        "heldBack" => "Held back",
        "safe" => "Safe",
        "moderate" => "Moderate",
        "advanced" => "Advanced",
        "documented" => "Documented",
        "community" => "Community-reported",
        "none" => "None",
        "game" => "Game",
        "app" => "App",
        "reboot" => "Reboot",
        "pcBoost" => "PC Boost",
        "gameProfile" => "Game profile",
        "gameSession" => "Game session",
        "session" => "Session",
        "persistent" => "Persistent",
        "repair" => "Repair",
        "user_choice" => "User choice",
        "fps" => "FPS and smoothness",
        "latency" => "Latency",
        "input" => "Input",
        "storage" => "Storage",
        "network" => "Network",
        "system" => "System",
        "power" => "Power",
        _ => raw.as_str(),
    };
    shown.to_string()
}

pub fn render_markdown(cards: &[TweakCard]) -> String {
    let mut s = String::from(
        "# OTX.GNG tweaks\n\n\
         Generated from `crates/otx-tweaks/data/cards.json` — do not edit by hand. \
         Regenerate with `OTX_BLESS=1 cargo test -p otx-tweaks`.\n\n\
         OTX.GNG never promises FPS gains. Each tweak explains what it changes and how to test it on your PC \
         with Benchmark Lab; results are labelled *Helped on this PC*, *No measurable difference on this PC* or \
         *Worse on this PC*.\n\n\
         | Tweak | Category | Risk | Evidence | Status | Restart |\n|---|---|---|---|---|---|\n",
    );
    for c in cards {
        s += &format!(
            "| [{}](#{}) | {} | {} | {} | {} | {} |\n",
            c.name,
            c.id,
            label(c.category),
            label(c.risk),
            label(c.evidence),
            label(c.status),
            label(c.restart)
        );
    }
    for c in cards {
        s += &format!("\n## {} <a id=\"{}\"></a>\n\n{}\n\n", c.name, c.id, c.description);
        s += &format!("- **Problem it solves:** {}\n", c.problem);
        s += &format!(
            "- **Mechanism:** {} ([documentation]({}))\n",
            c.mechanism.summary, c.mechanism.docs_url
        );
        for ch in &c.mechanism.changes {
            s += &format!("  - `{ch}`\n");
        }
        s += &format!("- **Helps when:** {}\n", c.helps_when.join("; "));
        s += &format!("- **Does not help when:** {}\n", c.does_not_help_when.join("; "));
        s += &format!("- **Risk:** {} — side effects: {}\n", label(c.risk), c.side_effects.join("; "));
        s += &format!("- **Evidence:** {} — sources: {}\n", label(c.evidence), c.sources.join(", "));
        s += &format!(
            "- **Success metric:** {} — {}. Test plan: {}\n",
            label(c.success_metric.kind),
            c.success_metric.measure,
            c.success_metric.test_plan
        );
        s += &format!(
            "- **Scope:** {} · **Restart:** {} · **Applied from:** {}\n",
            label(c.scope),
            label(c.restart),
            label(c.applied_from)
        );
        s += &format!("- **Preconditions:** {}\n", c.preconditions.join("; "));
        s += &format!("- **Status:** {}", label(c.status));
        if let Some(r) = &c.status_reason {
            s += &format!(" — {r}");
        }
        s += "\n";
        if let Some(n) = &c.note {
            s += &format!("- **Note:** {n}\n");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeSys;
    use crate::model::{manifests, Scope};

    #[test]
    fn every_manifest_has_one_complete_card_and_they_agree() {
        let cards = cards();
        let ms = manifests();
        assert_eq!(cards.len(), ms.len());
        for m in &ms {
            let c = cards
                .iter()
                .find(|c| c.id == m.id)
                .unwrap_or_else(|| panic!("no card for {}", m.id));
            c.complete().unwrap();
            assert_eq!(c.restart == Restart::Reboot, m.requires_reboot, "{}: restart", m.id);
            assert_eq!(c.in_high_performance, m.in_high_performance, "{}: high performance", m.id);
            // The PC Boost switch exists exactly when the engine can run it.
            assert_eq!(c.switchable(), m.unsupported.is_none(), "{}: switchable vs manifest", m.id);
            if !c.switchable() {
                assert!(c.status_reason.is_some(), "{}: greyed card needs a reason", m.id);
                assert_eq!(c.greyed_reason().as_deref(), m.unsupported.as_deref(), "{}: reason", m.id);
            } else {
                assert!(!m.ops.is_empty(), "{}: switchable card without operations", m.id);
            }
        }
        let mut ids: Vec<_> = cards.iter().map(|c| c.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), cards.len(), "duplicate card ids");
    }

    #[test]
    fn no_card_promises_fps_gains() {
        let text = serde_json::to_string(&cards()).unwrap().to_lowercase();
        for banned in ["+%", "% fps", "fps boost", "more fps", "guaranteed", "boost fps"] {
            assert!(!text.contains(banned), "cards must not promise gains: {banned}");
        }
    }

    fn snapshot(sys: &FakeSys) -> String {
        let mut reg: Vec<_> = sys.reg.borrow().iter().map(|(k, v)| format!("{k:?}={v:?}")).collect();
        reg.sort();
        let mut svc: Vec<_> = sys.services.borrow().iter().map(|(k, v)| format!("{k}={v:?}")).collect();
        svc.sort();
        // A power setting always has a value on Windows; 10 is the fake's built-in default, so an
        // explicit 10 and "not stored" are the same state.
        let mut pow: Vec<_> = sys
            .power
            .borrow()
            .iter()
            .filter(|(_, v)| **v != 10)
            .map(|(k, v)| format!("{k:?}={v}"))
            .collect();
        pow.sort();
        let mut spi: Vec<_> = sys.spi.borrow().iter().map(|(k, v)| format!("{k:?}={v:?}")).collect();
        spi.sort();
        format!("{reg:?}|{svc:?}|{pow:?}|{spi:?}|{}", sys.scheme.borrow())
    }

    /// Part 5.2: detect → plan → apply → verify → revert restores the EXACT previous state
    /// (every registry value, service, power setting and SPI value), including values that did
    /// not exist before, for every switchable card — from both a fresh and a pre-set system.
    #[test]
    fn gate_apply_verify_revert_restores_exact_state() {
        for c in cards().into_iter().filter(TweakCard::switchable) {
            let m = crate::find(&c.id).unwrap();
            for preset in [false, true] {
                let sys = FakeSys::new(m.scope);
                if preset {
                    // Existing non-default values must come back exactly, not as Windows defaults.
                    for op in &m.ops {
                        if let crate::model::Op::Reg { root, key, name, .. } = op {
                            let key = sys.resolve(key).unwrap_or_else(|_| key.clone());
                            sys.reg_set(*root, &key, name, &crate::model::RegValue::Dword(7)).unwrap();
                        }
                    }
                }
                let before = snapshot(&sys);
                assert_ne!(detect(&m, &sys).state, State::Applied, "{}", c.id);
                let p = plan(&m, &sys).unwrap();
                assert_eq!(snapshot(&sys), before, "{}: plan changed the system", c.id);
                let a = apply(&m, &sys).unwrap();
                assert_eq!(a.changes, p.changes, "{}: plan and apply disagree", c.id);
                verify(&m, &sys).unwrap();
                revert(&sys, &a.prev).unwrap();
                assert_eq!(snapshot(&sys), before, "{}: revert is not exact (preset={preset})", c.id);
            }
        }
    }

    #[test]
    fn scope_of_switchable_cards_matches_where_they_run() {
        for c in cards().into_iter().filter(TweakCard::switchable) {
            let m = crate::find(&c.id).unwrap();
            assert!(matches!(m.scope, Scope::Machine | Scope::User));
            assert_eq!(c.scope, CardScope::Persistent, "{}: PC Boost tweaks are persistent", c.id);
        }
    }

    #[test]
    fn tweaks_md_is_up_to_date() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/TWEAKS.md");
        let want = render_markdown(&cards());
        if std::env::var("OTX_BLESS").is_ok() {
            std::fs::write(&path, &want).unwrap();
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert!(
            have == want,
            "docs/TWEAKS.md is out of date: run OTX_BLESS=1 cargo test -p otx-tweaks"
        );
    }
}
