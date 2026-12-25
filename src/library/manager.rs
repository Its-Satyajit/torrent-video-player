use crate::core::errors::{AppError, Result};
use crate::core::state::{AppSettings, HistoryEntry, TorrentStatus, TorrentView, now_unix};
use crate::persistence::Database;
use crate::persistence::torrents::SavedTorrent;
use std::path::PathBuf;
use std::sync::Arc;

/// Library facade over SQLite. Persistence failures are returned and surfaced
/// to the user as notifications instead of crashing the application.
pub struct LibraryManager {
    db: Option<Arc<Database>>,
}

impl LibraryManager {
    pub fn new(db: Option<Arc<Database>>) -> Self {
        Self { db }
    }

    pub fn db(&self) -> Option<&Arc<Database>> {
        self.db.as_ref()
    }

    pub fn load_settings(&self) -> AppSettings {
        self.load_settings_report().0
    }

    /// Load persisted settings and report values that were not supported
    /// (currently a legacy/unknown default search category). Unsupported
    /// values are repaired to their safe default and reported to the caller so
    /// the UI can tell the user instead of silently switching to All.
    pub fn load_settings_report(&self) -> (AppSettings, Vec<String>) {
        let mut settings = AppSettings::default();
        let mut issues = Vec::new();
        let Some(db) = &self.db else {
            return (settings, issues);
        };
        let get = |key: &str| db.get_setting(key).ok().flatten();
        if let Some(dir) = get("download_dir")
            && !dir.trim().is_empty()
        {
            settings.download_dir = PathBuf::from(dir);
        }
        if let Some(v) = get("max_concurrent_downloads").and_then(|v| v.parse().ok()) {
            settings.max_concurrent_downloads = v;
        }
        if let Some(v) = get("download_speed_limit_kbps").and_then(|v| v.parse().ok()) {
            settings.download_speed_limit_kbps = Some(v);
        }
        if let Some(v) = get("upload_speed_limit_kbps").and_then(|v| v.parse().ok()) {
            settings.upload_speed_limit_kbps = Some(v);
        }
        if let Some(v) = get("auto_download_management").and_then(|v| v.parse().ok()) {
            settings.auto_download_management = v;
        }
        if let Some(v) = get("low_priority_download_limit_kbps") {
            settings.low_priority_download_limit_kbps = v.parse().ok();
        }
        if let Some(v) = get("resume_downloads_on_start").and_then(|v| v.parse().ok()) {
            settings.resume_downloads_on_start = v;
        }
        if let Some(v) = get("restore_playback_position").and_then(|v| v.parse().ok()) {
            settings.restore_playback_position = v;
        }
        if let Some(v) = get("autoplay_on_open").and_then(|v| v.parse().ok()) {
            settings.autoplay_on_open = v;
        }
        if let Some(v) = get("volume").and_then(|v| v.parse().ok()) {
            settings.volume = v;
        }
        if let Some(v) = get("search_default_category") {
            if crate::search::is_discover_category(&v) {
                settings.search_default_category = v;
            } else {
                issues.push(crate::search::unsupported_default_category_message(&v));
                settings.search_default_category = "all".to_string();
                if let Err(error) = db.set_setting("search_default_category", "all") {
                    issues.push(format!(
                        "Could not repair the saved default search category: {error}"
                    ));
                }
            }
        }
        if let Some(v) = get("plugin_auto_update").and_then(|v| v.parse().ok()) {
            settings.plugin_auto_update = v;
        }
        if let Some(v) = get("plugin_auto_disable").and_then(|v| v.parse().ok()) {
            settings.plugin_auto_disable = v;
        }
        if let Some(v) = get("show_adult_content").and_then(|v| v.parse().ok()) {
            settings.show_adult_content = v;
        }
        if let Some(v) = get("auto_subtitles").and_then(|v| v.parse().ok()) {
            settings.auto_subtitles = v;
        }
        if let Some(v) = get("preferred_subtitle_language")
            && !v.trim().is_empty()
        {
            settings.preferred_subtitle_language = Some(v.trim().to_string());
        }
        if let Some(v) = get("external_metadata_enabled").and_then(|v| v.parse().ok()) {
            settings.external_metadata_enabled = v;
        }
        if let Some(v) = get("streaming_availability_enabled").and_then(|v| v.parse().ok()) {
            settings.streaming_availability_enabled = v;
        }
        if let Some(v) = get("streaming_availability_region")
            && crate::media::availability::normalize_region(&v).is_some()
        {
            settings.streaming_availability_region =
                crate::media::availability::normalize_region(&v).unwrap_or_default();
        }
        if let Some(v) = get("video_extensions")
            && !v.trim().is_empty()
        {
            settings.video_extensions = Some(v.trim().to_string());
        }
        if let Some(v) = get("search_content_category")
            && (v == "all" || crate::media::VideoCategory::parse(&v).is_some())
        {
            settings.search_content_category = v;
        }
        if let Some(v) = get("search_sort")
            && matches!(
                v.as_str(),
                "seeds" | "size" | "date" | "relevance" | "title"
            )
        {
            settings.search_sort = v;
        }
        if let Some(v) = get("theme")
            && matches!(v.as_str(), "system" | "light" | "dark")
        {
            settings.theme = v;
        }
        if let Some(v) = get("keep_downloaded_files").and_then(|v| v.parse().ok()) {
            settings.keep_downloaded_files = v;
        }
        (settings, issues)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        crate::search::validate_discover_category(&settings.search_default_category)
            .map_err(AppError::InvalidInput)?;
        let Some(db) = &self.db else {
            return Ok(());
        };
        db.set_setting("download_dir", &settings.download_dir.to_string_lossy())?;
        db.set_setting(
            "max_concurrent_downloads",
            &settings.max_concurrent_downloads.to_string(),
        )?;
        if let Some(v) = settings.download_speed_limit_kbps {
            db.set_setting("download_speed_limit_kbps", &v.to_string())?;
        } else {
            db.set_setting("download_speed_limit_kbps", "")?;
        }
        if let Some(v) = settings.upload_speed_limit_kbps {
            db.set_setting("upload_speed_limit_kbps", &v.to_string())?;
        } else {
            db.set_setting("upload_speed_limit_kbps", "")?;
        }
        db.set_setting(
            "auto_download_management",
            &settings.auto_download_management.to_string(),
        )?;
        if let Some(v) = settings.low_priority_download_limit_kbps {
            db.set_setting("low_priority_download_limit_kbps", &v.to_string())?;
        } else {
            db.set_setting("low_priority_download_limit_kbps", "")?;
        }
        db.set_setting(
            "resume_downloads_on_start",
            &settings.resume_downloads_on_start.to_string(),
        )?;
        db.set_setting(
            "restore_playback_position",
            &settings.restore_playback_position.to_string(),
        )?;
        db.set_setting("autoplay_on_open", &settings.autoplay_on_open.to_string())?;
        db.set_setting("volume", &settings.volume.to_string())?;
        db.set_setting("search_default_category", &settings.search_default_category)?;
        db.set_setting(
            "plugin_auto_update",
            &settings.plugin_auto_update.to_string(),
        )?;
        db.set_setting(
            "plugin_auto_disable",
            &settings.plugin_auto_disable.to_string(),
        )?;
        db.set_setting(
            "show_adult_content",
            &settings.show_adult_content.to_string(),
        )?;
        db.set_setting("auto_subtitles", &settings.auto_subtitles.to_string())?;
        db.set_setting(
            "preferred_subtitle_language",
            settings
                .preferred_subtitle_language
                .as_deref()
                .unwrap_or(""),
        )?;
        db.set_setting(
            "external_metadata_enabled",
            &settings.external_metadata_enabled.to_string(),
        )?;
        db.set_setting(
            "streaming_availability_enabled",
            &settings.streaming_availability_enabled.to_string(),
        )?;
        db.set_setting(
            "streaming_availability_region",
            &settings.streaming_availability_region,
        )?;
        db.set_setting(
            "video_extensions",
            settings.video_extensions.as_deref().unwrap_or(""),
        )?;
        db.set_setting("search_content_category", &settings.search_content_category)?;
        db.set_setting("search_sort", &settings.search_sort)?;
        db.set_setting("theme", &settings.theme)?;
        db.set_setting(
            "keep_downloaded_files",
            &settings.keep_downloaded_files.to_string(),
        )?;
        Ok(())
    }

    pub fn save_torrent(&self, view: &TorrentView) -> Result<()> {
        let Some(db) = &self.db else {
            return Ok(());
        };
        let files: Vec<_> = view
            .files
            .iter()
            .map(|f| {
                (
                    f.file_index,
                    f.relative_path.clone(),
                    f.size,
                    f.selected,
                    f.is_video,
                )
            })
            .collect();
        db.save_torrent(
            &view.info_hash,
            &view.source_reference,
            view.source_engine.as_deref(),
            &view.name,
            &view.download_dir.to_string_lossy(),
            view.status.as_str(),
            view.selected_file,
            view.priority,
            &files,
            view.added_at,
            now_unix(),
        )?;
        Ok(())
    }

    pub fn update_torrent_status(&self, view: &TorrentView) -> Result<()> {
        let Some(db) = &self.db else {
            return Ok(());
        };
        let selected_files = view.selected_file_indices();
        db.update_torrent_selection(
            &view.info_hash,
            view.status.as_str(),
            view.selected_file,
            &selected_files,
            now_unix(),
        )
    }

    pub fn set_torrent_priority(&self, info_hash: &str, priority: i64) -> Result<()> {
        let Some(db) = &self.db else {
            return Ok(());
        };
        db.set_torrent_priority(info_hash, priority, now_unix())
    }

    pub fn remove_torrent(&self, info_hash: &str) -> Result<()> {
        let Some(db) = &self.db else {
            return Ok(());
        };
        db.remove_torrent(info_hash)
    }

    pub fn saved_torrents(&self) -> Vec<SavedTorrent> {
        self.db
            .as_ref()
            .and_then(|db| db.list_torrents().ok())
            .unwrap_or_default()
    }

    /// Whether this torrent is already stored (cheaper than `saved_torrents`).
    pub fn has_torrent(&self, info_hash: &str) -> bool {
        self.db
            .as_ref()
            .and_then(|db| db.has_torrent(info_hash).ok())
            .unwrap_or(false)
    }

    pub fn saved_torrent_files(
        &self,
        info_hash: &str,
    ) -> Vec<crate::persistence::torrents::SavedTorrentFile> {
        self.db
            .as_ref()
            .and_then(|db| db.list_torrent_files(info_hash).ok())
            .unwrap_or_default()
    }

    pub fn record_playback(
        &self,
        torrent_id: Option<&str>,
        file_index: Option<usize>,
        title: &str,
        source_path: Option<&str>,
        position: f64,
        duration: f64,
    ) -> Result<i64> {
        let Some(db) = &self.db else {
            return Ok(now_unix());
        };
        db.record_playback(
            torrent_id,
            file_index,
            title,
            source_path,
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
        let Some(db) = &self.db else {
            return Ok(now_unix());
        };
        db.record_playback_with_fallback(
            torrent_id,
            file_index,
            title,
            source_path,
            fallback_path,
            position,
            duration,
        )
    }

    pub fn history(&self, limit: usize) -> Vec<HistoryEntry> {
        self.db
            .as_ref()
            .and_then(|db| db.list_history(limit).ok())
            .unwrap_or_default()
    }

    pub fn remove_history(&self, id: i64) -> Result<()> {
        if let Some(db) = &self.db {
            db.remove_history(id)?;
        }
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        if let Some(db) = &self.db {
            db.clear_history()?;
        }
        Ok(())
    }

    pub fn history_for(&self, torrent_id: &str, file_index: usize) -> Option<HistoryEntry> {
        self.db
            .as_ref()
            .and_then(|db| {
                db.find_history_for_torrent_file(torrent_id, file_index)
                    .ok()
            })
            .flatten()
    }
}

/// Statuses that indicate a download is eligible to run.
pub fn should_resume(status: TorrentStatus) -> bool {
    matches!(status, TorrentStatus::Queued | TorrentStatus::Downloading)
}

/// How close to the end a stored position counts as "finished".
pub const FINISHED_MARGIN_SECS: f64 = 3.0;

/// Where playback should start for a stored position, or `None` to start from
/// the beginning. A position at the very end means the item was finished, so
/// replaying it starts over instead of dropping straight back at the credits.
/// Unknown duration (streams that never reported one) keeps the old behaviour.
pub fn resume_position(position: f64, duration: f64) -> Option<f64> {
    if position <= 0.5 {
        return None;
    }
    if duration > 0.0 && position >= duration - FINISHED_MARGIN_SECS {
        return None;
    }
    Some(position)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_position_skips_the_start_and_finished_media() {
        assert_eq!(resume_position(0.0, 100.0), None);
        assert_eq!(resume_position(0.4, 100.0), None, "start of the media");
        assert_eq!(resume_position(30.0, 100.0), Some(30.0));
        assert_eq!(
            resume_position(100.0, 100.0),
            None,
            "a finished item replays from the beginning"
        );
        assert_eq!(
            resume_position(98.0, 100.0),
            None,
            "the last few seconds count as finished"
        );
        assert_eq!(
            resume_position(96.0, 100.0),
            Some(96.0),
            "more than the margin before the end still resumes"
        );
        assert_eq!(
            resume_position(90.0, 100.0),
            Some(90.0),
            "ten seconds before the end still resumes"
        );
        assert_eq!(
            resume_position(1.0, 6.0),
            Some(1.0),
            "a short clip paused early still resumes"
        );
        assert_eq!(
            resume_position(5.9, 6.0),
            None,
            "a short clip that finished replays from the start"
        );
        assert_eq!(
            resume_position(30.0, 0.0),
            Some(30.0),
            "unknown duration keeps resuming"
        );
    }
}
