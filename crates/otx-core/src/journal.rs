//! Change journal (v2) and watchdog.
//!
//! Every privileged change is written here BEFORE it is applied (write-ahead), together with
//! the exact operation that undoes it, including "the value did not exist".
//!
//! Each entry has a scope:
//! * `session` — reverted when the session ends, at sign-out or shutdown, and by `recover()`
//!   whenever the Core starts (crash, forced close, reboot, Fast Startup);
//! * `persistent` — a tweak that stays until the user reverts it; reverted by "Revert
//!   everything" and by the uninstaller;
//! * `repair` and `user_choice` — kept by default; "Revert everything" and the uninstaller
//!   revert them only when the user ticks them.
//!
//! File format (schema 2): `{"schema":2,"checksum":"<sha256 of entries>","entries":[...]}`.
//! The v0.2.0 format (a bare JSON array with `temporary: bool`) is migrated on open, and the
//! original is kept as `journal.v1.json`.
//!
//! Writes are atomic: write a temp file, flush it to disk, keep the previous good journal as
//! `journal.prev.json`, then rename. A crash at any point leaves either the old or the new
//! journal, never a half-written one (proved by the fault-injection tests below).

use otx_protocol::{PriorityLevel, ProcessRef};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 2;

/// How to undo one change. Each variant is executed by exactly one reviewed function in the Core.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum RevertOp {
    /// No system state to restore. Used by tests and by the watchdog self-check.
    Marker { note: String },
    /// Restore a process priority class (the process may have exited since).
    ProcessPriority { target: ProcessRef, level: PriorityLevel },
    /// Restore a process power-throttling (efficiency mode) state.
    ProcessEfficiency { target: ProcessRef, control: u32, state: u32 },
    /// Restore memory priorities of a batch of processes (RAM Cleaner).
    MemoryPriority { targets: Vec<(ProcessRef, u32)> },
    /// Restore a tweak from its snapshot.
    Tweak { id: String, prev: Vec<otx_tweaks::Prev> },
    /// Restore the adapter's previous DNS servers ("" = automatic).
    Dns { adapter: String, v4: String, v6: String },
    /// Remove a Windows Firewall rule OTX.GNG added.
    FirewallRule { name: String },
    /// Remove a QoS throttle policy OTX.GNG added.
    QosPolicy { exe: String },
    /// Restore an interface metric (Multi Internet).
    InterfaceMetric { luid: String, automatic: bool, metric: u32 },
    /// Restore the Windows 11 power mode for AC or battery (Boost step 7).
    PowerMode { ac: bool, guid: String },
    /// Restore the TCP receive-window auto-tuning level (PC Checkup repair).
    TcpAutotuning { level: String },
    /// Restore `useplatformclock` in the current boot entry (None = delete it again).
    BcdPlatformClock { value: Option<String> },
    /// Restore a machine startup item's StartupApproved flag (None = delete the flag).
    StartupApproved {
        location: otx_startup::StartupLocation,
        name: String,
        value: Option<Vec<u8>>,
    },
    /// Re-enable or disable a third-party sign-in task.
    StartupTask { path: String, enabled: bool },
    /// Restore a third-party service's delayed-start setting.
    ServiceDelayed { name: String, delayed: bool },
    /// A curated service paused for a session: start (or stop) it again.
    ServiceRunning { name: String, running: bool },
    /// Wi-Fi game mode: write a saved WLAN interface setting back ("backgroundScan" or
    /// "mediaStreaming") and let go of the session's WLAN handle.
    WlanSetting { interface: String, setting: String, value: bool },
}

/// The change class of a journal entry (see the module docs).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeScope {
    Session,
    Persistent,
    Repair,
    UserChoice,
}

impl ChangeScope {
    /// Reverted by "Revert everything" and by uninstall without asking.
    pub fn reverted_by_default(self) -> bool {
        matches!(self, ChangeScope::Session | ChangeScope::Persistent)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub created_unix: u64,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    pub scope: ChangeScope,
    pub revert: RevertOp,
}

impl Entry {
    pub fn is_session(&self) -> bool {
        self.scope == ChangeScope::Session
    }
}

/// v0.2.0 entry layout, read only for migration.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryV1 {
    id: String,
    created_unix: u64,
    title: String,
    #[serde(default)]
    detail: String,
    temporary: bool,
    revert: RevertOp,
}

impl From<EntryV1> for Entry {
    fn from(e: EntryV1) -> Self {
        Entry {
            id: e.id,
            created_unix: e.created_unix,
            title: e.title,
            detail: e.detail,
            scope: if e.temporary {
                ChangeScope::Session
            } else {
                ChangeScope::Persistent
            },
            revert: e.revert,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV2 {
    schema: u32,
    checksum: String,
    entries: Vec<Entry>,
}

fn checksum(entries: &[Entry]) -> std::io::Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(entries)?)))
}

pub trait Reverter {
    /// Undo one change. Errors are logged and the entry is kept so it can be retried.
    fn revert(&self, op: &RevertOp) -> Result<(), String>;
    /// A dry-run reverter changes nothing, so the journal must keep every entry.
    fn dry_run(&self) -> bool {
        false
    }
}

/// Reverter on the real Windows platform (start-up recovery and `otx-core revert-all`, where
/// no `CoreState` exists yet). Everything else uses `CoreState::reverter()`.
pub struct SystemReverter {
    pub dry_run: bool,
}

impl Reverter for SystemReverter {
    fn revert(&self, op: &RevertOp) -> Result<(), String> {
        crate::platform::PlatformReverter {
            platform: &crate::platform::Windows,
            dry_run: self.dry_run,
        }
        .revert(op)
    }
    fn dry_run(&self) -> bool {
        self.dry_run
    }
}

pub struct Journal {
    path: PathBuf,
    entries: Vec<Entry>,
}

enum Parsed {
    V2(Vec<Entry>),
    V1(Vec<Entry>),
}

fn parse(bytes: &[u8]) -> Result<Parsed, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if v.is_array() {
        let old: Vec<EntryV1> = serde_json::from_value(v).map_err(|e| e.to_string())?;
        return Ok(Parsed::V1(old.into_iter().map(Entry::from).collect()));
    }
    let schema = v.get("schema").and_then(|s| s.as_u64()).unwrap_or(0);
    if schema != SCHEMA as u64 {
        return Err(format!("unsupported journal schema {schema}"));
    }
    let f: FileV2 = serde_json::from_value(v).map_err(|e| e.to_string())?;
    if checksum(&f.entries).map_err(|e| e.to_string())? != f.checksum {
        return Err("checksum mismatch".into());
    }
    Ok(Parsed::V2(f.entries))
}

impl Journal {
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        let path = dir.join("journal.json");
        let prev = dir.join("journal.prev.json");
        let read = |p: &Path| match std::fs::read(p) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        };
        let mut j = Self { path, entries: Vec::new() };
        let Some(bytes) = read(&j.path)? else {
            // A crash between moving the old journal aside and the rename leaves only the backup.
            if let Some(b) = read(&prev)? {
                if let Ok(Parsed::V2(e)) = parse(&b) {
                    tracing::warn!("journal missing; restored from journal.prev.json");
                    j.entries = e;
                    j.save()?;
                }
            }
            return Ok(j);
        };
        match parse(&bytes) {
            Ok(Parsed::V2(e)) => j.entries = e,
            Ok(Parsed::V1(e)) => {
                tracing::info!(entries = e.len(), "migrating the v0.2.0 journal to schema 2");
                std::fs::write(dir.join("journal.v1.json"), &bytes)?;
                j.entries = e;
                j.save()?;
            }
            Err(err) if err.starts_with("unsupported journal schema") => {
                // Written by a newer Core (downgrade). Never overwrite it: undo data would be lost.
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, err));
            }
            Err(err) => {
                // A corrupt journal is kept aside for diagnosis, never silently discarded.
                tracing::error!(error = %err, "journal is corrupt; moving it aside and trying the backup");
                let _ = std::fs::rename(&j.path, dir.join("journal.corrupt.json"));
                if let Some(Ok(Parsed::V2(e))) = read(&prev)?.map(|b| parse(&b)) {
                    j.entries = e;
                }
                j.save()?;
            }
        }
        Ok(j)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Write-ahead: record the change and persist BEFORE applying it. On a failed write the
    /// entry is not kept, so the caller must not apply the change.
    pub fn record(&mut self, e: Entry) -> std::io::Result<()> {
        self.entries.push(e);
        if let Err(err) = self.save() {
            self.entries.pop();
            return Err(err);
        }
        Ok(())
    }

    /// Remove an entry (when its apply step failed, or after a successful single revert).
    pub fn forget(&mut self, id: &str) -> std::io::Result<()> {
        self.entries.retain(|e| e.id != id);
        self.save()
    }

    /// Reverts entries matching `filter`. Successful reverts are removed; failures stay.
    /// The journal is saved after every revert so a crash mid-way never re-applies an undo.
    /// Returns (reverted, failed).
    pub fn revert_where(&mut self, r: &dyn Reverter, filter: impl Fn(&Entry) -> bool) -> std::io::Result<(u32, u32)> {
        let (mut ok, mut failed) = (0u32, 0u32);
        if r.dry_run() {
            // Nothing is undone in dry run, so nothing may leave the journal (review finding).
            let n = self.entries.iter().filter(|e| filter(e)).count() as u32;
            tracing::info!(entries = n, "dry run: would revert; journal unchanged");
            return Ok((n, 0));
        }
        // Newest first: undo in reverse order of application.
        let mut i = self.entries.len();
        while i > 0 {
            i -= 1;
            if !filter(&self.entries[i]) {
                continue;
            }
            match r.revert(&self.entries[i].revert) {
                Ok(()) => {
                    ok += 1;
                    self.entries.remove(i);
                    self.save()?;
                }
                Err(err) => {
                    tracing::error!(id = %self.entries[i].id, error = %err, "revert failed; keeping entry");
                    failed += 1;
                }
            }
        }
        Ok((ok, failed))
    }

    /// Watchdog: on startup (and on resume or sign-out with no active session), undo session
    /// changes left behind by a crash, a reboot or Fast Startup.
    pub fn recover(&mut self, r: &dyn Reverter) -> std::io::Result<u32> {
        let (ok, _) = self.revert_where(r, |e| e.is_session())?;
        Ok(ok)
    }

    /// Sign-out and resume: drops session-scope process changes whose processes have all exited
    /// (there is nothing left to undo). Everything else stays. Returns how many were dropped.
    pub fn prune_exited(&mut self, alive: &dyn Fn(&ProcessRef) -> bool) -> std::io::Result<u32> {
        let before = self.entries.len();
        let kept: Vec<Entry> = self
            .entries
            .iter()
            .filter(|e| {
                let targets: Vec<&ProcessRef> = match &e.revert {
                    RevertOp::ProcessPriority { target, .. } | RevertOp::ProcessEfficiency { target, .. } => vec![target],
                    RevertOp::MemoryPriority { targets } => targets.iter().map(|(t, _)| t).collect(),
                    _ => return true,
                };
                !e.is_session() || targets.iter().any(|t| alive(t))
            })
            .cloned()
            .collect();
        let dropped = (before - kept.len()) as u32;
        if dropped > 0 {
            let old = std::mem::replace(&mut self.entries, kept);
            if let Err(e) = self.save() {
                self.entries = old;
                return Err(e);
            }
        }
        Ok(dropped)
    }

    fn save(&self) -> std::io::Result<()> {
        let file = FileV2 {
            schema: SCHEMA,
            checksum: checksum(&self.entries)?,
            entries: self.entries.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&file)?;
        let tmp = self.path.with_extension("json.tmp");
        fault::point("create")?;
        let mut f = std::fs::File::create(&tmp)?;
        fault::partial_write(&mut f, &bytes)?;
        f.sync_all()?;
        drop(f);
        fault::point("synced")?;
        if self.path.exists() {
            std::fs::copy(&self.path, self.path.with_file_name("journal.prev.json"))?;
        }
        fault::point("backed-up")?;
        std::fs::rename(&tmp, &self.path)?;
        fault::point("renamed")?;
        Ok(())
    }
}

/// Fault injection for the crash tests. In normal builds every call is a no-op.
mod fault {
    #[cfg(test)]
    thread_local! {
        /// Number of fault points to pass before failing; `None` = never fail.
        pub static COUNTDOWN: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    }

    #[cfg(test)]
    fn hit() -> bool {
        COUNTDOWN.with(|c| match c.get() {
            Some(0) => true,
            Some(n) => {
                c.set(Some(n - 1));
                false
            }
            None => false,
        })
    }

    pub fn point(_name: &str) -> std::io::Result<()> {
        #[cfg(test)]
        if hit() {
            return Err(std::io::Error::other(format!("injected crash at {_name}")));
        }
        Ok(())
    }

    /// Writes `bytes`; under fault injection it may stop half-way, like a power cut.
    pub fn partial_write(f: &mut std::fs::File, bytes: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        #[cfg(test)]
        if hit() {
            f.write_all(&bytes[..bytes.len() / 2])?;
            return Err(std::io::Error::other("injected crash mid-write"));
        }
        f.write_all(bytes)?;
        f.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng, SeedableRng};
    use std::cell::RefCell;
    use std::collections::HashMap;

    struct Rec(RefCell<Vec<String>>, bool);
    impl Reverter for Rec {
        fn revert(&self, op: &RevertOp) -> Result<(), String> {
            let RevertOp::Marker { note } = op else { return Ok(()) };
            self.0.borrow_mut().push(note.clone());
            if self.1 && note == "fail" {
                Err("boom".into())
            } else {
                Ok(())
            }
        }
    }

    fn entry(id: &str, scope: ChangeScope) -> Entry {
        Entry {
            id: id.into(),
            created_unix: 0,
            title: id.into(),
            detail: String::new(),
            scope,
            revert: RevertOp::Marker { note: id.into() },
        }
    }

    #[test]
    fn journal_persists_and_recovers_only_session_changes_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut j = Journal::open(dir.path()).unwrap();
            j.record(entry("a", ChangeScope::Session)).unwrap();
            j.record(entry("b", ChangeScope::Persistent)).unwrap();
            j.record(entry("c", ChangeScope::Session)).unwrap();
            j.record(entry("d", ChangeScope::Repair)).unwrap();
        }
        let mut j = Journal::open(dir.path()).unwrap();
        assert_eq!(j.entries().len(), 4);
        let r = Rec(RefCell::new(vec![]), false);
        assert_eq!(j.recover(&r).unwrap(), 2);
        assert_eq!(*r.0.borrow(), vec!["c".to_string(), "a".to_string()]);
        assert_eq!(j.entries().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["b", "d"]);
        assert_eq!(Journal::open(dir.path()).unwrap().entries().len(), 2);
    }

    #[test]
    fn failed_reverts_are_kept_for_retry() {
        let dir = tempfile::tempdir().unwrap();
        let mut j = Journal::open(dir.path()).unwrap();
        j.record(entry("ok", ChangeScope::Session)).unwrap();
        j.record(entry("fail", ChangeScope::Session)).unwrap();
        let (ok, failed) = j.revert_where(&Rec(RefCell::new(vec![]), true), |_| true).unwrap();
        assert_eq!((ok, failed), (1, 1));
        assert_eq!(j.entries()[0].id, "fail");
    }

    #[test]
    fn corrupt_journal_is_moved_aside_and_the_backup_is_used() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut j = Journal::open(dir.path()).unwrap();
            j.record(entry("a", ChangeScope::Persistent)).unwrap();
            j.record(entry("b", ChangeScope::Persistent)).unwrap(); // prev now holds [a]
        }
        std::fs::write(dir.path().join("journal.json"), b"{not json").unwrap();
        let j = Journal::open(dir.path()).unwrap();
        assert!(dir.path().join("journal.corrupt.json").exists());
        assert_eq!(j.entries().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
    }

    #[test]
    fn tampered_checksum_is_treated_as_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut j = Journal::open(dir.path()).unwrap();
            j.record(entry("a", ChangeScope::Persistent)).unwrap();
        }
        let p = dir.path().join("journal.json");
        let s = std::fs::read_to_string(&p).unwrap().replace("\"title\": \"a\"", "\"title\": \"x\"");
        std::fs::write(&p, s).unwrap();
        Journal::open(dir.path()).unwrap();
        assert!(dir.path().join("journal.corrupt.json").exists());
    }

    #[test]
    fn a_newer_schema_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("journal.json");
        std::fs::write(&p, br#"{"schema":3,"checksum":"","entries":[]}"#).unwrap();
        assert!(Journal::open(dir.path()).is_err());
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"schema\":3"));
    }

    /// A journal exactly as v0.2.0 wrote it, with every RevertOp variant it could contain.
    const V1_JOURNAL: &str = r#"[
      {"id":"a1","createdUnix":1765000000,"title":"game.exe: priority High","detail":"was Normal (PID 10)","temporary":true,
       "revert":{"op":"processPriority","target":{"pid":10,"createTime":"5"},"level":"normal"}},
      {"id":"a2","createdUnix":1765000001,"title":"Disable mouse acceleration","detail":"","temporary":false,
       "revert":{"op":"tweak","id":"mouse-accel","prev":[{"kind":"reg","root":"hkcu","key":"Control Panel\\Mouse","name":"MouseSpeed","value":{"type":"sz","data":"1"}},
                                                         {"kind":"reg","root":"hkcu","key":"Control Panel\\Mouse","name":"X","value":null}]}},
      {"id":"a3","createdUnix":1765000002,"title":"DNS set to 1.1.1.1","temporary":false,
       "revert":{"op":"dns","adapter":"{GUID}","v4":"","v6":""}},
      {"id":"a4","createdUnix":1765000003,"title":"Block x","detail":"","temporary":true,"revert":{"op":"firewallRule","name":"OTX.GNG x"}}
    ]"#;

    #[test]
    fn v1_journal_migrates_and_every_change_stays_revertable() {
        let dir = tempfile::tempdir().unwrap();
        let v1: serde_json::Value = serde_json::from_str(V1_JOURNAL).unwrap();
        std::fs::write(dir.path().join("journal.json"), serde_json::to_vec(&v1).unwrap()).unwrap();
        let j = match Journal::open(dir.path()) {
            Ok(j) => j,
            Err(e) => panic!("migration failed: {e}"),
        };
        assert!(dir.path().join("journal.v1.json").exists());
        let scopes: Vec<_> = j.entries().iter().map(|e| (e.id.as_str(), e.scope)).collect();
        assert_eq!(
            scopes,
            vec![
                ("a1", ChangeScope::Session),
                ("a2", ChangeScope::Persistent),
                ("a3", ChangeScope::Persistent),
                ("a4", ChangeScope::Session)
            ]
        );
        // Undo data survived unchanged.
        assert!(matches!(&j.entries()[1].revert, RevertOp::Tweak { id, prev } if id == "mouse-accel" && prev.len() == 2));
        // Reopen: now schema 2, same entries.
        let again = Journal::open(dir.path()).unwrap();
        assert_eq!(again.entries(), j.entries());
        assert!(std::fs::read_to_string(dir.path().join("journal.json"))
            .unwrap()
            .contains("\"schema\": 2"));
        // Every entry can be handed to a reverter.
        let mut again = again;
        let (ok, failed) = again.revert_where(&Rec(RefCell::new(vec![]), false), |_| true).unwrap();
        assert_eq!((ok, failed), (4, 0));
    }

    /// A fake registry: key → value, `None` = absent. Changes are Marker notes "key|prev".
    struct FakeReg(RefCell<HashMap<String, Option<u32>>>);
    impl Reverter for FakeReg {
        fn revert(&self, op: &RevertOp) -> Result<(), String> {
            let RevertOp::Marker { note } = op else {
                return Err("unexpected".into());
            };
            let (k, v) = note.split_once('|').unwrap();
            let v = if v == "absent" { None } else { Some(v.parse().unwrap()) };
            self.0.borrow_mut().insert(k.into(), v);
            Ok(())
        }
    }

    /// Crash at random points while recording and applying changes, then restart and recover:
    /// the fake system must be back to its exact original state (including absent values).
    #[test]
    fn fault_injection_recovery_restores_exact_previous_state() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(0x07c6);
        for round in 0..300 {
            let dir = tempfile::tempdir().unwrap();
            let original: HashMap<String, Option<u32>> = (0..4)
                .map(|k| {
                    (
                        format!("k{k}"),
                        if rng.random_bool(0.5) { Some(rng.random_range(0..9)) } else { None },
                    )
                })
                .collect();
            let sys = FakeReg(RefCell::new(original.clone()));
            let crash_after = rng.random_range(0..40u32);
            fault::COUNTDOWN.with(|c| c.set(Some(crash_after)));
            {
                let mut j = Journal::open(dir.path()).unwrap();
                for n in 0..8 {
                    let key = format!("k{}", rng.random_range(0..4));
                    let prev = sys.0.borrow()[&key];
                    let note = format!("{key}|{}", prev.map(|v| v.to_string()).unwrap_or("absent".into()));
                    let mut e = entry(&format!("{round}-{n}"), ChangeScope::Session);
                    e.revert = RevertOp::Marker { note };
                    if j.record(e).is_err() {
                        break; // write-ahead failed: the change is never applied
                    }
                    sys.0.borrow_mut().insert(key, Some(100 + n));
                }
            } // "crash": drop everything in memory
            fault::COUNTDOWN.with(|c| c.set(None));
            let mut j = Journal::open(dir.path()).unwrap();
            j.recover(&sys).unwrap();
            assert_eq!(*sys.0.borrow(), original, "round {round}, crash after {crash_after} fault points");
            assert!(j.entries().is_empty());
        }
    }

    #[test]
    fn crash_during_revert_does_not_lose_or_repeat_undo() {
        let dir = tempfile::tempdir().unwrap();
        let sys = FakeReg(RefCell::new(HashMap::from([("k".to_string(), None)])));
        {
            let mut j = Journal::open(dir.path()).unwrap();
            for (n, prev) in ["absent", "1", "2"].iter().enumerate() {
                let mut e = entry(&n.to_string(), ChangeScope::Session);
                e.revert = RevertOp::Marker { note: format!("k|{prev}") };
                j.record(e).unwrap();
                sys.0.borrow_mut().insert("k".into(), Some(n as u32 + 1));
            }
            // Crash while saving after the first undo.
            fault::COUNTDOWN.with(|c| c.set(Some(2)));
            assert!(j.recover(&sys).is_err());
            fault::COUNTDOWN.with(|c| c.set(None));
        }
        let mut j = Journal::open(dir.path()).unwrap();
        j.recover(&sys).unwrap();
        assert_eq!(sys.0.borrow()["k"], None);
    }
}
