use std::path::Path;

use rusqlite::{params, Connection};

use crate::models::{DownloadTask, MAX_HISTORY_LIMIT};

pub struct HistoryEntry {
    pub task: DownloadTask,
    pub completed_at: Option<i64>,
}

pub struct QueueStore {
    connection: Connection,
    pending_history: Vec<HistoryEntry>,
    history_revision: u64,
}

impl QueueStore {
    pub fn open(dir: &Path, history_limit: u32) -> anyhow::Result<(Self, Vec<DownloadTask>)> {
        std::fs::create_dir_all(dir)?;
        let db = Connection::open(dir.join("queue.sqlite3"))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS queue (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                snapshot TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS download_history (
                seq INTEGER PRIMARY KEY,
                task_id TEXT NOT NULL UNIQUE,
                completed_at INTEGER,
                snapshot TEXT NOT NULL
             );",
        )?;
        let mut store = Self {
            connection: db,
            pending_history: Vec::new(),
            history_revision: 0,
        };
        let saved =
            store
                .connection
                .query_row("SELECT snapshot FROM queue WHERE id = 1", [], |row| {
                    row.get::<_, String>(0)
                });
        let tasks: Vec<DownloadTask> = match saved {
            Ok(snapshot) => serde_json::from_str(&snapshot)?,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                let tasks = match std::fs::read_to_string(dir.join("tasks.json")) {
                    Ok(legacy) => serde_json::from_str(&legacy)?,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                    Err(error) => return Err(error.into()),
                };
                store.save(&tasks, history_limit)?;
                tasks
            }
            Err(error) => return Err(error.into()),
        };
        if store
            .connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))?
            == 0
        {
            let tx = store.connection.transaction()?;
            for task in tasks.iter().filter(|task| task.state == "done") {
                insert_history(&tx, task, None)?;
            }
            trim_history(&tx, history_limit)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        } else {
            store.set_history_limit(history_limit)?;
        }
        Ok((store, tasks))
    }

    pub fn stage_completed(&mut self, task: &DownloadTask) {
        self.pending_history.push(HistoryEntry {
            task: task.clone(),
            completed_at: Some(chrono::Utc::now().timestamp()),
        });
    }

    pub fn save(&mut self, tasks: &[DownloadTask], history_limit: u32) -> anyhow::Result<()> {
        let snapshot = serde_json::to_string(tasks)?;
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT INTO queue (id, snapshot) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET snapshot = excluded.snapshot",
            params![snapshot],
        )?;
        for entry in &self.pending_history {
            insert_history(&tx, &entry.task, entry.completed_at)?;
        }
        let changed = !self.pending_history.is_empty();
        if changed {
            trim_history(&tx, history_limit)?;
        }
        tx.commit()?;
        if changed {
            self.pending_history.clear();
            self.history_revision = self.history_revision.wrapping_add(1);
        }
        Ok(())
    }

    pub fn set_history_limit(&mut self, limit: u32) -> anyhow::Result<()> {
        if trim_history(&self.connection, limit)? > 0 {
            self.history_revision = self.history_revision.wrapping_add(1);
        }
        Ok(())
    }

    pub fn history_since(
        &self,
        previous: Option<u64>,
    ) -> anyhow::Result<Option<(u64, Vec<HistoryEntry>)>> {
        if previous == Some(self.history_revision) {
            return Ok(None);
        }
        let mut query = self
            .connection
            .prepare("SELECT completed_at, snapshot FROM download_history ORDER BY seq DESC")?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut entries = Vec::new();
        for row in rows {
            let (completed_at, snapshot) = row?;
            entries.push(HistoryEntry {
                task: serde_json::from_str(&snapshot)?,
                completed_at,
            });
        }
        Ok(Some((self.history_revision, entries)))
    }
}

fn insert_history(
    connection: &Connection,
    task: &DownloadTask,
    completed_at: Option<i64>,
) -> anyhow::Result<()> {
    connection.execute(
        "INSERT INTO download_history (task_id, completed_at, snapshot) VALUES (?1, ?2, ?3)
         ON CONFLICT(task_id) DO NOTHING",
        params![task.id, completed_at, serde_json::to_string(task)?],
    )?;
    Ok(())
}

fn trim_history(connection: &Connection, limit: u32) -> rusqlite::Result<usize> {
    connection.execute(
        "DELETE FROM download_history WHERE seq IN
         (SELECT seq FROM download_history ORDER BY seq DESC LIMIT -1 OFFSET ?1)",
        [limit.clamp(1, MAX_HISTORY_LIMIT)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completed(id: &str) -> DownloadTask {
        serde_json::from_value(serde_json::json!({
            "id": id, "url": "https://example.test/file.zip", "title": "file.zip", "badge": "DIRECT RUST",
            "state": "done", "progress": 1.0, "status": "Completed", "save_dir": "Downloads"
        })).unwrap()
    }

    #[test]
    fn preserves_history_after_queue_is_cleared_and_enforces_retention() {
        let root = std::env::temp_dir();
        let dir = root.join(format!("addm-history-{}", uuid::Uuid::new_v4()));
        let (mut store, queue) = QueueStore::open(&dir, 2).unwrap();
        assert!(queue.is_empty());
        for id in ["one", "two", "three"] {
            let task = completed(id);
            store.stage_completed(&task);
            store.save(&[task], 2).unwrap();
        }
        store.save(&[], 2).unwrap();
        drop(store);
        let (mut store, queue) = QueueStore::open(&dir, 2).unwrap();
        assert!(queue.is_empty());
        let (revision, entries) = store.history_since(None).unwrap().unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.task.id.as_str())
                .collect::<Vec<_>>(),
            ["three", "two"]
        );
        assert!(store.history_since(Some(revision)).unwrap().is_none());
        store.set_history_limit(1).unwrap();
        assert_eq!(
            store
                .history_since(Some(revision))
                .unwrap()
                .unwrap()
                .1
                .len(),
            1
        );
        drop(store);
        let resolved = dir.canonicalize().unwrap();
        assert!(resolved.starts_with(root.canonicalize().unwrap()));
        std::fs::remove_dir_all(resolved).unwrap();
    }
}
