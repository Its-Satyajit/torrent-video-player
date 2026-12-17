use crate::core::state::TorrentFileEntry;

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
}
