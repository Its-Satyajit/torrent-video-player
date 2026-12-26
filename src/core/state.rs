use crate::media::VideoCategory;
use crate::media::availability::{AvailabilityInfo, DEFAULT_REGION};
use crate::media::inspect::Inspection;
use crate::media::kinds::MediaRules;
use crate::media::model::MediaItem;
use crate::media::providers::{ProviderId, ProviderStatus};
use std::path::PathBuf;
use std::sync::Arc;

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
    /// Peers currently connected.
    pub peers: u32,
    /// Peers the engine is tracking (connected + queued + connecting).
    pub peers_known: u32,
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
    /// Search plugin this torrent came from, when added from a search result.
    pub source_engine: Option<String>,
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
    /// True for subtitle files added at runtime (external files), false for
    /// tracks embedded in the video container.
    pub external: bool,
    /// Codec reported by the media engine, when available.
    pub codec: Option<String>,
    /// True when the media engine marks the track as forced.
    pub forced: bool,
}

/// Status of an external subtitle asset attached to the current playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubtitleFetchStatus {
    /// Known from the torrent file list, not downloaded yet.
    Available,
    /// Being retrieved through the torrent engine.
    Fetching,
    /// Local file ready and handed to the media engine.
    Ready,
}

/// One external subtitle file available for the item being played.
#[derive(Clone, Debug, PartialEq)]
pub struct AvailableSubtitle {
    pub id: String,
    pub label: String,
    pub language: Option<String>,
    pub format: String,
    pub relative_path: String,
    pub status: SubtitleFetchStatus,
    /// Selected as the preferred subtitle for this media item.
    pub preferred: bool,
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
    /// Subtitle delay in seconds (mpv `sub-delay`).
    pub subtitle_delay: f64,
    /// Subtitle font size (mpv `sub-font-size`).
    pub subtitle_font_size: f64,
    /// External subtitle assets discovered for the item being played.
    pub available_subtitles: Vec<AvailableSubtitle>,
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
            subtitle_delay: 0.0,
            subtitle_font_size: 36.0,
            available_subtitles: Vec::new(),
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
    /// Let playback drive download priority and the session speed limit: the
    /// video being watched is uncapped and unrelated downloads are paused.
    pub auto_download_management: bool,
    /// Session-wide cap used when nothing is playing (auto management on).
    pub low_priority_download_limit_kbps: Option<u32>,
    pub resume_downloads_on_start: bool,
    pub restore_playback_position: bool,
    pub autoplay_on_open: bool,
    pub volume: f64,
    /// Default category for plugin searches (`all`, `movies`, `tv`, ...).
    pub search_default_category: String,
    /// Check URL-installed search plugins for updates on startup and every
    /// 24 hours while running.
    pub plugin_auto_update: bool,
    /// Disable enabled search plugins automatically once reliability training
    /// shows repeated failures in the categories they support.
    pub plugin_auto_disable: bool,
    /// Show Adult / NSFW classified results in Discover (off by default).
    pub show_adult_content: bool,
    /// Automatically select a subtitle track for the preferred language.
    pub auto_subtitles: bool,
    /// Preferred subtitle language code (ISO 639-1), when any.
    pub preferred_subtitle_language: Option<String>,
    /// Allow optional external metadata lookups (requires a provider key or
    /// an enabled keyless provider).
    pub external_metadata_enabled: bool,
    /// Show streaming availability offers (TMDB Watch Providers / JustWatch)
    /// for matched titles. Separate capability, off by default.
    pub streaming_availability_enabled: bool,
    /// Two-letter region code for availability offers.
    pub streaming_availability_region: String,
    /// Optional comma-separated video extension override (defaults when None).
    pub video_extensions: Option<String>,
    /// Remembered Discover content filter (`all`, `movie`, `tv_show`, ...).
    pub search_content_category: String,
    /// Remembered Discover sort (`recommended`, `seeds`, `size`, `date`,
    /// `relevance`, `title`).
    pub search_sort: String,
    /// UI theme preference: `system`, `light` or `dark`.
    pub theme: String,
    /// Keep completed torrent files on disk instead of automatically cleaning
    /// up application-managed downloads. Off by default.
    pub keep_downloaded_files: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            max_concurrent_downloads: 3,
            download_speed_limit_kbps: None,
            upload_speed_limit_kbps: None,
            auto_download_management: true,
            low_priority_download_limit_kbps: Some(500),
            resume_downloads_on_start: true,
            restore_playback_position: true,
            autoplay_on_open: true,
            volume: 100.0,
            search_default_category: "all".to_string(),
            plugin_auto_update: true,
            plugin_auto_disable: true,
            show_adult_content: false,
            auto_subtitles: true,
            preferred_subtitle_language: None,
            external_metadata_enabled: false,
            streaming_availability_enabled: false,
            streaming_availability_region: DEFAULT_REGION.to_string(),
            video_extensions: None,
            search_content_category: "all".to_string(),
            search_sort: "recommended".to_string(),
            theme: "system".to_string(),
            keep_downloaded_files: false,
        }
    }
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Swarmio")
}

/// Sort order for Discover results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchSort {
    Recommended,
    Relevance,
    Seeds,
    Size,
    Date,
    Title,
}

impl SearchSort {
    pub const ALL: &'static [SearchSort] = &[
        SearchSort::Recommended,
        SearchSort::Seeds,
        SearchSort::Size,
        SearchSort::Date,
        SearchSort::Relevance,
        SearchSort::Title,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            SearchSort::Recommended => "recommended",
            SearchSort::Relevance => "relevance",
            SearchSort::Seeds => "seeds",
            SearchSort::Size => "size",
            SearchSort::Date => "date",
            SearchSort::Title => "title",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            SearchSort::Recommended => "Recommended",
            SearchSort::Relevance => "Relevance",
            SearchSort::Seeds => "Seeders",
            SearchSort::Size => "Size",
            SearchSort::Date => "Newest",
            SearchSort::Title => "Title",
        }
    }
}

/// File-size range filter for Discover advanced filters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscoverSizeFilter {
    #[default]
    Any,
    Under500Mb,
    From500MbTo2Gb,
    From2GbTo10Gb,
    Over10Gb,
}

impl DiscoverSizeFilter {
    pub const ALL: &'static [Self] = &[
        Self::Any,
        Self::Under500Mb,
        Self::From500MbTo2Gb,
        Self::From2GbTo10Gb,
        Self::Over10Gb,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Under500Mb => "under_500mb",
            Self::From500MbTo2Gb => "500mb_2gb",
            Self::From2GbTo10Gb => "2gb_10gb",
            Self::Over10Gb => "over_10gb",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|filter| filter.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any size",
            Self::Under500Mb => "Under 500 MB",
            Self::From500MbTo2Gb => "500 MB – 2 GB",
            Self::From2GbTo10Gb => "2 GB – 10 GB",
            Self::Over10Gb => "Over 10 GB",
        }
    }

    /// True when a known byte size falls inside this range. Unknown
    /// (`<= 0`) sizes only match "Any size".
    pub fn matches(self, bytes: i64) -> bool {
        const MB: i64 = 1024 * 1024;
        const GB: i64 = 1024 * MB;
        match self {
            Self::Any => true,
            Self::Under500Mb => bytes > 0 && bytes < 500 * MB,
            Self::From500MbTo2Gb => (500 * MB..=2 * GB).contains(&bytes),
            Self::From2GbTo10Gb => bytes > 2 * GB && bytes <= 10 * GB,
            Self::Over10Gb => bytes > 10 * GB,
        }
    }
}

/// Audio language filter for Discover advanced filters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscoverAudioLanguage {
    #[default]
    Any,
    English,
    Hindi,
    Spanish,
    French,
    German,
    Japanese,
    Korean,
    Chinese,
    Russian,
    Portuguese,
    Arabic,
    Tamil,
    Telugu,
}

impl DiscoverAudioLanguage {
    pub const ALL: &'static [Self] = &[
        Self::Any,
        Self::English,
        Self::Hindi,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Japanese,
        Self::Korean,
        Self::Chinese,
        Self::Russian,
        Self::Portuguese,
        Self::Arabic,
        Self::Tamil,
        Self::Telugu,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::English => "en",
            Self::Hindi => "hi",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::German => "de",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::Chinese => "zh",
            Self::Russian => "ru",
            Self::Portuguese => "pt",
            Self::Arabic => "ar",
            Self::Tamil => "ta",
            Self::Telugu => "te",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|language| language.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any language",
            Self::English => "English",
            Self::Hindi => "Hindi",
            Self::Spanish => "Spanish",
            Self::French => "French",
            Self::German => "German",
            Self::Japanese => "Japanese",
            Self::Korean => "Korean",
            Self::Chinese => "Chinese",
            Self::Russian => "Russian",
            Self::Portuguese => "Portuguese",
            Self::Arabic => "Arabic",
            Self::Tamil => "Tamil",
            Self::Telugu => "Telugu",
        }
    }
}

/// Inspection state of one Discover result (keyed by the result's reliable
/// dedupe key: magnet infohash or normalized link).
#[derive(Clone, Debug)]
pub enum ResultInspection {
    /// Queued for inspection.
    Pending,
    /// Metadata is being resolved right now.
    Resolving,
    /// Beyond the automatic inspection budget; check on demand.
    Deferred,
    /// Confirmed to contain at least one supported video file.
    Confirmed(Arc<Inspection>),
    /// Metadata resolved, but no supported video file was found.
    NoVideo(Arc<Inspection>),
    /// Metadata could not be resolved (timeout, network, plugin error).
    Unavailable(String),
}

impl ResultInspection {
    pub fn is_confirmed(&self) -> bool {
        matches!(self, ResultInspection::Confirmed(_))
    }

    pub fn is_being_checked(&self) -> bool {
        matches!(
            self,
            ResultInspection::Pending | ResultInspection::Resolving
        )
    }

    pub fn inspection(&self) -> Option<&Inspection> {
        match self {
            ResultInspection::Confirmed(inspection) | ResultInspection::NoVideo(inspection) => {
                Some(inspection)
            }
            _ => None,
        }
    }

    pub fn state_label(&self) -> String {
        match self {
            ResultInspection::Pending => "Queued for checking".to_string(),
            ResultInspection::Resolving => {
                "Resolving magnet metadata and checking video contents…".to_string()
            }
            ResultInspection::Deferred => "Not checked yet".to_string(),
            ResultInspection::Confirmed(_) => "Video detected".to_string(),
            ResultInspection::NoVideo(_) => "No supported video found".to_string(),
            ResultInspection::Unavailable(message) => format!("Metadata unavailable: {message}"),
        }
    }
}

/// Number of Discover results revealed per page. The grid renders at most one
/// page of cards at a time and only those results are queued for metadata
/// inspection, so a 1000-result search never floods the inspector.
pub const RESULT_PAGE_SIZE: usize = 25;
/// Default minimum seeder count for Discover searches.
pub const DEFAULT_MIN_SEEDERS: i64 = 10;

/// Load state of the provider status snapshot. The snapshot is read
/// synchronously and infallibly, so there is no observable in-progress state;
/// this flag keeps an empty or partial `providers` list from being mistaken
/// for a completed snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProviderStatusLoad {
    /// The first status snapshot has not been taken yet.
    #[default]
    NotLoaded,
    /// `providers` holds a completed snapshot.
    Loaded,
}

/// State of the streaming availability lookup for the open media details
/// dialog (separate capability from metadata lookup).
#[derive(Clone, Debug, PartialEq, Default)]
pub enum AvailabilityState {
    #[default]
    Idle,
    Loading {
        item_id: String,
        region: String,
    },
    Loaded {
        item_id: String,
        region: String,
        info: Option<AvailabilityInfo>,
    },
    Failed {
        item_id: String,
        region: String,
        message: String,
    },
}

/// Progress of a background plugin management operation (bulk/single install).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginProgress {
    pub label: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
}

/// State of a manual plugin self-test shown on the Plugins page.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginTestState {
    pub running: bool,
    pub report: Option<crate::search::PluginTestReport>,
    pub error: Option<String>,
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
    /// Number of engines targeted by the current/last search.
    pub engines_total: usize,
    /// Number of engine processes that have finished so far.
    pub engines_done: usize,
    pub results: Vec<crate::search::SearchResult>,
    /// How many of `results` the Discover grid currently shows (grows by
    /// [`RESULT_PAGE_SIZE`] through `SearchShowMoreResults`).
    pub results_visible: usize,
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
    /// Manual "Reload plugins" in flight. Separate from the update check so
    /// the two independent commands never clear each other's busy state.
    pub plugins_refreshing: bool,
    /// Manual "Check for updates" in flight.
    pub plugins_checking_updates: bool,
    /// Live progress of an in-flight plugin install, shown on the plugin screen.
    pub plugin_progress: Option<PluginProgress>,
    /// Manual self-test state per plugin engine, shown on the plugin screen.
    pub plugin_tests: std::collections::HashMap<String, PluginTestState>,
    /// Content category filter (`all` or a [`VideoCategory`] value).
    pub content_category: String,
    /// Sort order for Discover results.
    pub sort: SearchSort,
    /// Minimum seeder count for Discover advanced filters (`0` = any).
    pub min_seeders: i64,
    /// File-size range for Discover advanced filters.
    pub size_filter: DiscoverSizeFilter,
    /// Audio language filter for Discover advanced filters.
    pub audio_language: DiscoverAudioLanguage,
    /// Per-result inspection state keyed by the result's dedupe key.
    pub inspections: std::collections::HashMap<String, ResultInspection>,
    /// Number of results queued for automatic inspection in this search.
    pub inspect_total: usize,
    /// Number of queued inspections that have finished.
    pub inspect_done: usize,
    /// Show non-video, unavailable and not-yet-checked results too.
    pub show_all: bool,
    /// Result key whose details dialog is open (UI reads this).
    pub details_key: Option<String>,
    /// Item id whose details dialog is open for a library media item.
    pub details_item: Option<String>,
    /// Series key whose details dialog is open.
    pub details_series_key: Option<String>,
    /// Streaming availability lookup for the open media details dialog.
    pub availability: AvailabilityState,
}

/// The cheap part of [`SearchState`] that the Discover chrome renders from:
/// counters, the chosen filters and the small report summaries, without the
/// results or the inspection map. Screen code takes this instead of cloning the
/// whole state every frame.
#[derive(Clone, Debug)]
pub struct SearchChrome {
    pub category: String,
    pub engine: Option<String>,
    pub content_category: String,
    pub sort: SearchSort,
    pub min_seeders: i64,
    pub size_filter: DiscoverSizeFilter,
    pub audio_language: DiscoverAudioLanguage,
    pub show_all: bool,
    pub running: bool,
    pub cancelled: bool,
    pub last_query: Option<String>,
    pub engines_total: usize,
    pub engines_done: usize,
    pub results_len: usize,
    pub results_visible: usize,
    pub elapsed_ms: u64,
    pub inspect_total: usize,
    pub inspect_done: usize,
    pub handoff_pending: Option<String>,
    /// Engines that failed, by display name, in report order.
    pub failed_engines: Vec<String>,
    /// Error of a failure that belongs to the search as a whole rather than to
    /// one engine (a report with no engine name).
    pub whole_search_error: Option<String>,
    /// True when no report carries an engine error, which lets the screen show
    /// its empty states instead of a failure banner.
    pub reports_ok: bool,
    /// Engines that answered without an error.
    pub ok_engines: usize,
}

impl SearchState {
    /// Copy the chrome-sized fields, leaving `results` and `inspections` behind.
    pub fn chrome(&self) -> SearchChrome {
        SearchChrome {
            category: self.category.clone(),
            engine: self.engine.clone(),
            content_category: self.content_category.clone(),
            sort: self.sort,
            min_seeders: self.min_seeders,
            size_filter: self.size_filter,
            audio_language: self.audio_language,
            show_all: self.show_all,
            running: self.running,
            cancelled: self.cancelled,
            last_query: self.last_query.clone(),
            engines_total: self.engines_total,
            engines_done: self.engines_done,
            results_len: self.results.len(),
            results_visible: self.results_visible,
            elapsed_ms: self.elapsed_ms,
            inspect_total: self.inspect_total,
            inspect_done: self.inspect_done,
            handoff_pending: self.handoff_pending.clone(),
            failed_engines: self
                .reports
                .iter()
                .filter(|report| !report.engine.is_empty() && report.error.is_some())
                .map(|report| report.engine_name.clone())
                .collect(),
            whole_search_error: self
                .reports
                .iter()
                .find(|report| report.engine.is_empty() && report.error.is_some())
                .and_then(|report| report.error.clone()),
            reports_ok: self
                .reports
                .iter()
                .all(|report| report.error.is_none() || report.engine.is_empty()),
            ok_engines: self
                .reports
                .iter()
                .filter(|report| report.error.is_none() && !report.engine.is_empty())
                .count(),
        }
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            query: String::new(),
            category: "all".to_string(),
            engine: None,
            running: false,
            request_id: 0,
            engines_total: 0,
            engines_done: 0,
            results: Vec::new(),
            results_visible: RESULT_PAGE_SIZE,
            reports: Vec::new(),
            elapsed_ms: 0,
            cancelled: false,
            last_query: None,
            handoff_pending: None,
            plugin_message: None,
            plugins_refreshing: false,
            plugins_checking_updates: false,
            plugin_progress: None,
            plugin_tests: std::collections::HashMap::new(),
            content_category: "all".to_string(),
            sort: SearchSort::Recommended,
            min_seeders: DEFAULT_MIN_SEEDERS,
            size_filter: DiscoverSizeFilter::Any,
            audio_language: DiscoverAudioLanguage::Any,
            inspections: std::collections::HashMap::new(),
            inspect_total: 0,
            inspect_done: 0,
            show_all: false,
            details_key: None,
            details_item: None,
            details_series_key: None,
            availability: AvailabilityState::Idle,
        }
    }
}

/// In-app release check and staged auto-update status.
#[derive(Clone, Debug, Default)]
pub struct UpdateState {
    pub checking: bool,
    pub downloading: bool,
    pub available_version: Option<String>,
    pub release_url: Option<String>,
    pub staged_version: Option<String>,
    pub error: Option<String>,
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
    /// Media items (movies, episodes) with classification, subtitles and
    /// artwork. Persisted independently from torrent sessions.
    pub media_items: Vec<MediaItem>,
    /// Active asset rules (extension lists).
    pub media_rules: MediaRules,
    /// Third-party metadata provider status (never carries API keys).
    pub providers: Vec<ProviderStatus>,
    /// Authoritative load state for `providers`.
    pub providers_state: ProviderStatusLoad,
    /// Provider whose key test is currently running, if any.
    pub provider_testing: Option<ProviderId>,
    /// A library backup archive is being written in the background.
    pub backup_creating: bool,
    /// A backup restore is running in the background.
    pub backup_restoring: bool,
    /// Persisted torrents being re-attached to the engine after a restart,
    /// keyed by the torrent request id and mapped to the info hash it will
    /// resolve to. Kept separate from `TorrentStatus` so the saved status is
    /// never overwritten by the transient restore step.
    pub restoring_torrents: std::collections::HashMap<String, String>,
    /// Torrents whose managed files were cleaned and can be streamed again by
    /// restoring from their saved source. Keyed by infohash.
    pub cleaned_torrents: std::collections::HashSet<String>,
    /// Self-update check and staged update state.
    pub update: UpdateState,
}

impl AppState {
    pub fn new(settings: AppSettings) -> Self {
        let media_rules = MediaRules::from_settings(settings.video_extensions.as_deref());
        let mut search = SearchState {
            category: settings.search_default_category.clone(),
            content_category: settings.search_content_category.clone(),
            sort: SearchSort::parse(&settings.search_sort).unwrap_or(SearchSort::Recommended),
            ..Default::default()
        };
        let invalid_default_category = if crate::search::is_discover_category(&search.category) {
            None
        } else {
            let value = search.category.clone();
            search.category = "all".to_string();
            Some(value)
        };
        if search.content_category != "all"
            && VideoCategory::parse(&search.content_category).is_none()
        {
            search.content_category = "all".to_string();
        }
        let mut state = Self {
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
            media_items: Vec::new(),
            media_rules,
            providers: Vec::new(),
            providers_state: ProviderStatusLoad::NotLoaded,
            provider_testing: None,
            backup_creating: false,
            backup_restoring: false,
            restoring_torrents: std::collections::HashMap::new(),
            cleaned_torrents: std::collections::HashSet::new(),
            update: UpdateState::default(),
        };
        if let Some(value) = invalid_default_category {
            state.error(crate::search::unsupported_default_category_message(&value));
        }
        state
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

/// Civil date (year, month 1-12, day 1-31) for a Unix timestamp (UTC).
fn civil_date(unix_secs: i64) -> (i64, i64, i64) {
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
    (year, m, d)
}

/// Format a Unix timestamp (seconds since epoch, UTC) as `YYYY-MM-DD`.
pub fn format_date(unix_secs: i64) -> String {
    let (year, m, d) = civil_date(unix_secs);
    format!("{year:04}-{m:02}-{d:02}")
}

/// Format a Unix timestamp as a human-readable date, e.g. `14 Nov 2023`.
pub fn format_human_date(unix_secs: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (year, m, d) = civil_date(unix_secs);
    let month = MONTHS[(m.clamp(1, 12) - 1) as usize];
    format!("{d} {month} {year}")
}

#[cfg(test)]
mod chrome_tests {
    use super::*;

    /// The Discover screen renders from `chrome()`, so the counters and report
    /// summaries it relies on must be copied out of the state.
    #[test]
    fn search_chrome_carries_the_counters_the_screen_reads() {
        let mut state = SearchState {
            running: true,
            results_visible: 40,
            ..SearchState::default()
        };
        state.inspect_total = 3;
        state.inspect_done = 1;
        state.results = vec![crate::search::SearchResult {
            link: "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
            name: "Chrome".to_string(),
            size_bytes: 1,
            seeds: 1,
            leech: 1,
            engine_url: String::new(),
            desc_link: None,
            pub_date: None,
            engine: "e".to_string(),
            engine_name: "Engine".to_string(),
            extra_sources: Vec::new(),
        }];
        let chrome = state.chrome();
        assert!(chrome.running);
        assert_eq!(chrome.results_len, 1);
        assert_eq!(chrome.results_visible, 40);
        assert_eq!(chrome.inspect_total, 3);
        assert_eq!(chrome.inspect_done, 1);
        assert!(chrome.reports_ok);
        assert!(chrome.failed_engines.is_empty());
        assert!(chrome.whole_search_error.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_default_search_category_is_reported_not_silently_ignored() {
        let state = AppState::new(AppSettings {
            search_default_category: "games".to_string(),
            ..Default::default()
        });
        assert_eq!(state.search.category, "all");
        let notification = state
            .notification
            .expect("unsupported saved category must be reported");
        assert!(notification.is_error);
        assert!(
            notification.message.contains("games")
                && notification.message.contains("Discover")
                && notification.message.contains("reset to All"),
            "unexpected notice: {}",
            notification.message
        );
        for option in crate::search::DISCOVER_CATEGORIES {
            let state = AppState::new(AppSettings {
                search_default_category: option.id.to_string(),
                ..Default::default()
            });
            assert_eq!(state.search.category, option.id);
            assert!(
                state.notification.is_none(),
                "supported category {} should not raise a notice",
                option.id
            );
        }
    }

    #[test]
    fn formats_dates_from_unix_timestamps() {
        assert_eq!(format_date(0), "1970-01-01");
        assert_eq!(format_date(1_700_000_000), "2023-11-14");
        assert_eq!(format_date(-1), "1969-12-31");
        assert_eq!(format_date(1_735_689_600), "2025-01-01");
        assert_eq!(format_human_date(0), "1 Jan 1970");
        assert_eq!(format_human_date(1_700_000_000), "14 Nov 2023");
        assert_eq!(format_human_date(-1), "31 Dec 1969");
        assert_eq!(format_human_date(1_735_689_600), "1 Jan 2025");
    }
}

/// Presentation state for one piece of artwork.
///
/// `Pending` is only returned while a thumbnail generation is actually running;
/// `Unavailable` means generation finished without producing a file (or was
/// never possible), so the UI shows the static placeholder instead of a
/// skeleton that would never end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtworkState {
    Ready(std::path::PathBuf),
    Pending,
    Unavailable,
}
