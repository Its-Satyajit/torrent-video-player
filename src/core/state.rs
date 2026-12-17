use std::path::PathBuf;

/// Explicit playback state, derived from backend events rather than clicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackStatus {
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
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerState {
    pub status: PlaybackStatus,
    pub source_label: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub error: Option<String>,
    pub torrent_id: Option<String>,
    pub file_index: Option<usize>,
    pub local_path: Option<PathBuf>,
}

impl Default for PlaybackStatus {
    fn default() -> Self {
        PlaybackStatus::Idle
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    TorrentDetails,
    Downloads,
    Library,
    Player,
    Settings,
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
        }
    }
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TorrentVideoPlayer")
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
}

impl AppState {
    pub fn new(settings: AppSettings) -> Self {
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
        self.notification = Some(Notification {
            message: message.into(),
            is_error: false,
        });
    }

    pub fn error(&mut self, message: impl Into<String>) {
        let message = crate::core::errors::redact_sensitive(&message.into());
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
