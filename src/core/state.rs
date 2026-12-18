use std::path::PathBuf;

/// Explicit playback state, derived from backend events rather than clicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Idle,
    Opening,
    Buffering,
    Playing,
    Paused,
    Seeking,
    Ended,
    Failed,
}

impl PlaybackStatus {
    pub fn label(self) -> &'static str {
        match self {
            PlaybackStatus::Idle => "Idle",
            PlaybackStatus::Opening => "Opening",
            PlaybackStatus::Buffering => "Buffering",
            PlaybackStatus::Playing => "Playing",
            PlaybackStatus::Paused => "Paused",
            PlaybackStatus::Seeking => "Seeking",
            PlaybackStatus::Ended => "Ended",
            PlaybackStatus::Failed => "Failed",
        }
    }
}

/// Explicit torrent lifecycle state, separate from metadata resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TorrentStatus {
    ResolvingMetadata,
    AwaitingSelection,
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl TorrentStatus {
    pub fn label(self) -> &'static str {
        match self {
            TorrentStatus::ResolvingMetadata => "Resolving metadata",
            TorrentStatus::AwaitingSelection => "Awaiting selection",
            TorrentStatus::Queued => "Queued",
            TorrentStatus::Downloading => "Downloading",
            TorrentStatus::Paused => "Paused",
            TorrentStatus::Completed => "Completed",
            TorrentStatus::Failed => "Failed",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TorrentStatus::ResolvingMetadata => "resolving_metadata",
            TorrentStatus::AwaitingSelection => "awaiting_selection",
            TorrentStatus::Queued => "queued",
            TorrentStatus::Downloading => "downloading",
            TorrentStatus::Paused => "paused",
            TorrentStatus::Completed => "completed",
            TorrentStatus::Failed => "failed",
        }
    }

    pub fn from_db_str(value: &str) -> Self {
        match value {
            "resolving_metadata" => TorrentStatus::ResolvingMetadata,
            "awaiting_selection" => TorrentStatus::AwaitingSelection,
            "queued" => TorrentStatus::Queued,
            "downloading" => TorrentStatus::Downloading,
            "paused" => TorrentStatus::Paused,
            "completed" => TorrentStatus::Completed,
            "failed" => TorrentStatus::Failed,
            _ => TorrentStatus::Paused,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TorrentFileEntry {
    pub file_index: usize,
    pub relative_path: String,
    pub size: u64,
    pub selected: bool,
    pub is_video: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadStats {
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub peers: u32,
    pub finished: bool,
    pub engine_state: String,
    pub error: Option<String>,
}

impl DownloadStats {
    pub fn progress_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.progress_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }
}

#[derive(Clone, Debug)]
pub struct TorrentView {
    pub id: String,
    pub info_hash: String,
    pub name: String,
    pub source_reference: String,
    pub download_dir: PathBuf,
    pub status: TorrentStatus,
    pub priority: i64,
    pub files: Vec<TorrentFileEntry>,
    pub selected_file: Option<usize>,
    pub stats: DownloadStats,
    pub error: Option<String>,
    pub added_at: i64,
    pub updated_at: i64,
}

impl TorrentView {
    pub fn selected_file_entry(&self) -> Option<&TorrentFileEntry> {
        self.selected_file
            .and_then(|index| self.files.iter().find(|f| f.file_index == index))
    }

    /// All files selected for download, sorted by index. Falls back to the
    /// legacy primary `selected_file` when no per-file flags were persisted.
    pub fn selected_file_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = self
            .files
            .iter()
            .filter(|f| f.selected)
            .map(|f| f.file_index)
            .collect();
        if let Some(primary) = self.selected_file
            && self.files.iter().any(|f| f.file_index == primary)
            && !indices.contains(&primary)
        {
            indices.push(primary);
        }
        indices.sort_unstable();
        indices.dedup();
        indices
    }

    pub fn has_selected_files(&self) -> bool {
        !self.selected_file_indices().is_empty()
    }
}

/// An audio or subtitle track reported by the media engine.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaTrack {
    pub id: i64,
    pub title: String,
    pub lang: Option<String>,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    pub status: PlaybackStatus,
    pub source_label: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub audio_tracks: Vec<MediaTrack>,
    pub subtitle_tracks: Vec<MediaTrack>,
    pub error: Option<String>,
    pub torrent_id: Option<String>,
    pub file_index: Option<usize>,
    pub local_path: Option<PathBuf>,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::default(),
            source_label: None,
            position: 0.0,
            duration: 0.0,
            volume: 0.0,
            muted: false,
            speed: 1.0,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            error: None,
            torrent_id: None,
            file_index: None,
            local_path: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    SearchPlugins,
    TorrentDetails,
    Downloads,
    Library,
    History,
    Player,
    Settings,
}

impl Screen {
    pub fn as_str(self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Search => "search",
            Screen::SearchPlugins => "search_plugins",
            Screen::TorrentDetails => "torrent_details",
            Screen::Downloads => "downloads",
            Screen::Library => "library",
            Screen::History => "history",
            Screen::Player => "player",
            Screen::Settings => "settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub message: String,
    pub is_error: bool,
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub id: i64,
    pub torrent_id: Option<String>,
    pub file_index: Option<usize>,
    pub title: String,
    pub source_path: Option<String>,
    /// Resolved download path for torrent history entries, used when the
    /// torrent is no longer available but its downloaded file still exists.
    pub fallback_path: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub last_played_at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppSettings {
    pub download_dir: PathBuf,
    pub max_concurrent_downloads: u32,
    pub download_speed_limit_kbps: Option<u32>,
    pub upload_speed_limit_kbps: Option<u32>,
    pub resume_downloads_on_start: bool,
    pub restore_playback_position: bool,
    pub autoplay_on_open: bool,
    pub volume: f64,
    /// Default category for plugin searches (`all`, `movies`, `tv`, ...).
    pub search_default_category: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            max_concurrent_downloads: 3,
            download_speed_limit_kbps: None,
            upload_speed_limit_kbps: None,
            resume_downloads_on_start: true,
            restore_playback_position: true,
            autoplay_on_open: true,
            volume: 100.0,
            search_default_category: "all".to_string(),
        }
    }
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TorrentVideoPlayer")
}

/// State of the qBittorrent-compatible plugin search screen.
#[derive(Clone, Debug)]
pub struct SearchState {
    pub query: String,
    pub category: String,
    /// `None` searches every enabled plugin; `Some(engine)` searches one.
    pub engine: Option<String>,
    pub running: bool,
    pub request_id: u64,
    pub results: Vec<crate::search::SearchResult>,
    /// One report per engine of the last search (errors, counts, timing).
    pub reports: Vec<crate::search::EngineReport>,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    /// Query of the last completed search; `None` before the first search.
    pub last_query: Option<String>,
    /// Set while a torrent link is being fetched through a plugin handler.
    pub handoff_pending: Option<String>,
    /// Result of the last plugin management action, shown on the plugin screen.
    pub plugin_message: Option<(String, bool)>,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            query: String::new(),
            category: "all".to_string(),
            engine: None,
            running: false,
            request_id: 0,
            results: Vec::new(),
            reports: Vec::new(),
            elapsed_ms: 0,
            cancelled: false,
            last_query: None,
            handoff_pending: None,
            plugin_message: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub screen: Screen,
    pub torrents: Vec<TorrentView>,
    pub selected_torrent: Option<String>,
    pub player: PlayerState,
    pub history: Vec<HistoryEntry>,
    pub settings: AppSettings,
    pub notification: Option<Notification>,
    pub resolve_started_at: Option<i64>,
    pub search: SearchState,
}

impl AppState {
    pub fn new(settings: AppSettings) -> Self {
        let search = SearchState {
            category: settings.search_default_category.clone(),
            ..Default::default()
        };
        Self {
            screen: Screen::Home,
            torrents: Vec::new(),
            selected_torrent: None,
            player: PlayerState {
                volume: settings.volume,
                ..Default::default()
            },
            history: Vec::new(),
            settings,
            notification: None,
            resolve_started_at: None,
            search,
        }
    }

    pub fn torrent(&self, id: &str) -> Option<&TorrentView> {
        self.torrents.iter().find(|t| t.id == id)
    }

    pub fn torrent_mut(&mut self, id: &str) -> Option<&mut TorrentView> {
        self.torrents.iter_mut().find(|t| t.id == id)
    }

    pub fn upsert_torrent(&mut self, view: TorrentView) {
        if let Some(existing) = self.torrent_mut(&view.id) {
            *existing = view;
        } else {
            self.torrents.push(view);
        }
    }

    pub fn selected_torrent_view(&self) -> Option<&TorrentView> {
        self.selected_torrent
            .as_deref()
            .and_then(|id| self.torrent(id))
    }

    pub fn notify(&mut self, message: impl Into<String>) {
        let message = message.into();
        crate::logging::log("notice", &message);
        self.notification = Some(Notification {
            message,
            is_error: false,
        });
    }

    pub fn error(&mut self, message: impl Into<String>) {
        let message = crate::core::errors::redact_sensitive(&message.into());
        crate::logging::log("error", &message);
        tracing::error!("{message}");
        self.notification = Some(Notification {
            message,
            is_error: true,
        });
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "00:00".into();
    }
    let total = seconds as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Format a Unix timestamp (seconds since epoch, UTC) as `YYYY-MM-DD`.
pub fn format_date(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400);
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_dates_from_unix_timestamps() {
        assert_eq!(format_date(0), "1970-01-01");
        assert_eq!(format_date(1_700_000_000), "2023-11-14");
        assert_eq!(format_date(-1), "1969-12-31");
        assert_eq!(format_date(1_735_689_600), "2025-01-01");
    }
}
