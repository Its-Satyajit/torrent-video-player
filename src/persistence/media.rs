//! SQLite persistence for metadata inspections and media-library items
//! (classification, subtitle associations, artwork selections).

use crate::core::errors::{AppError, Result};
use crate::media::inspect::Inspection;
use crate::media::kinds::MediaRules;
use crate::media::model::MediaItem;
use crate::persistence::Database;

impl Database {
    /// Store an inspection result. Only the actual file list plus name and
    /// hash are stored; classification, subtitle and artwork detection are
    /// recomputed deterministically from them on load.
    pub fn save_inspection(&self, inspection: &Inspection) -> Result<()> {
        let conn = self.lock()?;
        let files_json = serde_json::to_string(&inspection.files)
            .map_err(|e| AppError::Persistence(format!("cannot serialize inspection: {e}")))?;
        conn.execute(
            "INSERT INTO media_inspections (info_hash, name, total_size, files_json, status, inspected_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(info_hash) DO UPDATE SET
                name = excluded.name,
                total_size = excluded.total_size,
                files_json = excluded.files_json,
                status = excluded.status,
                inspected_at = excluded.inspected_at",
            rusqlite::params![
                inspection.info_hash,
                inspection.name,
                inspection.total_size as i64,
                files_json,
                inspection.status.as_str(),
                inspection.inspected_at,
            ],
        )?;
        Ok(())
    }

    pub fn load_inspection(
        &self,
        info_hash: &str,
        rules: &MediaRules,
    ) -> Result<Option<Inspection>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT name, files_json, inspected_at FROM media_inspections WHERE info_hash = ?1",
        )?;
        let mut rows = stmt.query([info_hash])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let name: String = row.get(0)?;
        let files_json: String = row.get(1)?;
        let inspected_at: i64 = row.get(2)?;
        drop(rows);
        drop(stmt);
        let files: Vec<crate::media::MediaFile> = serde_json::from_str(&files_json)
            .map_err(|e| AppError::Persistence(format!("invalid cached inspection: {e}")))?;
        let mut inspection = Inspection::from_files(info_hash, &name, &files, rules);
        inspection.inspected_at = inspected_at;
        Ok(Some(inspection))
    }

    pub fn delete_inspection(&self, info_hash: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM media_inspections WHERE info_hash = ?1",
            [info_hash],
        )?;
        Ok(())
    }

    /// Keep only the `keep` most recent inspections.
    pub fn prune_inspections(&self, keep: usize) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM media_inspections WHERE info_hash NOT IN (
                SELECT info_hash FROM media_inspections ORDER BY inspected_at DESC LIMIT ?1
             )",
            [keep as i64],
        )?;
        Ok(())
    }

    pub fn save_media_item(&self, item: &MediaItem) -> Result<()> {
        let conn = self.lock()?;
        let payload = serde_json::to_string(item)
            .map_err(|e| AppError::Persistence(format!("cannot serialize media item: {e}")))?;
        conn.execute(
            "INSERT INTO media_items (id, info_hash, torrent_id, created_at, updated_at, payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                info_hash = excluded.info_hash,
                torrent_id = excluded.torrent_id,
                updated_at = excluded.updated_at,
                payload_json = excluded.payload_json",
            rusqlite::params![
                item.id,
                item.info_hash,
                item.torrent_id,
                item.created_at,
                item.updated_at,
                payload,
            ],
        )?;
        Ok(())
    }

    pub fn load_media_items(&self) -> Result<Vec<MediaItem>> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT payload_json FROM media_items ORDER BY updated_at DESC, id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut items = Vec::new();
        for row in rows {
            let payload = row?;
            match serde_json::from_str::<MediaItem>(&payload) {
                Ok(item) => items.push(item),
                Err(e) => {
                    tracing::warn!("skipping unreadable persisted media item: {e}");
                }
            }
        }
        Ok(items)
    }

    pub fn delete_media_item(&self, id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM media_items WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn delete_media_items_for_info_hash(&self, info_hash: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM media_items WHERE info_hash = ?1", [info_hash])?;
        Ok(())
    }

    pub fn clear_media_items(&self) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM media_items", [])?;
        Ok(())
    }
}
