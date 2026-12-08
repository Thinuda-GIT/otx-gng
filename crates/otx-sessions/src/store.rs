//! Session storage: one SQLite file per user (`%LOCALAPPDATA%\OTX.GNG\sessions.db`), WAL mode.
//! Frame times are stored as little-endian f32 bytes (about 2 MB per hour at 144 FPS); everything
//! else as JSON. Retention keeps the newest `max_sessions` and at most `max_bytes` in total.

use crate::{MatchRecord, MatchSummary};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub const DEFAULT_MAX_SESSIONS: u32 = 100;
pub const DEFAULT_MAX_BYTES: u64 = 200 * 1024 * 1024;

pub struct Store {
    db: Connection,
}

fn to_bytes(f: &[f32]) -> Vec<u8> {
    f.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn from_bytes(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

type R<T> = Result<T, String>;

fn e(err: impl std::fmt::Display) -> String {
    format!("session storage: {err}")
}

impl Store {
    pub fn open(path: &Path) -> R<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(e)?;
        }
        Self::init(Connection::open(path).map_err(e)?)
    }

    pub fn in_memory() -> R<Self> {
        Self::init(Connection::open_in_memory().map_err(e)?)
    }

    fn init(db: Connection) -> R<Self> {
        db.pragma_update(None, "journal_mode", "WAL").map_err(e)?;
        db.pragma_update(None, "synchronous", "NORMAL").map_err(e)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id TEXT NOT NULL,
                started_ms INTEGER NOT NULL,
                summary TEXT NOT NULL,
                record TEXT NOT NULL,
                frames BLOB NOT NULL,
                bytes INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS sessions_game ON sessions(game_id, started_ms);",
        )
        .map_err(e)?;
        Ok(Self { db })
    }

    /// Saves a session and applies retention. Returns the new id.
    pub fn save(&mut self, rec: &MatchRecord, max_sessions: u32, max_bytes: u64) -> R<i64> {
        let mut body = rec.clone();
        let frames = to_bytes(&std::mem::take(&mut body.frame_times));
        let record = serde_json::to_string(&body).map_err(e)?;
        let bytes = (record.len() + frames.len()) as i64;
        let tx = self.db.transaction().map_err(e)?;
        tx.execute(
            "INSERT INTO sessions (game_id, started_ms, summary, record, frames, bytes) VALUES (?1, ?2, '', ?3, ?4, ?5)",
            params![rec.summary.game_id, rec.summary.started_ms as i64, record, frames, bytes],
        )
        .map_err(e)?;
        let id = tx.last_insert_rowid();
        let mut summary = rec.summary.clone();
        summary.id = id;
        tx.execute(
            "UPDATE sessions SET summary = ?1 WHERE id = ?2",
            params![serde_json::to_string(&summary).map_err(e)?, id],
        )
        .map_err(e)?;
        tx.commit().map_err(e)?;
        self.prune(max_sessions, max_bytes)?;
        Ok(id)
    }

    /// Deletes the oldest sessions until both limits hold. Returns how many were deleted.
    pub fn prune(&mut self, max_sessions: u32, max_bytes: u64) -> R<u32> {
        let rows: Vec<(i64, i64)> = {
            let mut q = self
                .db
                .prepare("SELECT id, bytes FROM sessions ORDER BY started_ms DESC, id DESC")
                .map_err(e)?;
            let it = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(e)?;
            it.collect::<Result<_, _>>().map_err(e)?
        };
        let mut total = 0u64;
        let mut drop = Vec::new();
        for (i, (id, bytes)) in rows.iter().enumerate() {
            total += *bytes as u64;
            // The newest session is always kept, even if it alone is over the size limit.
            if i > 0 && (i as u32 >= max_sessions || total > max_bytes) {
                drop.push(*id);
            }
        }
        for id in &drop {
            self.db.execute("DELETE FROM sessions WHERE id = ?1", [id]).map_err(e)?;
        }
        Ok(drop.len() as u32)
    }

    /// Newest first.
    pub fn list(&self) -> R<Vec<MatchSummary>> {
        let mut q = self
            .db
            .prepare("SELECT summary FROM sessions ORDER BY started_ms DESC, id DESC")
            .map_err(e)?;
        let it = q.query_map([], |r| r.get::<_, String>(0)).map_err(e)?;
        it.map(|s| serde_json::from_str(&s.map_err(e)?).map_err(e)).collect()
    }

    pub fn get(&self, id: i64) -> R<Option<MatchRecord>> {
        let row: Option<(String, String, Vec<u8>)> = self
            .db
            .query_row("SELECT summary, record, frames FROM sessions WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()
            .map_err(e)?;
        let Some((summary, record, frames)) = row else { return Ok(None) };
        let mut rec: MatchRecord = serde_json::from_str(&record).map_err(e)?;
        rec.summary = serde_json::from_str(&summary).map_err(e)?;
        rec.frame_times = from_bytes(&frames);
        Ok(Some(rec))
    }

    pub fn delete(&mut self, id: i64) -> R<bool> {
        Ok(self.db.execute("DELETE FROM sessions WHERE id = ?1", [id]).map_err(e)? > 0)
    }

    pub fn total_bytes(&self) -> R<u64> {
        let n: i64 = self
            .db
            .query_row("SELECT COALESCE(SUM(bytes), 0) FROM sessions", [], |r| r.get(0))
            .map_err(e)?;
        Ok(n as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(game: &str, started: u64, frames: usize) -> MatchRecord {
        MatchRecord {
            summary: MatchSummary {
                game_id: game.into(),
                name: game.into(),
                started_ms: started,
                ..Default::default()
            },
            frame_times: vec![16.6; frames],
            ..Default::default()
        }
    }

    #[test]
    fn save_list_get_delete() {
        let mut s = Store::in_memory().unwrap();
        let a = s.save(&rec("a", 1, 10), 100, u64::MAX).unwrap();
        let b = s.save(&rec("b", 2, 0), 100, u64::MAX).unwrap();
        let list = s.list().unwrap();
        assert_eq!(list.iter().map(|x| x.id).collect::<Vec<_>>(), vec![b, a]);
        let got = s.get(a).unwrap().unwrap();
        assert_eq!(got.summary.id, a);
        assert_eq!(got.frame_times, vec![16.6; 10]);
        assert!(s.delete(a).unwrap());
        assert!(s.get(a).unwrap().is_none());
    }

    #[test]
    fn keeps_the_newest_n_sessions() {
        let mut s = Store::in_memory().unwrap();
        for i in 0..5 {
            s.save(&rec("g", i, 1), 3, u64::MAX).unwrap();
        }
        let started: Vec<u64> = s.list().unwrap().iter().map(|x| x.started_ms).collect();
        assert_eq!(started, vec![4, 3, 2]);
    }

    #[test]
    fn size_limit_drops_the_oldest_but_never_the_newest() {
        let mut s = Store::in_memory().unwrap();
        s.save(&rec("g", 1, 100_000), 100, 500_000).unwrap(); // ~400 KB
        s.save(&rec("g", 2, 100_000), 100, 500_000).unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        assert_eq!(s.list().unwrap()[0].started_ms, 2);
        s.save(&rec("g", 3, 200_000), 100, 10).unwrap(); // alone over the limit: still kept
        assert_eq!(s.list().unwrap().len(), 1);
        assert!(s.total_bytes().unwrap() > 10);
    }

    #[test]
    fn opens_a_file_in_wal_mode() {
        let dir = std::env::temp_dir().join(format!("otx-sessions-test-{}", std::process::id()));
        let path = dir.join("sessions.db");
        {
            let mut s = Store::open(&path).unwrap();
            s.save(&rec("g", 1, 1), 100, u64::MAX).unwrap();
            let mode: String = s.db.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
            assert_eq!(mode, "wal");
        }
        assert_eq!(Store::open(&path).unwrap().list().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
