use crate::core::errors::Result;
use crate::core::state::{HistoryEntry, now_unix};
use crate::persistence::Database;
use rusqlite::params;

impl Database {
    /// Record or update playback progress for a torrent file or a local file.
    pub fn record_playback(
        &self,
        torrent_id: Option<&str>,
        file_index: Option<usize>,
        title: &str,
        source_path: Option<&str>,
        position: f64,
        duration: f64,
    ) -> Result<i64> {
        self.record_playback_with_fallback(
            torrent_id,
            file_index,
            title,
            source_path,
            None,
            position,
            duration,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_playback_with_fallback(
        &self,
        torrent_id: Option<&str>,
        file_index: Option<usize>,
        title: &str,
        source_path: Option<&str>,
        fallback_path: Option<&str>,
        position: f64,
        duration: f64,
    ) -> Result<i64> {
        let conn = self.lock()?;
        let now = now_unix();
        if let Some(tid) = torrent_id {
            conn.execute(
                "INSERT INTO playback_history(torrent_id, file_index, title, source_path, fallback_path, position, duration, last_played_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(torrent_id, file_index) DO UPDATE SET
                    title = excluded.title,
                    source_path = excluded.source_path,
                    fallback_path = excluded.fallback_path,
                    position = excluded.position,
                    duration = excluded.duration,
                    last_played_at = excluded.last_played_at",
                params![tid, file_index.map(|v| v as i64), title, source_path, fallback_path, position, duration, now],
            )?;
        } else {
            conn.execute(
                "INSERT INTO playback_history(torrent_id, file_index, title, source_path, fallback_path, position, duration, last_played_at)
                 VALUES (NULL, NULL, ?1, ?2, NULL, ?3, ?4, ?5)
                 ON CONFLICT(source_path) DO UPDATE SET
                    title = excluded.title,
                    position = excluded.position,
                    duration = excluded.duration,
                    last_played_at = excluded.last_played_at",
                params![title, source_path, position, duration, now],
            )?;
        }
        Ok(now)
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<HistoryEntry>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, torrent_id, file_index, title, source_path, fallback_path, position, duration, last_played_at
             FROM playback_history
             ORDER BY last_played_at DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                torrent_id: row.get(1)?,
                file_index: row.get::<_, Option<i64>>(2)?.map(|v| v as usize),
                title: row.get(3)?,
                source_path: row.get(4)?,
                fallback_path: row.get(5)?,
                position: row.get(6)?,
                duration: row.get(7)?,
                last_played_at: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn find_history_for_torrent_file(
        &self,
        torrent_id: &str,
        file_index: usize,
    ) -> Result<Option<HistoryEntry>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, torrent_id, file_index, title, source_path, fallback_path, position, duration, last_played_at
             FROM playback_history WHERE torrent_id = ?1 AND file_index = ?2 LIMIT 1",
        )?;
        let mut rows = stmt.query(params![torrent_id, file_index as i64])?;
        if let Some(row) = rows.next()? {
            Ok(Some(HistoryEntry {
                id: row.get(0)?,
                torrent_id: row.get(1)?,
                file_index: row.get::<_, Option<i64>>(2)?.map(|v| v as usize),
                title: row.get(3)?,
                source_path: row.get(4)?,
                fallback_path: row.get(5)?,
                position: row.get(6)?,
                duration: row.get(7)?,
                last_played_at: row.get(8)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn remove_history(&self, id: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM playback_history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM playback_history", [])?;
        Ok(())
    }
}
