//! Opt-in transcript history. The database is created only when history is turned on.

use std::path::PathBuf;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::state::LastSession;

pub struct History {
    path: PathBuf,
}

#[derive(Serialize)]
pub struct Entry {
    pub id: i64,
    pub created: String,
    pub app: String,
    pub transcript: String,
}

impl History {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn open(&self) -> rusqlite::Result<Connection> {
        let db = Connection::open(&self.path)?;
        db.execute_batch(
            "PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS sessions (
                 id INTEGER PRIMARY KEY,
                 created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
                 app TEXT NOT NULL, raw TEXT NOT NULL, transcript TEXT NOT NULL);
             PRAGMA user_version = 1;",
        )?;
        Ok(db)
    }

    pub fn add(&self, s: &LastSession) -> rusqlite::Result<()> {
        self.open()?.execute(
            "INSERT INTO sessions (app, raw, transcript) VALUES (?1, ?2, ?3)",
            params![s.app, s.raw, s.transcript],
        )?;
        Ok(())
    }

    pub fn list(&self, limit: u32) -> rusqlite::Result<Vec<Entry>> {
        if !self.path.exists() {
            return Ok(vec![]);
        }
        let db = self.open()?;
        let mut query =
            db.prepare("SELECT id, created, app, transcript FROM sessions ORDER BY id DESC LIMIT ?1")?;
        let rows = query.query_map([limit], |r| {
            Ok(Entry { id: r.get(0)?, created: r.get(1)?, app: r.get(2)?, transcript: r.get(3)? })
        })?;
        rows.collect()
    }

    pub fn delete_all(&self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_lists_and_deletes() {
        let path = std::env::temp_dir().join(format!("phutloei-{}.db", uuid::Uuid::new_v4()));
        let history = History::new(path.clone());
        assert!(history.list(10).unwrap().is_empty());
        assert!(!path.exists(), "reading must not create the database");
        for text in ["one", "สอง"] {
            history.add(&LastSession { transcript: text.into(), ..Default::default() }).unwrap();
        }
        let list = history.list(10).unwrap();
        assert_eq!(list.iter().map(|e| e.transcript.as_str()).collect::<Vec<_>>(), ["สอง", "one"]);
        history.delete_all().unwrap();
        assert!(!path.exists());
        history.delete_all().unwrap();
    }
}
