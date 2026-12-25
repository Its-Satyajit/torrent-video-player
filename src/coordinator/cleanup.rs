//! Ownership-verified managed download cleanup.
//!
//! Cleanup never uses recursive deletion or librqbit's `delete_files` path:
//! it removes only individually tracked files whose ownership record still
//! verifies, after checking that playback, restoration, downloads and
//! shutdown do not depend on them.

use super::{AppCoordinator, PlaybackIdentity};
use crate::core::state::{TorrentStatus, now_unix};
use crate::logging::log;
use crate::persistence::managed_downloads::ManagedDownloadRecord;
use crate::torrent::ownership::{DeleteOutcome, FileFingerprint, delete_owned_file};

impl AppCoordinator {
    /// Rebuild the in-memory set of torrents whose managed files are cleaned.
    pub(crate) fn refresh_cleaned_torrents(&mut self) {
        let Some(db) = self.library.db().cloned() else {
            return;
        };
        let Ok(records) = db.list_managed_downloads() else {
            return;
        };
        let mut cleaned: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut has_uncleaned: std::collections::HashSet<String> = std::collections::HashSet::new();
        for record in &records {
            if record.cleaned_at.is_some() {
                cleaned.insert(record.info_hash.clone());
            } else {
                has_uncleaned.insert(record.info_hash.clone());
            }
        }
        for hash in has_uncleaned {
            cleaned.remove(&hash);
        }
        self.state.cleaned_torrents = cleaned;
    }

    pub(crate) fn is_torrent_cleaned(&self, info_hash: &str) -> bool {
        self.state.cleaned_torrents.contains(info_hash)
    }

    /// True when the saved torrent was fully cleaned according to the
    /// ownership table (used to skip startup auto-restore).
    pub(crate) fn saved_torrent_is_cleaned(
        &self,
        info_hash: &str,
        selected_files: &[usize],
    ) -> bool {
        let Some(db) = self.library.db() else {
            return false;
        };
        db.torrent_fully_cleaned(info_hash, selected_files)
            .unwrap_or(false)
    }

    /// Refresh the stored fingerprint of files the engine finished writing.
    /// Does not accept a replaced file: device/inode must still match.
    pub(crate) fn refresh_managed_fingerprints(&mut self, info_hash: &str) {
        let Some(db) = self.library.db().cloned() else {
            return;
        };
        let Ok(records) = db.list_managed_downloads_for(info_hash) else {
            return;
        };
        let now = now_unix();
        for record in records {
            if record.ownership_verified && record.cleaned_at.is_none() {
                let path = std::path::Path::new(&record.managed_file_path);
                if let Ok(meta) = std::fs::symlink_metadata(path)
                    && meta.is_file()
                {
                    let fp = FileFingerprint::from_metadata(&meta);
                    let _ = db.refresh_managed_download_fingerprint(
                        &record.info_hash,
                        record.file_index,
                        fp.size,
                        fp.mtime_ns,
                        fp.dev,
                        fp.ino,
                        now,
                    );
                }
            }
        }
    }

    /// Why this torrent must not be cleaned right now, if any.
    fn cleanup_block_reason(&self, info_hash: &str) -> Option<&'static str> {
        if self.state.settings.keep_downloaded_files {
            return Some("keep downloaded files is enabled");
        }
        if self.shutdown_done {
            return Some("application is shutting down");
        }
        if let Some(PlaybackIdentity::Torrent { id, .. }) = &self.playback_identity {
            let matches = id == info_hash
                || self
                    .state
                    .torrent(id)
                    .is_some_and(|t| t.info_hash == info_hash);
            if matches {
                return Some("active playback");
            }
        }
        if self
            .state
            .restoring_torrents
            .values()
            .any(|hash| hash == info_hash)
        {
            return Some("torrent restoration in progress");
        }
        if self.playback_download_targets().iter().any(|id| {
            id == info_hash
                || self
                    .state
                    .torrent(id)
                    .is_some_and(|t| t.info_hash == info_hash)
        }) {
            return Some("playback download or prefetch in progress");
        }
        if self
            .pending_restores
            .values()
            .any(|restore| restore.info_hash == info_hash)
        {
            return Some("library restore in progress");
        }
        if self
            .pending
            .values()
            .any(|pending| pending.provisional_id == info_hash)
        {
            return Some("torrent metadata resolution in progress");
        }
        None
    }

    /// Run the automatic cleanup pass. Idempotent: cleaned and missing files
    /// settle to the same cleaned state, and failures keep their records.
    pub(crate) fn cleanup_managed_downloads(&mut self, trigger: &str) {
        if self.state.settings.keep_downloaded_files || self.shutdown_done {
            return;
        }
        let Some(db) = self.library.db().cloned() else {
            return;
        };
        let Ok(records) = db.list_managed_downloads() else {
            return;
        };
        // Group un-cleaned records by torrent, preserving deterministic order.
        let mut hashes: Vec<String> = Vec::new();
        for record in &records {
            if record.cleaned_at.is_none()
                && record.ownership_verified
                && !hashes.contains(&record.info_hash)
            {
                hashes.push(record.info_hash.clone());
            }
        }
        for hash in hashes {
            if let Some(reason) = self.cleanup_block_reason(&hash) {
                log(
                    "cleanup",
                    format!("skip info_hash={hash} trigger={trigger} reason={reason}"),
                );
                continue;
            }
            // Only completed torrents are eligible; this also excludes
            // active downloads and prefetching.
            let Some(view) = self
                .state
                .torrents
                .iter()
                .find(|t| t.info_hash == hash)
                .cloned()
            else {
                continue;
            };
            if !matches!(view.status, TorrentStatus::Completed) {
                log(
                    "cleanup",
                    format!(
                        "skip info_hash={hash} trigger={trigger} reason=status {:?}",
                        view.status
                    ),
                );
                continue;
            }
            let group: Vec<ManagedDownloadRecord> = records
                .iter()
                .filter(|r| r.info_hash == hash && r.cleaned_at.is_none() && r.ownership_verified)
                .cloned()
                .collect();
            if group.is_empty() {
                continue;
            }
            // Verify every selected ownership-recorded file finished writing
            // (when the engine handle is still alive).
            let engine_present = self.manager.handle(&view.id).is_some();
            if engine_present {
                let incomplete = group
                    .iter()
                    .any(|record| !self.manager.is_file_complete(&view.id, record.file_index));
                if incomplete {
                    log(
                        "cleanup",
                        format!("skip info_hash={hash} trigger={trigger} reason=file incomplete"),
                    );
                    continue;
                }
            }
            let now = now_unix();
            // Never refresh fingerprints here: the record captured when the
            // engine finished writing is the authority, so a file modified or
            // replaced afterwards cannot become trusted just because cleanup
            // ran. Mark the attempt before touching the filesystem so a crash is
            // recoverable. Then detach the engine handle without deleting any
            // files through librqbit.
            for record in &group {
                let _ = db.mark_managed_cleanup_started(record.id, now);
            }
            if engine_present && let Err(e) = self.manager.remove_torrent(&view.id, false) {
                log(
                    "cleanup",
                    format!("failed to detach engine handle info_hash={hash}: {e}"),
                );
                for record in &group {
                    let _ = db.clear_managed_cleanup_started(record.id, now);
                }
                continue;
            }
            let fresh_records = db.list_managed_downloads_for(&hash).unwrap_or_default();
            for record in &group {
                let fresh = fresh_records
                    .iter()
                    .find(|r| r.id == record.id)
                    .cloned()
                    .unwrap_or_else(|| record.clone());
                match delete_owned_file(&fresh) {
                    DeleteOutcome::AlreadyMissing | DeleteOutcome::Deleted => {
                        let _ = db.mark_managed_download_cleaned(fresh.id, now_unix());
                        log(
                            "cleanup",
                            format!(
                                "cleaned info_hash={} file_index={} path={} trigger={trigger}",
                                fresh.info_hash, fresh.file_index, fresh.managed_file_path
                            ),
                        );
                    }
                    DeleteOutcome::Refused(reason) => {
                        let _ = db.clear_managed_cleanup_started(fresh.id, now_unix());
                        log(
                            "cleanup",
                            format!(
                                "refused info_hash={} file_index={} path={} reason={reason}",
                                fresh.info_hash, fresh.file_index, fresh.managed_file_path
                            ),
                        );
                    }
                    DeleteOutcome::Failed(error) => {
                        let _ = db.clear_managed_cleanup_started(fresh.id, now_unix());
                        log(
                            "cleanup",
                            format!(
                                "failed info_hash={} file_index={} path={} error={error}",
                                fresh.info_hash, fresh.file_index, fresh.managed_file_path
                            ),
                        );
                        self.state.error(format!(
                            "Could not remove downloaded file ({}): {error}. The library entry was kept.",
                            view.name
                        ));
                    }
                }
            }
        }
        self.refresh_cleaned_torrents();
    }

    /// Recover cleanup operations interrupted by a previous shutdown/crash.
    /// With keep enabled nothing is deleted; stale markers are cleared.
    pub(crate) fn recover_managed_cleanup(&mut self) {
        let Some(db) = self.library.db().cloned() else {
            return;
        };
        let Ok(interrupted) = db.list_interrupted_cleanups() else {
            return;
        };
        let now = now_unix();
        for record in interrupted {
            if self.state.settings.keep_downloaded_files {
                let _ = db.clear_managed_cleanup_started(record.id, now);
                continue;
            }
            if let Some(reason) = self.cleanup_block_reason(&record.info_hash) {
                log(
                    "cleanup",
                    format!(
                        "deferring interrupted cleanup info_hash={} reason={reason}",
                        record.info_hash
                    ),
                );
                continue;
            }
            let fresh = record.clone();
            match delete_owned_file(&fresh) {
                DeleteOutcome::AlreadyMissing | DeleteOutcome::Deleted => {
                    let _ = db.mark_managed_download_cleaned(fresh.id, now);
                    log(
                        "cleanup",
                        format!(
                            "recovered interrupted cleanup info_hash={} file_index={}",
                            fresh.info_hash, fresh.file_index
                        ),
                    );
                }
                DeleteOutcome::Refused(reason) => {
                    let _ = db.clear_managed_cleanup_started(fresh.id, now);
                    log(
                        "cleanup",
                        format!(
                            "interrupted cleanup refused info_hash={} reason={reason}",
                            fresh.info_hash
                        ),
                    );
                }
                DeleteOutcome::Failed(error) => {
                    let _ = db.clear_managed_cleanup_started(fresh.id, now);
                    log(
                        "cleanup",
                        format!(
                            "interrupted cleanup failed info_hash={} error={error}",
                            fresh.info_hash
                        ),
                    );
                    self.state.error(format!(
                        "Could not finish an interrupted file cleanup: {error}"
                    ));
                }
            }
        }
        self.refresh_cleaned_torrents();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinator::{AppCoordinator, PendingRestore};
    use crate::core::state::{DownloadStats, TorrentFileEntry, TorrentView};
    use crate::media::inspect::Inspection;
    use crate::media::kinds::MediaRules;
    use crate::media::model::MediaItem;
    use crate::torrent::ownership::FileFingerprint;
    use std::fs::OpenOptions;
    use std::path::Path;

    fn coordinator(tmp: &tempfile::TempDir) -> AppCoordinator {
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        coord.state.settings.download_dir = tmp.path().join("downloads");
        coord
    }

    fn owned_file(
        coord: &AppCoordinator,
        name: &str,
        hash: &str,
        file_index: usize,
    ) -> std::path::PathBuf {
        let root = coord.state.settings.download_dir.clone();
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join(name);
        let file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        // Simulate the engine writing the completed payload before completion
        // is observed and the fingerprint refreshed.
        use std::io::Write;
        let mut file = file;
        file.write_all(&[7u8; 100]).unwrap();
        file.flush().unwrap();
        let fp = FileFingerprint::of_file(&file).unwrap();
        drop(file);
        let db = coord.library.db().unwrap().clone();
        db.record_managed_download_created(
            hash,
            file_index,
            &std::fs::canonicalize(&root).unwrap().to_string_lossy(),
            name,
            &std::fs::canonicalize(&path).unwrap().to_string_lossy(),
            fp.size,
            fp.mtime_ns,
            fp.dev,
            fp.ino,
            now_unix(),
        )
        .unwrap();
        path
    }

    fn torrent_view(
        coord: &AppCoordinator,
        hash: &str,
        name: &str,
        status: TorrentStatus,
    ) -> TorrentView {
        TorrentView {
            id: hash.to_string(),
            info_hash: hash.to_string(),
            name: name.to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{hash}"),
            source_engine: None,
            download_dir: coord.state.settings.download_dir.clone(),
            status,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: "Movie.2020.1080p.mkv".to_string(),
                size: 100,
                selected: true,
                is_video: true,
            }],
            selected_file: Some(0),
            stats: DownloadStats {
                total_bytes: 100,
                progress_bytes: 100,
                finished: true,
                ..Default::default()
            },
            error: None,
            added_at: 1,
            updated_at: 1,
        }
    }

    fn media_item(hash: &str) -> MediaItem {
        let files = vec![crate::media::MediaFile::new(0, "Movie.2020.1080p.mkv", 100)];
        let inspection =
            Inspection::from_files(hash, "Movie.2020.1080p", &files, &MediaRules::default());
        MediaItem::from_inspection(&inspection, hash).remove(0)
    }

    #[test]
    fn completed_owned_file_is_cleaned_and_library_records_survive() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-clean";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord.state.upsert_torrent(torrent_view(
            &coord,
            hash,
            "Movie 2020",
            TorrentStatus::Completed,
        ));
        coord.persist_torrent(hash);
        let db = coord.library.db().unwrap().clone();
        db.save_media_item(&media_item(hash)).unwrap();
        coord
            .library
            .record_playback(None, None, "Movie", Some("/local/other.mkv"), 30.0, 100.0)
            .unwrap();

        coord.cleanup_managed_downloads("test");

        assert!(!path.exists(), "owned completed file is removed");
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        assert!(record.cleaned_at.is_some());
        assert!(record.cleanup_started_at.is_none());
        // Library entry, artwork metadata and watch history survive.
        let items = db.load_media_items().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Movie");
        assert_eq!(coord.library.history(10).len(), 1);
        assert!(coord.is_torrent_cleaned(hash));
        // Torrent row/identity is retained for the library.
        assert!(coord.library.has_torrent(hash));
    }

    #[test]
    fn active_download_is_not_cleaned() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-active";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord.state.upsert_torrent(torrent_view(
            &coord,
            hash,
            "Active",
            TorrentStatus::Downloading,
        ));

        coord.cleanup_managed_downloads("test");
        assert!(path.exists());
        let record = coord
            .library
            .db()
            .unwrap()
            .list_managed_downloads_for(hash)
            .unwrap()
            .remove(0);
        assert!(record.cleaned_at.is_none());
    }

    #[test]
    fn active_playback_restoration_and_shutdown_block_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-playing";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord.state.upsert_torrent(torrent_view(
            &coord,
            hash,
            "Playing",
            TorrentStatus::Completed,
        ));

        // Active playback.
        coord.playback_identity = Some(PlaybackIdentity::Torrent {
            id: hash.to_string(),
            file_index: 0,
            title: "Playing".into(),
        });
        coord.cleanup_managed_downloads("test");
        assert!(path.exists());
        coord.playback_identity = None;

        // Restoration in progress.
        coord
            .state
            .restoring_torrents
            .insert("req-restore".to_string(), hash.to_string());
        coord.cleanup_managed_downloads("test");
        assert!(path.exists());
        coord.state.restoring_torrents.remove("req-restore");

        // Pending library restore.
        coord.pending_restores.insert(
            "req-restore".to_string(),
            PendingRestore {
                info_hash: hash.to_string(),
                file_index: 0,
                autoplay: true,
                start_position: None,
            },
        );
        coord.cleanup_managed_downloads("test");
        assert!(path.exists());
        coord.pending_restores.remove("req-restore");

        // Shutting down.
        coord.shutdown_done = true;
        coord.cleanup_managed_downloads("test");
        assert!(path.exists());
    }

    #[test]
    fn keep_setting_prevents_cleanup_and_disabling_restores_eligibility() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-keep";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord
            .state
            .upsert_torrent(torrent_view(&coord, hash, "Keep", TorrentStatus::Completed));
        coord.state.settings.keep_downloaded_files = true;
        coord.cleanup_managed_downloads("test");
        assert!(path.exists(), "keep enabled must never delete");

        coord.state.settings.keep_downloaded_files = false;
        coord.cleanup_managed_downloads("test");
        assert!(!path.exists(), "disabling keep makes file eligible again");
    }

    #[test]
    fn replaced_file_refuses_cleanup_and_keeps_library_and_can_retry() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-replace";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord.state.upsert_torrent(torrent_view(
            &coord,
            hash,
            "Replace",
            TorrentStatus::Completed,
        ));
        let db = coord.library.db().unwrap().clone();
        db.save_media_item(&media_item(hash)).unwrap();
        // A different process replaces the file behind the record.
        std::fs::write(&path, b"someone else's replacement file").unwrap();

        coord.cleanup_managed_downloads("test");
        assert!(path.exists(), "fingerprint mismatch must refuse deletion");
        assert_eq!(db.load_media_items().unwrap().len(), 1);

        // Retry after the file owner is gone again: restoring the exact record
        // fingerprint is not possible, so remove the record after user delete;
        // a fresh claim for a new app-created file can then be cleaned.
        std::fs::remove_file(&path).unwrap();
        coord.cleanup_managed_downloads("test");
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        assert!(
            record.cleaned_at.is_some(),
            "missing file settles as cleaned"
        );
        assert_eq!(db.load_media_items().unwrap().len(), 1);
    }

    #[test]
    fn interrupted_cleanup_recovers_after_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-crash";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        coord.state.upsert_torrent(torrent_view(
            &coord,
            hash,
            "Crash",
            TorrentStatus::Completed,
        ));
        let db = coord.library.db().unwrap().clone();
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        db.mark_managed_cleanup_started(record.id, 50).unwrap();
        assert_eq!(db.list_interrupted_cleanups().unwrap().len(), 1);

        coord.recover_managed_cleanup();
        assert!(!path.exists());
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        assert!(record.cleaned_at.is_some());
        assert!(record.cleanup_started_at.is_none());
    }

    #[test]
    fn recovery_with_keep_enabled_never_deletes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-crash-keep";
        let path = owned_file(&coord, "Movie.2020.1080p.mkv", hash, 0);
        let db = coord.library.db().unwrap().clone();
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        db.mark_managed_cleanup_started(record.id, 50).unwrap();
        coord.state.settings.keep_downloaded_files = true;

        coord.recover_managed_cleanup();
        assert!(path.exists());
        let record = db.list_managed_downloads_for(hash).unwrap().remove(0);
        assert!(record.cleaned_at.is_none());
        assert!(record.cleanup_started_at.is_none());
    }

    #[test]
    fn startup_skips_restoring_cleaned_torrents_and_cleans_nothing_twice() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::create_dir_all(&download_dir).unwrap();
        let db_path = data_dir.join("library.sqlite3");
        let (hash, path) = {
            let db = std::sync::Arc::new(crate::persistence::Database::open(&db_path).unwrap());
            let dbg = db.as_ref();
            let relative = "Movie.2020.1080p.mkv";
            let abs = download_dir.join(relative);
            std::fs::write(&abs, b"").unwrap();
            let fp = FileFingerprint::from_metadata(&std::fs::metadata(&abs).unwrap());
            dbg.record_managed_download_created(
                "hash-startup",
                0,
                &std::fs::canonicalize(&download_dir)
                    .unwrap()
                    .to_string_lossy(),
                relative,
                &std::fs::canonicalize(&abs).unwrap().to_string_lossy(),
                fp.size,
                fp.mtime_ns,
                fp.dev,
                fp.ino,
                1,
            )
            .unwrap();
            let record = dbg
                .list_managed_downloads_for("hash-startup")
                .unwrap()
                .remove(0);
            dbg.mark_managed_download_cleaned(record.id, 2).unwrap();
            std::fs::remove_file(&abs).unwrap();
            dbg.save_torrent(
                "hash-startup",
                "magnet:?xt=urn:btih:hash-startup",
                None,
                "Movie.2020.1080p",
                &download_dir.to_string_lossy(),
                "completed",
                Some(0),
                0,
                &[(0, relative.to_string(), 100, true, true)],
                1,
                1,
            )
            .unwrap();
            ("hash-startup", abs)
        };
        let coord = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
        assert!(!path.exists());
        assert!(coord.state.cleaned_torrents.contains(hash));
        assert!(
            coord.pending.is_empty(),
            "cleaned torrent was not auto-restored"
        );
    }

    #[test]
    fn cleaned_item_restore_queues_autoplay_using_saved_origin() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-cleaned-item";
        let db_path_item = media_item(hash);
        coord.state.media_items.push(db_path_item.clone());
        let mut view = torrent_view(&coord, hash, "Movie", TorrentStatus::Completed);
        view.source_reference = format!("magnet:?xt=urn:btih:{}", "e".repeat(40));
        coord.state.upsert_torrent(view.clone());
        coord.state.cleaned_torrents.insert(hash.to_string());
        let _ = Path::new(".");

        coord.restore_cleaned_torrent_for_playback(&view, 0, Some(42.0));
        let restore = coord
            .pending_restores
            .values()
            .find(|restore| restore.info_hash == hash)
            .expect("restore queued");
        assert!(restore.autoplay);
        assert_eq!(restore.file_index, 0);
        assert_eq!(restore.start_position, Some(42.0));
        assert!(!coord.state.cleaned_torrents.contains(hash));
        // The library entry is not removed by a restore request.
        assert!(coord.state.media_items.iter().any(|i| i.info_hash == hash));
    }
    #[test]
    fn prefetched_episode_is_not_cleaned_until_playback_downloads_stop() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord = coordinator(&tmp);
        let hash = "hash-prefetch";
        let path = owned_file(&coord, "Next.2020.1080p.mkv", hash, 0);
        coord
            .state
            .upsert_torrent(torrent_view(&coord, hash, "Next", TorrentStatus::Completed));
        coord.set_prefetch_for_test(hash, 0);

        coord.cleanup_managed_downloads("download completed");
        assert!(path.exists(), "prefetched torrent stays on disk");

        coord.playback_downloads_stopped();
        coord.cleanup_managed_downloads("player closed");
        assert!(!path.exists(), "prefetch is eligible once stopped");
    }
}
