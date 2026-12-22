use crate::core::errors::Result;
use crate::persistence::Database;
use rusqlite::params;

#[derive(Clone, Debug, PartialEq)]
pub struct SavedTorrent {
    pub id: i64,
    pub info_hash: String,
    pub source_reference: String,
    /// Search plugin the torrent came from, when it was added from a result.
    pub source_engine: Option<String>,
    pub torrent_name: String,
    pub download_directory: String,
    pub status: String,
    pub selected_file: Option<usize>,
    pub priority: i64,
    pub added_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedTorrentFile {
    pub torrent_id: i64,
    pub file_index: usize,
    pub relative_path: String,
    pub file_size: u64,
    pub selected: bool,
    pub is_video: bool,
}

impl Database {
    #[allow(clippy::too_many_arguments)]
    pub fn save_torrent(
        &self,
        info_hash: &str,
        source_reference: &str,
        source_engine: Option<&str>,
        torrent_name: &str,
        download_directory: &str,
        status: &str,
        selected_file: Option<usize>,
        priority: i64,
        files: &[(usize, String, u64, bool, bool)],
        added_at: i64,
        updated_at: i64,
    ) -> Result<i64> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO torrents(info_hash, source_reference, source_engine, torrent_name, download_directory, status, selected_file, priority, added_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(info_hash) DO UPDATE SET
                source_reference = excluded.source_reference,
                -- Keep a known source when a later save has none (restore, retry).
                source_engine = COALESCE(excluded.source_engine, torrents.source_engine),
                torrent_name = excluded.torrent_name,
                download_directory = excluded.download_directory,
                status = excluded.status,
                selected_file = excluded.selected_file,
                priority = excluded.priority,
                updated_at = excluded.updated_at",
            params![
                info_hash,
                source_reference,
                source_engine,
                torrent_name,
                download_directory,
                status,
                selected_file.map(|v| v as i64),
                priority,
                added_at,
                updated_at
            ],
        )?;
        let id: i64 = tx.query_row(
            "SELECT id FROM torrents WHERE info_hash = ?1",
            params![info_hash],
            |row| row.get(0),
        )?;
        tx.execute(
            "DELETE FROM torrent_files WHERE torrent_id = ?1",
            params![id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO torrent_files(torrent_id, file_index, relative_path, file_size, selected, is_video)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (file_index, relative_path, file_size, selected, is_video) in files {
                stmt.execute(params![
                    id,
                    *file_index as i64,
                    relative_path,
                    *file_size as i64,
                    *selected as i64,
                    *is_video as i64
                ])?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn update_torrent_status(
        &self,
        info_hash: &str,
        status: &str,
        selected_file: Option<usize>,
        updated_at: i64,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE torrents SET status = ?1, selected_file = ?2, updated_at = ?3 WHERE info_hash = ?4",
            params![status, selected_file.map(|v| v as i64), updated_at, info_hash],
        )?;
        if let Some(selected) = selected_file {
            conn.execute(
                "UPDATE torrent_files SET selected = (file_index = ?1)
                 WHERE torrent_id = (SELECT id FROM torrents WHERE info_hash = ?2)",
                params![selected as i64, info_hash],
            )?;
        }
        Ok(())
    }

    /// Persist the full selected-file set without clobbering multi-selection.
    pub fn update_torrent_selection(
        &self,
        info_hash: &str,
        status: &str,
        selected_file: Option<usize>,
        selected_files: &[usize],
        updated_at: i64,
    ) -> Result<()> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE torrents SET status = ?1, selected_file = ?2, updated_at = ?3 WHERE info_hash = ?4",
            params![status, selected_file.map(|v| v as i64), updated_at, info_hash],
        )?;
        let torrent_id: i64 = tx.query_row(
            "SELECT id FROM torrents WHERE info_hash = ?1",
            params![info_hash],
            |row| row.get(0),
        )?;
        tx.execute(
            "UPDATE torrent_files SET selected = 0 WHERE torrent_id = ?1",
            params![torrent_id],
        )?;
        for file_index in selected_files {
            tx.execute(
                "UPDATE torrent_files SET selected = 1 WHERE torrent_id = ?1 AND file_index = ?2",
                params![torrent_id, *file_index as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_torrent_priority(
        &self,
        info_hash: &str,
        priority: i64,
        updated_at: i64,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE torrents SET priority = ?1, updated_at = ?2 WHERE info_hash = ?3",
            params![priority, updated_at, info_hash],
        )?;
        Ok(())
    }

    pub fn remove_torrent(&self, info_hash: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM torrents WHERE info_hash = ?1",
            params![info_hash],
        )?;
        Ok(())
    }

    pub fn clear_torrents(&self) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM torrents", [])?;
        Ok(())
    }

    /// Whether a torrent row exists, without loading the whole table. Used on
    /// every status save to choose between insert and update.
    pub fn has_torrent(&self, info_hash: &str) -> Result<bool> {
        let conn = self.lock()?;
        let exists: i64 = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM torrents WHERE info_hash = ?1)",
            params![info_hash],
            |row| row.get(0),
        )?;
        Ok(exists != 0)
    }

    pub fn list_torrents(&self) -> Result<Vec<SavedTorrent>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, info_hash, source_reference, source_engine, torrent_name,
                    download_directory, status, selected_file, priority, added_at, updated_at
             FROM torrents ORDER BY added_at ASC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SavedTorrent {
                id: row.get(0)?,
                info_hash: row.get(1)?,
                source_reference: row.get(2)?,
                source_engine: row.get(3)?,
                torrent_name: row.get(4)?,
                download_directory: row.get(5)?,
                status: row.get(6)?,
                selected_file: row.get::<_, Option<i64>>(7)?.map(|v| v as usize),
                priority: row.get(8)?,
                added_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_torrent_files(&self, info_hash: &str) -> Result<Vec<SavedTorrentFile>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT tf.torrent_id, tf.file_index, tf.relative_path, tf.file_size, tf.selected, tf.is_video
             FROM torrent_files tf
             JOIN torrents t ON t.id = tf.torrent_id
             WHERE t.info_hash = ?1
             ORDER BY tf.file_index ASC",
        )?;
        let rows = stmt.query_map(params![info_hash], |row| {
            Ok(SavedTorrentFile {
                torrent_id: row.get(0)?,
                file_index: row.get::<_, i64>(1)? as usize,
                relative_path: row.get(2)?,
                file_size: row.get::<_, i64>(3)? as u64,
                selected: row.get::<_, i64>(4)? != 0,
                is_video: row.get::<_, i64>(5)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}
