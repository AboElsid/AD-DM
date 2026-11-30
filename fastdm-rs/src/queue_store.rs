use std::path::Path;

use rusqlite::{params, Connection};

use crate::models::DownloadTask;

pub struct QueueStore(Connection);

impl QueueStore {
    pub fn open(dir: &Path) -> anyhow::Result<(Self, Vec<DownloadTask>)> {
        std::fs::create_dir_all(dir)?;
        let db = Connection::open(dir.join("queue.sqlite3"))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS queue (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                snapshot TEXT NOT NULL
             );",
        )?;
        let mut store = Self(db);
        let saved = store
            .0
            .query_row("SELECT snapshot FROM queue WHERE id = 1", [], |row| {
                row.get::<_, String>(0)
            });
        let tasks = match saved {
            Ok(snapshot) => serde_json::from_str(&snapshot)?,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                let tasks = match std::fs::read_to_string(dir.join("tasks.json")) {
                    Ok(legacy) => serde_json::from_str(&legacy)?,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                    Err(error) => return Err(error.into()),
                };
                store.save(&tasks)?;
                tasks
            }
            Err(error) => return Err(error.into()),
        };
        Ok((store, tasks))
    }

    pub fn save(&mut self, tasks: &[DownloadTask]) -> anyhow::Result<()> {
        let snapshot = serde_json::to_string(tasks)?;
        self.0.execute(
            "INSERT INTO queue (id, snapshot) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET snapshot = excluded.snapshot",
            params![snapshot],
        )?;
        Ok(())
    }
}
