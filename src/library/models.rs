use crate::core::state::{HistoryEntry, TorrentStatus, TorrentView};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct LibraryEntry {
    pub id: String,
    pub name: String,
    pub selected_filename: Option<String>,
    pub selected_count: usize,
    pub status: TorrentStatus,
    pub progress_fraction: f32,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub download_dir: PathBuf,
    pub file_index: Option<usize>,
    pub local_path: Option<PathBuf>,
    pub is_local: bool,
    pub can_play: bool,
    /// Unix timestamp used for the Library "recently added" sort.
    pub added_at: i64,
}

impl LibraryEntry {
    pub fn from_torrent(view: &TorrentView) -> Self {
        let selected = view.selected_file_entry();
        let selected_count = view.selected_file_indices().len();
        let can_play = selected.is_some()
            && matches!(
                view.status,
                TorrentStatus::AwaitingSelection
                    | TorrentStatus::Queued
                    | TorrentStatus::Downloading
                    | TorrentStatus::Paused
                    | TorrentStatus::Completed
            );
        Self {
            id: view.id.clone(),
            name: view.name.clone(),
            selected_filename: selected.map(|f| f.relative_path.clone()),
            selected_count,
            status: view.status,
            progress_fraction: view.stats.progress_fraction(),
            progress_bytes: view.stats.progress_bytes,
            total_bytes: view.stats.total_bytes,
            download_bps: view.stats.download_bps,
            upload_bps: view.stats.upload_bps,
            download_dir: view.download_dir.clone(),
            file_index: view.selected_file,
            local_path: None,
            is_local: false,
            can_play,
            added_at: view.added_at,
        }
    }
}

pub use crate::core::state::HistoryEntry as PlaybackHistoryEntry;

pub fn history_title(entry: &HistoryEntry) -> String {
    entry.title.clone()
}
