use crate::core::state::TorrentFileEntry;
use crate::media::inspect::Inspection;
use crate::media::{ArtworkType, VideoCategory};
use crate::search::{EngineReport, SearchResult};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// Which plugin operation produced a [`AppEvent::SearchPluginsChanged`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginOp {
    /// Manual reload of installed plugin files from disk.
    Refresh,
    /// Manual check for newer URL-installed plugin versions.
    CheckUpdates,
    /// Install, remove, toggle, or single-plugin update.
    Management,
    /// Silent background reload (startup, runtime recheck): never clears a
    /// user-started busy flag.
    Background,
}

/// Events sent from background workers (Tokio runtime, mpv event thread) to
/// the UI coordinator. The UI never assumes state from button clicks.
#[derive(Clone, Debug)]
pub enum AppEvent {
    TorrentResolveStarted {
        request_id: String,
        reference: String,
        download_dir: std::path::PathBuf,
    },
    TorrentMetadataResolved {
        request_id: String,
        id: String,
        info_hash: String,
        name: String,
        source_reference: String,
        download_dir: std::path::PathBuf,
        files: Vec<TorrentFileEntry>,
        total_size: u64,
        added_at: i64,
    },
    TorrentResolveFailed {
        request_id: String,
        reference: String,
        error: String,
    },
    StreamReady {
        token: String,
        size: u64,
        label: String,
        torrent_id: String,
        file_index: usize,
    },
    StreamFailed {
        torrent_id: String,
        file_index: usize,
        error: String,
    },
    ThumbnailReady {
        torrent_id: Option<String>,
        file_index: Option<usize>,
        local_path: Option<std::path::PathBuf>,
    },
    ThumbnailFailed {
        torrent_id: Option<String>,
        file_index: Option<usize>,
        local_path: Option<std::path::PathBuf>,
    },
    Notification {
        message: String,
        is_error: bool,
    },
    /// One search engine finished while other engines are still running.
    /// Results are streamed to the UI immediately so one slow source never
    /// blocks the rest. `completed`/`total` drive the progress indicator.
    SearchEngineFinished {
        request_id: u64,
        results: Vec<SearchResult>,
        report: EngineReport,
        completed: usize,
        total: usize,
        elapsed_ms: u64,
    },
    /// A plugin search finished (or was cancelled): merged, deduplicated
    /// results plus one report per engine.
    SearchFinished {
        request_id: u64,
        results: Vec<SearchResult>,
        reports: Vec<EngineReport>,
        elapsed_ms: u64,
        cancelled: bool,
    },
    /// Progress of a running plugin install operation.
    PluginProgress {
        label: String,
        done: usize,
        total: usize,
        current: String,
    },
    /// A library backup finished (success or failure).
    BackupCreated {
        ok: bool,
        message: String,
    },
    /// A library restore finished (success or failure).
    BackupRestored {
        ok: bool,
        message: String,
    },
    /// A manual plugin self-test on the Plugins page finished.
    PluginTestFinished {
        engine: String,
        outcome: std::result::Result<crate::search::PluginTestReport, String>,
    },
    /// A plugin management operation finished (install, remove, toggle,
    /// refresh). `ok == false` carries the reason. `op` identifies the
    /// operation so its busy flag is the only one cleared.
    SearchPluginsChanged {
        ok: bool,
        message: String,
        op: PluginOp,
    },
    /// An automatic plugin update pass finished. `message` is empty when
    /// nothing changed; failures are logged by the manager instead.
    PluginAutoUpdateFinished {
        message: String,
    },
    /// A torrent link was resolved through a plugin's download handler and a
    /// validated `.torrent` file is ready for the torrent engine.
    SearchHandoffReady {
        engine: String,
        engine_name: String,
        torrent_path: std::path::PathBuf,
        autoplay: bool,
    },
    /// A plugin download handler failed or produced an unusable file.
    SearchHandoffFailed {
        engine: String,
        engine_name: String,
        message: String,
    },
    /// A search result's metadata inspection finished.
    InspectionFinished {
        request_id: u64,
        /// Result dedupe key this inspection belongs to.
        key: String,
        outcome: InspectionOutcome,
        /// `.torrent` file fetched through a plugin handler during inspection,
        /// reused for the later handoff without calling the plugin again.
        prefetched_torrent: Option<PathBuf>,
    },
    /// A torrent artwork file was fetched, validated and cached.
    ArtworkReady {
        info_hash: String,
        artwork_id: String,
        file_index: Option<usize>,
        outcome: std::result::Result<ArtworkResult, String>,
    },
    /// An external subtitle file was retrieved through the torrent engine.
    SubtitleReady {
        torrent_id: String,
        subtitle_id: String,
        label: String,
        path: Option<PathBuf>,
        error: Option<String>,
    },
    /// Optional external metadata lookup finished for a torrent.
    ExternalMetadataFinished {
        info_hash: String,
        outcome: Box<std::result::Result<Option<crate::media::external::ExternalMatch>, String>>,
    },
    /// A provider key test requested from Settings finished.
    ProviderTestFinished {
        provider: crate::media::providers::ProviderId,
        result: crate::media::providers::ProviderTestResult,
    },
    /// Streaming availability lookup (TMDB Watch Providers) finished.
    AvailabilityFinished {
        item_id: String,
        outcome: std::result::Result<Option<crate::media::availability::AvailabilityInfo>, String>,
    },
    /// A media-item category correction / artwork selection was applied in a
    /// background step (kept for symmetry; currently handled synchronously).
    MediaLibraryChanged,
    /// A search result's inspection was requested on demand and queued.
    InspectionQueued {
        key: String,
    },
    /// The background release check finished.
    UpdateCheckFinished {
        release: Option<crate::updater::UpdateRelease>,
        error: Option<String>,
    },
    /// A downloaded update was staged (or failed) and is waiting for restart.
    UpdateDownloadFinished {
        version: Option<String>,
        error: Option<String>,
    },
}

/// Result of inspecting one search result's metadata.
#[derive(Clone, Debug)]
pub enum InspectionOutcome {
    Video(Box<Inspection>),
    NoVideo(Box<Inspection>),
    Unavailable(String),
}

/// Outcome of fetching and validating one artwork asset.
#[derive(Clone, Debug)]
pub struct ArtworkResult {
    pub display_path: PathBuf,
    pub original_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub format: String,
    /// Role after checking the actual image aspect ratio.
    pub role: ArtworkType,
    pub extension_mismatch: bool,
}

impl ArtworkResult {
    pub fn to_payload(&self) -> ArtworkPayload {
        ArtworkPayload {
            display_path: self.display_path.clone(),
            original_path: self.original_path.clone(),
            width: self.width,
            height: self.height,
            role: self.role,
        }
    }
}

/// Lightweight payload stored on media items when artwork finishes.
#[derive(Clone, Debug)]
pub struct ArtworkPayload {
    pub display_path: PathBuf,
    pub original_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub role: ArtworkType,
}

/// Convenience: category label used in notifications.
pub fn category_notice(category: VideoCategory) -> String {
    format!("Category set to {}", category.label())
}

/// Sends a failure event if a background worker unwinds before reporting its
/// own completion event. Callers disarm the guard after sending their normal
/// completion event. On panic the failure event releases the operation's
/// busy state and carries failure feedback; the panic itself is not swallowed
/// (the default panic hook still reports it).
pub struct FailureEventGuard {
    tx: Sender<AppEvent>,
    failure: Option<Box<dyn FnOnce() -> AppEvent + Send>>,
}

impl FailureEventGuard {
    pub fn new(tx: Sender<AppEvent>, failure: impl FnOnce() -> AppEvent + Send + 'static) -> Self {
        Self {
            tx,
            failure: Some(Box::new(failure)),
        }
    }

    /// Cancel the failure event once the worker reported its own outcome.
    pub fn disarm(&mut self) {
        self.failure = None;
    }
}

impl Drop for FailureEventGuard {
    fn drop(&mut self) {
        if let Some(failure) = self.failure.take()
            && let Ok(event) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(failure))
        {
            let _ = self.tx.send(event);
        }
    }
}
