use crate::core::errors::{AppError, Result};
use crate::core::events::{AppEvent, FailureEventGuard};
use crate::core::state::{DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView, now_unix};
use crate::torrent::metadata::TorrentInput;
use crate::torrent::ownership::ManagedFileTracker;
use crate::torrent::session::{AddTorrentParams, AddedTorrent, SessionConfig, TorrentSession};
use crate::torrent::stats::stats_to_view;
use librqbit::{TorrentStats, TorrentStatsState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

struct ManagerInner {
    session: TorrentSession,
    handles: Mutex<HashMap<String, std::sync::Arc<librqbit::ManagedTorrent>>>,
}

#[derive(Clone)]
pub struct TorrentManager {
    inner: Arc<ManagerInner>,
}

impl TorrentManager {
    pub fn new(config: SessionConfig) -> Result<Self> {
        Self::with_tracker(config, None)
    }

    pub fn with_tracker(
        config: SessionConfig,
        tracker: Option<Arc<dyn ManagedFileTracker>>,
    ) -> Result<Self> {
        let session = TorrentSession::new_with_tracker(config, tracker)?;
        Ok(Self {
            inner: Arc::new(ManagerInner {
                session,
                handles: Mutex::new(HashMap::new()),
            }),
        })
    }

    /// Cap the whole session's download rate (`None` = uncapped).
    pub fn set_download_limit_bps(&self, bps: Option<u64>) {
        self.session().set_download_limit_bps(bps);
    }

    /// The session-wide download cap currently in force, in bytes per second.
    pub fn download_limit_bps(&self) -> Option<u64> {
        self.session()
            .session()
            .ratelimits
            .get_download_bps()
            .map(|bps| u64::from(bps.get()))
    }

    pub fn session(&self) -> &TorrentSession {
        &self.inner.session
    }

    pub fn register(&self, handle: std::sync::Arc<librqbit::ManagedTorrent>) -> String {
        let id = handle.info_hash().as_string();
        if let Ok(mut handles) = self.inner.handles.lock() {
            handles.insert(id.clone(), handle);
        }
        id
    }

    pub fn handle(&self, id: &str) -> Option<std::sync::Arc<librqbit::ManagedTorrent>> {
        self.inner
            .handles
            .lock()
            .ok()
            .and_then(|h| h.get(id).cloned())
    }

    pub fn ids(&self) -> Vec<String> {
        self.inner
            .handles
            .lock()
            .map(|h| h.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub async fn add_torrent_async(
        &self,
        input: &TorrentInput,
        download_dir: &Path,
        params: AddTorrentParams,
    ) -> Result<AddedTorrent> {
        let added = self
            .inner
            .session
            .add_paused(input, download_dir, params)
            .await?;
        self.register(added.handle.clone());
        Ok(added)
    }

    pub fn add_torrent_blocking(
        &self,
        input: &TorrentInput,
        download_dir: &Path,
        params: AddTorrentParams,
    ) -> Result<AddedTorrent> {
        let manager = self.clone();
        let input = input.clone();
        let download_dir = download_dir.to_path_buf();
        self.inner.session.block_on(async move {
            manager
                .add_torrent_async(&input, &download_dir, params)
                .await
        })
    }

    /// Spawn metadata resolution on the torrent runtime and report through events.
    pub fn spawn_resolve(
        &self,
        request_id: String,
        input: TorrentInput,
        source_reference: String,
        download_dir: PathBuf,
        params: AddTorrentParams,
        events: Sender<AppEvent>,
    ) {
        let manager = self.clone();
        let session = self.inner.session.clone();
        let runtime = session.runtime_handle();
        runtime.spawn(async move {
            let failure_request_id = request_id.clone();
            let failure_reference = source_reference.clone();
            let mut guard =
                FailureEventGuard::new(events.clone(), move || AppEvent::TorrentResolveFailed {
                    request_id: failure_request_id,
                    reference: failure_reference,
                    error: "Torrent resolution failed unexpectedly".to_string(),
                });
            let _ = events.send(AppEvent::TorrentResolveStarted {
                request_id: request_id.clone(),
                reference: source_reference.clone(),
                download_dir: download_dir.clone(),
            });
            match manager
                .add_torrent_async(&input, &download_dir, params)
                .await
            {
                Ok(added) => {
                    let id = added.info_hash.clone();
                    let _ = events.send(AppEvent::TorrentMetadataResolved {
                        request_id,
                        id,
                        info_hash: added.info_hash,
                        name: added.name,
                        source_reference,
                        download_dir: added.download_dir,
                        files: added.files,
                        total_size: added.total_size,
                        added_at: now_unix(),
                    });
                }
                Err(error) => {
                    let _ = events.send(AppEvent::TorrentResolveFailed {
                        request_id,
                        reference: source_reference,
                        error: error.to_string(),
                    });
                }
            }
            guard.disarm();
        });
    }

    pub fn select_file(&self, id: &str, file_index: usize) -> Result<()> {
        self.select_files(id, &[file_index])
    }

    pub fn select_files(&self, id: &str, file_indices: &[usize]) -> Result<()> {
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        self.inner
            .session
            .block_on(self.inner.session.update_only_files(&handle, file_indices))
    }

    pub fn start_download(&self, id: &str) -> Result<()> {
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        self.inner
            .session
            .block_on(self.inner.session.unpause(&handle))
    }

    pub fn pause_download(&self, id: &str) -> Result<()> {
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        self.inner
            .session
            .block_on(self.inner.session.pause(&handle))
    }

    pub fn remove_torrent(&self, id: &str, delete_files: bool) -> Result<()> {
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        self.inner
            .session
            .block_on(self.inner.session.delete(&handle, delete_files))?;
        if let Ok(mut handles) = self.inner.handles.lock() {
            handles.remove(id);
        }
        Ok(())
    }

    pub fn stats(&self, id: &str) -> Option<TorrentStats> {
        self.handle(id).map(|h| h.stats())
    }

    pub fn status_and_stats(&self, id: &str) -> Option<(TorrentStatus, DownloadStats)> {
        let handle = self.handle(id)?;
        let stats = handle.stats();
        let awaiting_selection = handle.only_files().is_some_and(|files| files.is_empty());
        let status = match stats.state {
            TorrentStatsState::Initializing { paused } => {
                if paused {
                    TorrentStatus::Paused
                } else {
                    TorrentStatus::ResolvingMetadata
                }
            }
            TorrentStatsState::Paused => {
                if stats.finished {
                    TorrentStatus::Completed
                } else {
                    TorrentStatus::Paused
                }
            }
            TorrentStatsState::Live => {
                if stats.finished {
                    TorrentStatus::Completed
                } else {
                    TorrentStatus::Downloading
                }
            }
            TorrentStatsState::Error => TorrentStatus::Failed,
        };
        let mut view = stats_to_view(&stats);
        if awaiting_selection && matches!(status, TorrentStatus::Paused | TorrentStatus::Completed)
        {
            view.finished = false;
            return Some((TorrentStatus::AwaitingSelection, view));
        }
        Some((status, view))
    }

    pub fn is_file_complete(&self, id: &str, file_index: usize) -> bool {
        self.handle(id)
            .map(|h| {
                h.stats()
                    .file_progress
                    .get(file_index)
                    .copied()
                    .unwrap_or(0)
                    >= h.with_metadata(|m| m.file_infos.get(file_index).map(|f| f.len).unwrap_or(0))
                        .unwrap_or(0)
            })
            .unwrap_or(false)
    }

    pub fn output_path(&self, id: &str, file_index: usize) -> Option<PathBuf> {
        let handle = self.handle(id)?;
        handle
            .with_metadata(|m| {
                let info = m.file_infos.get(file_index)?;
                Some(handle.output_folder().join(&info.relative_filename))
            })
            .ok()
            .flatten()
    }

    /// Retrieve the complete bytes of one small file (artwork or subtitle)
    /// through the existing engine. Selects only that file in addition to
    /// whatever was already selected, starts the download, streams the bytes
    /// and restores the previous selection/pause state when the torrent had
    /// no selected files beforehand (so inspection never leaves an
    /// awaiting-selection torrent downloading).
    pub async fn fetch_file_bytes(
        &self,
        id: &str,
        file_index: usize,
        max_bytes: u64,
        timeout: std::time::Duration,
    ) -> Result<Vec<u8>> {
        use tokio::io::AsyncReadExt;
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        let len = handle
            .with_metadata(|m| {
                m.file_infos.get(file_index).map(|f| f.len).ok_or_else(|| {
                    AppError::InvalidInput(format!("file index {file_index} out of range"))
                })
            })
            .map_err(|e| AppError::Torrent(format!("metadata unavailable: {e:#}")))??;
        if len > max_bytes {
            return Err(AppError::InvalidInput(format!(
                "file is too large to fetch ({len} bytes, limit {max_bytes})"
            )));
        }
        let before = handle.only_files().unwrap_or_default();
        let restore_empty = before.is_empty();
        let mut selection = before.clone();
        if !selection.contains(&file_index) {
            selection.push(file_index);
        }
        self.inner
            .session
            .update_only_files(&handle, &selection)
            .await?;
        self.inner.session.unpause(&handle).await?;

        let handle_for_read = handle.clone();
        let read_result = tokio::time::timeout(timeout, async {
            let stream = handle_for_read
                .stream(file_index)
                .await
                .map_err(|e| AppError::Torrent(format!("failed to open file stream: {e:#}")))?;
            let mut reader = stream;
            let mut bytes = Vec::with_capacity(len as usize);
            reader
                .read_to_end(&mut bytes)
                .await
                .map_err(|e| AppError::Torrent(format!("failed to read file: {e}")))?;
            if bytes.len() as u64 != len {
                return Err(AppError::Torrent(format!(
                    "short read: expected {len} bytes, got {}",
                    bytes.len()
                )));
            }
            Ok(bytes)
        })
        .await
        .map_err(|_| {
            AppError::Torrent(format!(
                "timed out after {timeout:?} fetching file {file_index}"
            ))
        })?;

        if restore_empty {
            let _ = self.inner.session.update_only_files(&handle, &[]).await;
            let _ = self.inner.session.pause(&handle).await;
        }
        read_result
    }

    pub fn fetch_file_bytes_blocking(
        &self,
        id: &str,
        file_index: usize,
        max_bytes: u64,
        timeout: std::time::Duration,
    ) -> Result<Vec<u8>> {
        let manager = self.clone();
        let id = id.to_string();
        self.inner.session.block_on(async move {
            manager
                .fetch_file_bytes(&id, file_index, max_bytes, timeout)
                .await
        })
    }

    /// Open a torrent file as a `VideoSource` usable by the mpv protocol layer.
    pub async fn open_video_source(
        &self,
        id: &str,
        file_index: usize,
        label: String,
    ) -> Result<(std::sync::Arc<dyn crate::streaming::VideoSource>, u64)> {
        let handle = self
            .handle(id)
            .ok_or_else(|| AppError::TorrentNotFound(id.to_string()))?;
        let len = handle
            .with_metadata(|m| {
                m.file_infos.get(file_index).map(|f| f.len).ok_or_else(|| {
                    AppError::InvalidInput(format!("file index {file_index} out of range"))
                })
            })
            .map_err(|e| AppError::Torrent(format!("metadata unavailable: {e:#}")))??;
        let stream = handle
            .stream(file_index)
            .await
            .map_err(|e| AppError::Torrent(format!("failed to open torrent stream: {e:#}")))?;
        let source: std::sync::Arc<dyn crate::streaming::VideoSource> = std::sync::Arc::new(
            crate::streaming::TorrentVideoSource::new(stream, len, label),
        );
        Ok((source, len))
    }

    pub fn open_video_source_blocking(
        &self,
        id: &str,
        file_index: usize,
        label: String,
    ) -> Result<(std::sync::Arc<dyn crate::streaming::VideoSource>, u64)> {
        let manager = self.clone();
        let id = id.to_string();
        self.inner
            .session
            .block_on(async move { manager.open_video_source(&id, file_index, label).await })
    }

    pub fn file_entries(&self, id: &str) -> Option<Vec<TorrentFileEntry>> {
        let handle = self.handle(id)?;
        handle
            .with_metadata(|m| {
                let files: Vec<(PathBuf, u64)> = m
                    .file_infos
                    .iter()
                    .map(|fi| (fi.relative_filename.clone(), fi.len))
                    .collect();
                crate::torrent::files::build_file_entries(&files).ok()
            })
            .ok()
            .flatten()
    }

    pub fn to_view(
        &self,
        id: &str,
        source_reference: &str,
        download_dir: Option<PathBuf>,
        added_at: i64,
    ) -> Option<TorrentView> {
        let handle = self.handle(id)?;
        let name = handle
            .name()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Unnamed torrent".to_string());
        let mut files = self.file_entries(id).unwrap_or_default();
        let (mut status, stats) = self.status_and_stats(id)?;
        let only_files = handle.only_files().unwrap_or_default();
        for file in &mut files {
            file.selected = only_files.contains(&file.file_index);
        }
        let selected_file = only_files.first().copied();
        if status == TorrentStatus::Paused && selected_file.is_none() {
            status = TorrentStatus::AwaitingSelection;
        }
        let dir = download_dir.unwrap_or_else(|| handle.output_folder().to_path_buf());
        Some(TorrentView {
            id: id.to_string(),
            info_hash: id.to_string(),
            name,
            source_reference: source_reference.to_string(),
            source_engine: None,
            download_dir: dir,
            status,
            priority: 0,
            files,
            selected_file,
            stats,
            error: None,
            added_at,
            updated_at: now_unix(),
        })
    }
}
