use crate::core::state::TorrentFileEntry;
use crate::search::{EngineReport, SearchResult};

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
    },
    Notification {
        message: String,
        is_error: bool,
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
    /// A plugin management operation finished (install, remove, toggle,
    /// refresh). `ok == false` carries the reason.
    SearchPluginsChanged {
        ok: bool,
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
}
