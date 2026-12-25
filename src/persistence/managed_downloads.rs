//! Persistence for managed download ownership and cleanup bookkeeping.
//!
//! A row is only created when the app's engine creation boundary proved it
//! created the file. Cleanup may never act on a file without a verified row.

use crate::core::errors::Result;
use crate::persistence::Database;
use rusqlite::params;

#[derive(Clone, Debug, PartialEq)]
pub struct ManagedDownloadRecord {
    pub id: i64,
    pub info_hash: String,
    pub file_index: usize,
    pub managed_root: String,
    pub relative_path: String,
    pub managed_file_path: String,
    pub file_size: Option<u64>,
    pub file_mtime_ns: Option<i64>,
    pub file_dev: Option<u64>,
    pub file_ino: Option<u64>,
    pub ownership_verified: bool,
    pub cleanup_started_at: Option<i64>,
    pub cleaned_at: Option<i64>,
    pub last_cleanup_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Database {
    /// Claim a file the engine just created. Re-claiming the same
    /// (info_hash, file_index) after a cleanup resets the record for the new
    /// file and always stores a fresh verified fingerprint.
    #[allow(clippy::too_many_arguments)]
    pub fn record_managed_download_created(
        &self,
        info_hash: &str,
        file_index: usize,
        managed_root: &str,
        relative_path: &str,
        managed_file_path: &str,
        file_size: u64,
        file_mtime_ns: i64,
        file_dev: u64,
        file_ino: u64,
        now: i64,
    ) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO managed_downloads(
                info_hash, file_index, managed_root, relative_path, managed_file_path,
                file_size, file_mtime_ns, file_dev, file_ino, ownership_verified,
                cleanup_started_at, cleaned_at, last_cleanup_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, NULL, NULL, NULL, ?10, ?10)
             ON CONFLICT(info_hash, file_index) DO UPDATE SET
                managed_root = excluded.managed_root,
                relative_path = excluded.relative_path,
                managed_file_path = excluded.managed_file_path,
                file_size = excluded.file_size,
                file_mtime_ns = excluded.file_mtime_ns,
                file_dev = excluded.file_dev,
                file_ino = excluded.file_ino,
                ownership_verified = 1,
                cleanup_started_at = NULL,
                cleaned_at = NULL,
                updated_at = excluded.updated_at",
            params![
                info_hash,
                file_index as i64,
                managed_root,
                relative_path,
                managed_file_path,
                file_size as i64,
                file_mtime_ns,
                file_dev as i64,
                file_ino as i64,
                now
            ],
        )?;
        Ok(())
    }

    /// Refresh the fingerprint after the engine finished writing, but only
    /// when the file's identity (device/inode) still matches the record.
    /// A mismatch means the file was replaced behind our back and must not
    /// silently become a trusted fingerprint.
    #[allow(clippy::too_many_arguments)]
    pub fn refresh_managed_download_fingerprint(
        &self,
        info_hash: &str,
        file_index: usize,
        file_size: u64,
        file_mtime_ns: i64,
        file_dev: u64,
        file_ino: u64,
        now: i64,
    ) -> Result<bool> {
        let conn = self.lock()?;
        let updated = conn.execute(
            "UPDATE managed_downloads SET
                file_size = ?3,
                file_mtime_ns = ?4,
                file_dev = ?5,
                file_ino = ?6,
                updated_at = ?7
             WHERE info_hash = ?1 AND file_index = ?2
               AND ownership_verified = 1
               AND cleaned_at IS NULL
               AND (file_dev IS NULL OR file_ino IS NULL
                    OR (file_dev = ?5 AND file_ino = ?6))",
            params![
                info_hash,
                file_index as i64,
                file_size as i64,
                file_mtime_ns,
                file_dev as i64,
                file_ino as i64,
                now
            ],
        )?;
        Ok(updated > 0)
    }

    pub fn mark_managed_cleanup_started(&self, id: i64, now: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE managed_downloads SET cleanup_started_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn clear_managed_cleanup_started(&self, id: i64, now: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE managed_downloads SET cleanup_started_at = NULL, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn mark_managed_download_cleaned(&self, id: i64, now: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE managed_downloads SET
                cleanup_started_at = NULL,
                cleaned_at = ?1,
                last_cleanup_at = ?1,
                updated_at = ?1
             WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn list_managed_downloads(&self) -> Result<Vec<ManagedDownloadRecord>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, info_hash, file_index, managed_root, relative_path, managed_file_path,
                    file_size, file_mtime_ns, file_dev, file_ino, ownership_verified,
                    cleanup_started_at, cleaned_at, last_cleanup_at, created_at, updated_at
             FROM managed_downloads ORDER BY info_hash ASC, file_index ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ManagedDownloadRecord {
                id: row.get(0)?,
                info_hash: row.get(1)?,
                file_index: row.get::<_, i64>(2)? as usize,
                managed_root: row.get(3)?,
                relative_path: row.get(4)?,
                managed_file_path: row.get(5)?,
                file_size: row.get::<_, Option<i64>>(6)?.map(|v| v as u64),
                file_mtime_ns: row.get(7)?,
                file_dev: row.get::<_, Option<i64>>(8)?.map(|v| v as u64),
                file_ino: row.get::<_, Option<i64>>(9)?.map(|v| v as u64),
                ownership_verified: row.get::<_, i64>(10)? != 0,
                cleanup_started_at: row.get(11)?,
                cleaned_at: row.get(12)?,
                last_cleanup_at: row.get(13)?,
                created_at: row.get(14)?,
                updated_at: row.get(15)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_managed_downloads_for(
        &self,
        info_hash: &str,
    ) -> Result<Vec<ManagedDownloadRecord>> {
        Ok(self
            .list_managed_downloads()?
            .into_iter()
            .filter(|record| record.info_hash == info_hash)
            .collect())
    }

    pub fn list_interrupted_cleanups(&self) -> Result<Vec<ManagedDownloadRecord>> {
        Ok(self
            .list_managed_downloads()?
            .into_iter()
            .filter(|record| record.cleanup_started_at.is_some() && record.cleaned_at.is_none())
            .collect())
    }

    /// True when every saved selected file of this torrent has a verified
    /// ownership record that was cleaned. Used to skip startup auto-restore.
    pub fn torrent_fully_cleaned(&self, info_hash: &str, selected_files: &[usize]) -> Result<bool> {
        if selected_files.is_empty() {
            return Ok(false);
        }
        let records = self.list_managed_downloads_for(info_hash)?;
        if records.is_empty() {
            return Ok(false);
        }
        Ok(selected_files.iter().all(|file_index| {
            records
                .iter()
                .any(|r| r.file_index == *file_index && r.cleaned_at.is_some())
        }))
    }

    /// True when the torrent has at least one cleaned managed record.
    pub fn torrent_has_cleaned_download(&self, info_hash: &str) -> Result<bool> {
        Ok(self
            .list_managed_downloads_for(info_hash)?
            .iter()
            .any(|r| r.cleaned_at.is_some()))
    }
}
