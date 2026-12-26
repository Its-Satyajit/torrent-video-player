mod cleanup;
mod discover;
mod playback_downloads;

use crate::core::commands::Command;
use crate::core::errors::{AppError, Result};
use crate::core::events::{AppEvent, FailureEventGuard, PluginOp};
use crate::core::state::{
    AppSettings, AppState, ArtworkState, DiscoverAudioLanguage, DiscoverSizeFilter, DownloadStats,
    HistoryEntry, PlaybackStatus, PluginProgress, PluginTestState, ProviderStatusLoad, Screen,
    TorrentFileEntry, TorrentStatus, TorrentView, default_download_dir, now_unix,
};
use crate::library::{LibraryManager, models::LibraryEntry, thumbnails};
use crate::logging::log;
use crate::media::external::ExternalQuery;
use crate::media::inspect::Inspection;
use crate::media::kinds::MediaRules;
use crate::media::providers::ProviderService;
use crate::persistence::Database;
use crate::playback::PlayerController;
use crate::search::{SearchPluginManager, SearchRequest};
use crate::torrent::manager::TorrentManager;
use crate::torrent::metadata::{TorrentInput, parse_torrent_input, torrent_file_infohash};
use crate::torrent::ownership::DatabaseFileTracker;
use crate::torrent::session::{AddTorrentParams, SessionConfig};
use librqbit::limits::LimitsConfig;
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
    pub torrent_state_dir: PathBuf,
    pub default_download_dir: PathBuf,
}

/// Write a `.swarmiobackup` archive. The save dialog may hand back a path without
/// our extension, so the extension is added when missing.
fn create_library_backup_at(
    data_dir: &Path,
    download_dir: &Path,
    db: &Database,
    target: &Path,
) -> std::result::Result<crate::backup::BackupManifest, String> {
    let target = match target.extension() {
        Some(extension) if extension == crate::backup::BACKUP_EXTENSION => target.to_path_buf(),
        _ => PathBuf::from(format!(
            "{}.{}",
            target.display(),
            crate::backup::BACKUP_EXTENSION
        )),
    };
    let manifest = crate::backup::create_backup(data_dir, download_dir, db, &target)?;
    log(
        "backup",
        format!(
            "created target={} entries={} torrents={} plugins={}",
            target.display(),
            manifest.entry_count(),
            manifest.counts.torrents,
            manifest.counts.plugins
        ),
    );
    Ok(manifest)
}

/// Restore a `.swarmiobackup` over `data_dir`. Writes a `pre-restore-*.swarmiobackup`
/// next to `source` first; the running process keeps its old database until
/// the app restarts.
fn restore_library_backup_at(
    data_dir: &Path,
    download_dir: &Path,
    db: &Database,
    source: &Path,
) -> std::result::Result<crate::backup::BackupManifest, String> {
    crate::backup::inspect_backup(source)?;
    let safety = source.with_file_name(format!(
        "pre-restore-{}",
        crate::backup::suggested_file_name()
    ));
    create_library_backup_at(data_dir, download_dir, db, &safety)?;
    let manifest = crate::backup::restore_backup(source, data_dir)?;
    log(
        "backup",
        format!(
            "restored from={} safety={} torrents={} plugins={}",
            source.display(),
            safety.display(),
            manifest.counts.torrents,
            manifest.counts.plugins
        ),
    );
    Ok(manifest)
}

impl AppPaths {
    pub fn app_default() -> Self {
        let base = dirs::data_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        let new_dir = base.join("swarmio");
        let legacy_dir = base.join("torrent-video-player");
        let data_dir = if !new_dir.exists()
            && legacy_dir.exists()
            && std::fs::rename(&legacy_dir, &new_dir).is_err()
        {
            legacy_dir
        } else {
            new_dir
        };
        Self {
            database_path: data_dir.join("library.sqlite3"),
            torrent_state_dir: data_dir.join("torrent-state"),
            data_dir,
            default_download_dir: default_download_dir(),
        }
    }

    pub fn custom(data_dir: PathBuf, download_dir: PathBuf) -> Self {
        Self {
            database_path: data_dir.join("library.sqlite3"),
            torrent_state_dir: data_dir.join("torrent-state"),
            data_dir,
            default_download_dir: download_dir,
        }
    }
}

#[derive(Clone, Debug)]
struct PendingRequest {
    provisional_id: String,
    restore: Option<RestoreTarget>,
    /// Search plugin that handed this torrent over, kept for attribution.
    source_engine: Option<String>,
    /// `Some(true)` forces playback when the torrent resolves (explicit Play
    /// from a search result), `Some(false)` suppresses it (Add to Library),
    /// `None` follows the autoplay setting.
    autoplay: Option<bool>,
}

#[derive(Clone, Debug)]
struct RestoreTarget {
    selected_file: Option<usize>,
    selected_files: Vec<usize>,
    saved_status: TorrentStatus,
    added_at: i64,
    priority: i64,
    /// True for an explicit user Retry/Resume; false for startup restore,
    /// which must honour resume_downloads_on_start.
    resume: bool,
}

#[derive(Clone, Debug)]
struct PendingRestore {
    file_index: usize,
    /// When true, open playback for the restored file as soon as the stream is
    /// ready (opening a cleaned item). False keeps the old download-only
    /// Re-download behaviour.
    autoplay: bool,
    start_position: Option<f64>,
    /// Info hash this restore resolves to, so cleanup gating can tell which
    /// torrent an active request refers to.
    info_hash: String,
}

#[derive(Clone, Debug, PartialEq)]
enum PlaybackIdentity {
    Torrent {
        id: String,
        file_index: usize,
        title: String,
    },
    Local {
        path: PathBuf,
        title: String,
    },
}

/// How often automatic plugin update checks run while the app stays open.
pub const PLUGIN_AUTO_UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// How often the background release check runs while the app stays open.
pub const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

pub struct AppCoordinator {
    state: AppState,
    manager: TorrentManager,
    library: LibraryManager,
    player: PlayerController,
    event_tx: Sender<AppEvent>,
    event_rx: Receiver<AppEvent>,
    pending: HashMap<String, PendingRequest>,
    /// Library restores waiting for metadata, keyed by the torrent request id
    /// that initiated them: a request may only consume its own restore, so a
    /// stale entry can never hijack a later add of the same magnet.
    pending_restores: HashMap<String, PendingRestore>,
    cancelled_requests: HashSet<String>,
    next_request_id: u64,
    last_stats_poll: Instant,
    last_position_save: Instant,
    playback_identity: Option<PlaybackIdentity>,
    /// Screen to return to when the user presses Back in the player.
    player_return_screen: Screen,
    /// Playback-aware download priority and pause bookkeeping.
    playback_downloads: playback_downloads::PlaybackDownloads,
    pending_play_position: Option<f64>,
    last_saved_error: Option<String>,
    shutdown_done: bool,
    /// Deadline for finishing the closing animation of media details.
    media_details_exit_deadline: Option<Instant>,
    test_initial_peers: Option<Vec<std::net::SocketAddr>>,
    thumbnail_dir: PathBuf,
    thumbnail_attempts: HashSet<(String, usize)>,
    local_thumbnail_attempts: HashSet<PathBuf>,
    /// Generation currently running for a torrent thumbnail.
    thumbnail_inflight: HashSet<(String, usize)>,
    /// Generation currently running for a local thumbnail.
    local_thumbnail_inflight: HashSet<PathBuf>,
    /// qBittorrent Nova plugin manager (installed plugins, search, handoff).
    search: SearchPluginManager,
    search_data_dir: PathBuf,
    search_db: Option<Arc<Database>>,
    search_cancel: Option<Arc<AtomicBool>>,
    search_next_id: u64,
    /// Last automatic plugin update pass; periodic checks compare against this.
    last_auto_plugin_update: Instant,
    /// True while an automatic update pass is running in its background thread.
    auto_plugin_update_running: bool,
    /// Last background release check; periodic checks compare against this.
    last_update_check: Instant,
    /// True while the GitHub release lookup is running.
    update_check_running: bool,
    /// True while the release archive is downloading/staging.
    update_download_running: bool,
    /// Active asset rules (configurable extension lists).
    media_rules: MediaRules,
    /// Third-party metadata providers (keys, quota ledger, cache).
    provider_service: Arc<ProviderService>,
    /// Serial queue of external metadata lookups (one request batch at a time
    /// so free-tier quotas and rate limits are respected).
    external_queue: VecDeque<(String, ExternalQuery)>,
    /// Whether a lookup task is currently running.
    external_active: bool,
    /// Cache directory for validated poster/artwork renderings.
    artwork_dir: PathBuf,
    /// Directory for retrieved external subtitle files.
    subtitle_dir: PathBuf,
    /// In-memory metadata inspection cache keyed by infohash.
    inspections: HashMap<String, Inspection>,
    /// `.torrent` files fetched through plugin handlers during inspection,
    /// reused by a later handoff.
    prefetched_torrents: HashMap<String, PathBuf>,
    /// A result the user asked to open while its inspection is still running.
    pending_open: Option<PendingOpen>,
    /// Artwork/asset fetches in flight (dedupe by artwork id / subtitle id).
    artwork_inflight: HashSet<String>,
    subtitle_inflight: HashSet<String>,
    external_inflight: HashSet<String>,
    /// Shared worker pool + cancellation flag for the active inspection queue.
    inspect_pool: Option<Arc<discover::InspectionPool>>,
    /// Whether the automatic subtitle choice has been applied for the current
    /// playback.
    auto_subtitle_done: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingOpen {
    pub link: String,
    pub engine: String,
    pub autoplay: bool,
    pub key: String,
}

impl AppCoordinator {
    pub fn new(paths: AppPaths) -> Result<Self> {
        log("coordinator", "AppCoordinator::new starting");
        let thumbnail_dir = paths.data_dir.join("thumbnails");
        let mut startup_error: Option<String> = None;
        if crate::backup::apply_pending_restore(&paths.data_dir) {
            log("backup", "installed the restored library database");
        }
        let db = match Database::open(&paths.database_path) {
            Ok(db) => {
                log(
                    "db",
                    format!("database opened: {}", paths.database_path.display()),
                );
                Some(Arc::new(db))
            }
            Err(e) => {
                log("db", format!("database open failed: {e}"));
                startup_error = Some(format!(
                    "database unavailable ({}), running without persistence",
                    e
                ));
                None
            }
        };
        let library = LibraryManager::new(db.clone());
        let search_db = db.clone();
        let (mut settings, settings_issues) = library.load_settings_report();
        if settings.download_dir.as_os_str().is_empty() {
            settings.download_dir = paths.default_download_dir.clone();
        }
        log(
            "coordinator",
            format!(
                "settings download_dir={} max_concurrent={} download_limit_kbps={:?} upload_limit_kbps={:?} resume_on_start={} restore_position={} autoplay={} volume={:.0}",
                settings.download_dir.display(),
                settings.max_concurrent_downloads,
                settings.download_speed_limit_kbps,
                settings.upload_speed_limit_kbps,
                settings.resume_downloads_on_start,
                settings.restore_playback_position,
                settings.autoplay_on_open,
                settings.volume
            ),
        );
        let session_config = SessionConfig::app(
            settings.download_dir.clone(),
            Some(paths.torrent_state_dir.clone()),
        );
        let ownership_tracker = Arc::new(DatabaseFileTracker::new(db.clone()));
        let manager = TorrentManager::with_tracker(session_config, Some(ownership_tracker))
            .map_err(|e| AppError::Torrent(format!("failed to start torrent engine: {e}")))?;
        log(
            "torrent",
            format!(
                "session started torrent_state={} download_dir={}",
                paths.torrent_state_dir.display(),
                settings.download_dir.display()
            ),
        );

        let (event_tx, event_rx) = mpsc::channel();
        let player = PlayerController::new();
        let mut state = AppState::new(settings);
        state.update.staged_version = crate::updater::staged_version(&paths.data_dir);
        state.history = library.history(100);
        log(
            "coordinator",
            format!("loaded {} playback history entries", state.history.len()),
        );
        for issue in settings_issues {
            state.error(issue);
        }
        if let Some(err) = startup_error {
            state.error(err);
        }

        let rules = MediaRules::from_settings(state.settings.video_extensions.as_deref());
        let provider_service = Arc::new(ProviderService::new(
            &paths.data_dir,
            db.clone(),
            state.settings.external_metadata_enabled,
        ));
        state.providers = provider_service.statuses();
        state.providers_state = ProviderStatusLoad::Loaded;
        let mut coordinator = Self {
            state,
            manager,
            library,
            player,
            event_tx,
            event_rx,
            pending: HashMap::new(),
            pending_restores: HashMap::new(),
            cancelled_requests: HashSet::new(),
            next_request_id: 1,
            last_stats_poll: Instant::now() - Duration::from_secs(10),
            last_position_save: Instant::now() - Duration::from_secs(10),
            playback_identity: None,
            player_return_screen: Screen::Home,
            playback_downloads: playback_downloads::PlaybackDownloads::default(),
            pending_play_position: None,
            last_saved_error: None,
            shutdown_done: false,
            media_details_exit_deadline: None,
            test_initial_peers: None,
            thumbnail_dir,
            thumbnail_attempts: HashSet::new(),
            local_thumbnail_attempts: HashSet::new(),
            thumbnail_inflight: HashSet::new(),
            local_thumbnail_inflight: HashSet::new(),
            search: SearchPluginManager::new(&paths.data_dir, db.clone()),
            search_data_dir: paths.data_dir.clone(),
            search_db,
            search_cancel: None,
            search_next_id: 1,
            last_auto_plugin_update: Instant::now(),
            auto_plugin_update_running: false,
            last_update_check: Instant::now(),
            update_check_running: false,
            update_download_running: false,
            media_rules: rules,
            provider_service,
            external_queue: VecDeque::new(),
            external_active: false,
            artwork_dir: paths.data_dir.join("artwork"),
            subtitle_dir: paths.data_dir.join("subtitles"),
            inspections: HashMap::new(),
            prefetched_torrents: HashMap::new(),
            pending_open: None,
            artwork_inflight: HashSet::new(),
            subtitle_inflight: HashSet::new(),
            external_inflight: HashSet::new(),
            inspect_pool: None,
            auto_subtitle_done: false,
        };
        coordinator.spawn_search_plugin_refresh();
        if coordinator.state.settings.plugin_auto_update {
            coordinator.auto_plugin_update_running = true;
            coordinator.spawn_search_plugin_auto_update();
        }
        coordinator.restore_saved_torrents();
        coordinator.recover_managed_cleanup();
        coordinator.load_media_library();
        log("coordinator", "AppCoordinator ready");
        Ok(coordinator)
    }

    /// Build a coordinator suitable for tests with a local-only torrent session.
    pub fn new_local_test(data_dir: PathBuf, download_dir: PathBuf) -> Result<Self> {
        let paths = AppPaths::custom(data_dir, download_dir.clone());
        let thumbnail_dir = paths.data_dir.join("thumbnails");
        crate::backup::apply_pending_restore(&paths.data_dir);
        let db = Database::open(&paths.database_path).ok().map(Arc::new);
        let search_db = db.clone();
        let provider_db = db.clone();
        let ownership_db = db.clone();
        let library = LibraryManager::new(db);
        let (settings, settings_issues) = library.load_settings_report();
        let session_config =
            SessionConfig::local_test(download_dir, Some(([127, 0, 0, 1], 0).into()));
        let ownership_tracker = Arc::new(DatabaseFileTracker::new(ownership_db));
        let manager = TorrentManager::with_tracker(session_config, Some(ownership_tracker))?;
        let (event_tx, event_rx) = mpsc::channel();
        let player = PlayerController::new();
        let mut state = AppState::new(settings);
        state.update.staged_version = crate::updater::staged_version(&paths.data_dir);
        state.history = library.history(100);
        for issue in settings_issues {
            state.error(issue);
        }
        let rules = MediaRules::from_settings(state.settings.video_extensions.as_deref());
        let provider_service = Arc::new(ProviderService::new(
            &paths.data_dir,
            provider_db,
            state.settings.external_metadata_enabled,
        ));
        state.providers = provider_service.statuses();
        state.providers_state = ProviderStatusLoad::Loaded;
        let mut coordinator = Self {
            state,
            manager,
            library,
            player,
            event_tx,
            event_rx,
            pending: HashMap::new(),
            pending_restores: HashMap::new(),
            cancelled_requests: HashSet::new(),
            next_request_id: 1,
            last_stats_poll: Instant::now() - Duration::from_secs(10),
            last_position_save: Instant::now() - Duration::from_secs(10),
            playback_identity: None,
            player_return_screen: Screen::Home,
            playback_downloads: playback_downloads::PlaybackDownloads::default(),
            pending_play_position: None,
            last_saved_error: None,
            shutdown_done: false,
            media_details_exit_deadline: None,
            test_initial_peers: None,
            thumbnail_dir,
            thumbnail_attempts: HashSet::new(),
            local_thumbnail_attempts: HashSet::new(),
            thumbnail_inflight: HashSet::new(),
            local_thumbnail_inflight: HashSet::new(),
            search: SearchPluginManager::new(&paths.data_dir, search_db.clone()),
            search_data_dir: paths.data_dir.clone(),
            search_db,
            search_cancel: None,
            search_next_id: 1,
            last_auto_plugin_update: Instant::now(),
            auto_plugin_update_running: false,
            last_update_check: Instant::now(),
            update_check_running: false,
            update_download_running: false,
            media_rules: rules,
            provider_service,
            external_queue: VecDeque::new(),
            external_active: false,
            artwork_dir: paths.data_dir.join("artwork"),
            subtitle_dir: paths.data_dir.join("subtitles"),
            inspections: HashMap::new(),
            prefetched_torrents: HashMap::new(),
            pending_open: None,
            artwork_inflight: HashSet::new(),
            subtitle_inflight: HashSet::new(),
            external_inflight: HashSet::new(),
            inspect_pool: None,
            auto_subtitle_done: false,
        };
        // Nothing is playing at startup, so the idle cap applies from the first
        // byte (the user's limit when automatic management is off).
        coordinator.apply_download_cap();
        coordinator.spawn_search_plugin_refresh();
        if coordinator.state.settings.plugin_auto_update {
            coordinator.auto_plugin_update_running = true;
            coordinator.spawn_search_plugin_auto_update();
        }
        coordinator.restore_saved_torrents();
        coordinator.recover_managed_cleanup();
        coordinator.load_media_library();
        Ok(coordinator)
    }

    /// Test helper: seed initial peers for local seeding tests.
    pub fn set_initial_peers_for_test(&mut self, peers: Vec<std::net::SocketAddr>) {
        self.test_initial_peers = Some(peers);
    }

    /// Test helper: initialize the mpv backend headlessly without opening media.
    pub fn ensure_headless_player_for_test(&mut self) -> Result<()> {
        if !self.player.has_backend() {
            self.player
                .ensure_headless_backend(self.state.settings.volume)?;
        }
        Ok(())
    }

    /// Start a background check for a newer GitHub release. Auto-update
    /// downloads and stages the matching archive; the swap happens on restart.
    pub fn check_for_updates(&mut self) {
        if self.update_check_running
            || self.update_download_running
            || self.state.update.staged_version.is_some()
        {
            return;
        }
        self.update_check_running = true;
        self.last_update_check = Instant::now();
        self.state.update.checking = true;
        self.state.update.error = None;
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let (release, error) = match crate::updater::check_latest_release() {
                Ok(release) => (release, None),
                Err(error) => (None, Some(error)),
            };
            let _ = tx.send(AppEvent::UpdateCheckFinished { release, error });
        });
    }

    fn spawn_update_download(&mut self, release: crate::updater::UpdateRelease) {
        if self.update_download_running {
            return;
        }
        self.update_download_running = true;
        self.state.update.downloading = true;
        self.state.update.available_version = Some(release.version.clone());
        self.state.update.release_url = Some(release.html_url.clone());
        let data_dir = self.data_dir().to_path_buf();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let version = release.version.clone();
            let (version, error) = match crate::updater::download_and_stage(&data_dir, &release) {
                Ok(()) => (Some(version), None),
                Err(error) => (None, Some(error)),
            };
            let _ = tx.send(AppEvent::UpdateDownloadFinished { version, error });
        });
    }

    /// Application data directory (parent of the thumbnail cache).
    pub fn data_dir(&self) -> &Path {
        self.thumbnail_dir
            .parent()
            .unwrap_or_else(|| Path::new("."))
    }

    pub fn thumbnail_for_torrent(&self, info_hash: &str, file_index: usize) -> Option<PathBuf> {
        let path = thumbnails::torrent_thumbnail_path(&self.thumbnail_dir, info_hash, file_index);
        path.exists().then_some(path)
    }

    pub fn thumbnail_for_local(&self, source: &Path) -> Option<PathBuf> {
        let path = thumbnails::local_thumbnail_path(&self.thumbnail_dir, source);
        path.exists().then_some(path)
    }

    /// Cached last played frame for a history entry, when one was captured.
    pub fn last_frame_for_history(
        &self,
        torrent_id: Option<&str>,
        file_index: Option<usize>,
        source_path: Option<&str>,
    ) -> Option<PathBuf> {
        if let (Some(torrent_id), Some(file_index)) = (torrent_id, file_index) {
            let info_hash = self
                .state
                .torrent(torrent_id)
                .map(|t| t.info_hash.clone())
                .or_else(|| {
                    self.state
                        .media_items
                        .iter()
                        .find(|item| {
                            item.torrent_id == torrent_id
                                && item.video.torrent_file_index == file_index
                        })
                        .map(|item| item.info_hash.clone())
                })
                .unwrap_or_else(|| torrent_id.to_string());
            let path =
                thumbnails::torrent_last_frame_path(&self.thumbnail_dir, &info_hash, file_index);
            if path.is_file() {
                return Some(path);
            }
        }
        let source = source_path.map(Path::new)?;
        let path = thumbnails::local_last_frame_path(&self.thumbnail_dir, source);
        path.is_file().then_some(path)
    }

    fn capture_last_frame(&mut self) {
        let Some(identity) = self.playback_identity.clone() else {
            return;
        };
        let output = match identity {
            PlaybackIdentity::Torrent { id, file_index, .. } => {
                let Some(info_hash) = self
                    .state
                    .torrent(&id)
                    .map(|t| t.info_hash.clone())
                    .or_else(|| (id.len() == 40).then_some(id.clone()))
                else {
                    return;
                };
                thumbnails::torrent_last_frame_path(&self.thumbnail_dir, &info_hash, file_index)
            }
            PlaybackIdentity::Local { path, .. } => {
                thumbnails::local_last_frame_path(&self.thumbnail_dir, &path)
            }
        };
        if let Err(error) = self.player.capture_frame(&output) {
            log(
                "thumbnail",
                format!(
                    "last frame capture skipped output={}: {error}",
                    output.display()
                ),
            );
        }
    }

    fn maybe_spawn_local_thumbnail(&mut self, path: &Path) {
        let output = thumbnails::local_thumbnail_path(&self.thumbnail_dir, path);
        if output.exists() || !path.is_file() {
            return;
        }
        if !self.local_thumbnail_attempts.insert(path.to_path_buf()) {
            return;
        }
        log(
            "thumbnail",
            format!(
                "spawn local thumbnail source={} output={}",
                path.display(),
                output.display()
            ),
        );
        self.local_thumbnail_inflight.insert(path.to_path_buf());
        self.spawn_thumbnail(path.to_path_buf(), output, None, Some(path.to_path_buf()));
    }

    fn maybe_spawn_torrent_thumbnail(&mut self, torrent_id: &str, file_index: usize) {
        let Some(info_hash) = self.state.torrent(torrent_id).map(|t| t.info_hash.clone()) else {
            return;
        };
        let output =
            thumbnails::torrent_thumbnail_path(&self.thumbnail_dir, &info_hash, file_index);
        if output.exists() {
            return;
        }
        let Some(source) = self.manager.output_path(torrent_id, file_index) else {
            return;
        };
        if !source.is_file() || !self.manager.is_file_complete(torrent_id, file_index) {
            return;
        }
        if !self
            .thumbnail_attempts
            .insert((info_hash.clone(), file_index))
        {
            return;
        }
        log(
            "thumbnail",
            format!(
                "spawn torrent thumbnail id={torrent_id} file_index={file_index} source={} output={}",
                source.display(),
                output.display()
            ),
        );
        self.thumbnail_inflight.insert((info_hash, file_index));
        self.spawn_thumbnail(
            source,
            output,
            Some((torrent_id.to_string(), file_index)),
            None,
        );
    }

    fn spawn_thumbnail(
        &self,
        source: PathBuf,
        output: PathBuf,
        torrent: Option<(String, usize)>,
        local_path: Option<PathBuf>,
    ) {
        let events = self.event_tx.clone();
        std::thread::spawn(
            move || match thumbnails::generate_thumbnail(&source, &output) {
                Ok(()) => {
                    let (torrent_id, file_index) = match torrent {
                        Some((id, fi)) => (Some(id), Some(fi)),
                        None => (None, None),
                    };
                    let _ = events.send(AppEvent::ThumbnailReady {
                        torrent_id,
                        file_index,
                        local_path,
                    });
                }
                Err(e) => {
                    log("thumbnail", format!("thumbnail skipped: {e}"));
                    tracing::debug!("thumbnail skipped: {e}");
                    // Tell the UI the attempt finished without artwork so it
                    // stops showing the loading skeleton. The attempt stays in
                    // the attempt set, so rendering never restarts generation.
                    let (torrent_id, file_index) = match torrent {
                        Some((id, fi)) => (Some(id), Some(fi)),
                        None => (None, None),
                    };
                    let _ = events.send(AppEvent::ThumbnailFailed {
                        torrent_id,
                        file_index,
                        local_path,
                    });
                }
            },
        );
    }

    fn clear_thumbnail_inflight(
        &mut self,
        torrent_id: Option<&str>,
        file_index: Option<usize>,
        local_path: Option<&Path>,
    ) {
        if let Some(path) = local_path {
            self.local_thumbnail_inflight.remove(path);
        }
        if let (Some(torrent_id), Some(file_index)) = (torrent_id, file_index)
            && let Some(info_hash) = self.state.torrent(torrent_id).map(|t| t.info_hash.clone())
        {
            self.thumbnail_inflight.remove(&(info_hash, file_index));
        }
    }

    /// Marks a torrent thumbnail as actively generating. Test-only hook so the
    /// screenshot harness can render the real Pending branch without starting
    /// a thumbnail thread.
    #[doc(hidden)]
    pub fn mark_thumbnail_inflight_for_test(&mut self, info_hash: &str, file_index: usize) {
        self.thumbnail_inflight
            .insert((info_hash.to_string(), file_index));
    }

    /// Test hook: mark a provider metadata lookup as in flight for an item.
    pub fn mark_metadata_inflight_for_test(&mut self, info_hash: &str) {
        self.external_inflight.insert(info_hash.to_string());
    }

    /// Test hook: deliver an event as if a background worker sent it.
    pub fn push_event_for_test(&self, event: AppEvent) {
        let _ = self.event_tx.send(event);
    }

    /// Presentation state of a torrent's generated thumbnail.
    pub fn artwork_state_for_torrent(&self, info_hash: &str, file_index: usize) -> ArtworkState {
        let path = thumbnails::torrent_thumbnail_path(&self.thumbnail_dir, info_hash, file_index);
        if path.exists() {
            return ArtworkState::Ready(path);
        }
        if self
            .thumbnail_inflight
            .contains(&(info_hash.to_string(), file_index))
        {
            ArtworkState::Pending
        } else {
            ArtworkState::Unavailable
        }
    }

    /// Presentation state of a local file's generated thumbnail.
    pub fn artwork_state_for_local(&self, source: &Path) -> ArtworkState {
        let path = thumbnails::local_thumbnail_path(&self.thumbnail_dir, source);
        if path.exists() {
            return ArtworkState::Ready(path);
        }
        if self
            .local_thumbnail_inflight
            .contains(&source.to_path_buf())
        {
            ArtworkState::Pending
        } else {
            ArtworkState::Unavailable
        }
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn manager(&self) -> &TorrentManager {
        &self.manager
    }

    pub fn library(&self) -> &LibraryManager {
        &self.library
    }

    pub fn player(&self) -> &PlayerController {
        &self.player
    }

    pub fn player_mut(&mut self) -> &mut PlayerController {
        &mut self.player
    }

    pub fn event_sender(&self) -> Sender<AppEvent> {
        self.event_tx.clone()
    }

    pub fn navigate(&mut self, screen: Screen) {
        log("ui", format!("navigate screen={screen:?}"));
        let was_player = self.state.screen == Screen::Player;
        if screen == Screen::Player && !was_player {
            // Remember where the user came from so Back can return there.
            self.player_return_screen = self.state.screen;
        }
        self.state.screen = screen;
        if was_player && screen != Screen::Player {
            // Leaving the player is leaving playback: give the bandwidth and
            // the paused downloads back.
            self.playback_downloads_stopped();
        }
        if screen == Screen::Player && !was_player {
            self.resume_playback_downloads_for_loaded_stream();
        }
    }

    /// Screen Back in the player returns to.
    pub fn player_return_screen(&self) -> Screen {
        self.player_return_screen
    }

    /// Switch to the Player screen while remembering the origin screen.
    fn enter_player_screen(&mut self) {
        if self.state.screen != Screen::Player {
            self.player_return_screen = self.state.screen;
        }
        self.state.screen = Screen::Player;
    }

    /// When the Player screen is re-entered for a stream that is still loaded
    /// (paused or playing), restore playback-download priority for it.
    fn resume_playback_downloads_for_loaded_stream(&mut self) {
        if !matches!(
            self.state.player.status,
            PlaybackStatus::Playing | PlaybackStatus::Paused
        ) {
            return;
        }
        if let (Some(torrent_id), Some(file_index)) = (
            self.state.player.torrent_id.clone(),
            self.state.player.file_index,
        ) {
            self.playback_downloads_started(&torrent_id, file_index);
        }
    }

    /// Back in the player: keep your place. Saves the position, pauses a
    /// playing stream (the stream stays loaded), restores download limits and
    /// returns to the screen the player was opened from. `StopPlayback`
    /// remains the explicit stop-and-go-Home action.
    fn leave_player(&mut self) {
        let status = self.state.player.status;
        self.save_playback_position(true);
        let target = self.player_return_screen;
        match status {
            PlaybackStatus::Playing
            | PlaybackStatus::Buffering
            | PlaybackStatus::Seeking
            | PlaybackStatus::Opening => {
                if let Err(e) = self.player.pause() {
                    self.state.error(e.to_string());
                }
                self.sync_player_state();
                self.save_playback_position(true);
                self.playback_downloads_stopped();
                self.state.screen = target;
                log(
                    "ui",
                    format!("screen -> {target:?} (player left paused, stream kept)"),
                );
            }
            PlaybackStatus::Paused => {
                self.playback_downloads_stopped();
                self.state.screen = target;
                log(
                    "ui",
                    format!("screen -> {target:?} (player left paused, stream kept)"),
                );
            }
            _ => {
                if let Err(e) = self.player.stop() {
                    self.state.error(e.to_string());
                }
                self.playback_identity = None;
                self.playback_downloads_stopped();
                self.sync_player_state();
                self.state.screen = target;
                log("ui", format!("screen -> {target:?} (player closed)"));
                self.cleanup_managed_downloads("player closed");
            }
        }
    }

    pub fn select_torrent(&mut self, id: String) {
        log("ui", format!("select torrent id={id}"));
        self.state.selected_torrent = Some(id);
        self.state.screen = Screen::TorrentDetails;
    }

    pub fn clear_notification(&mut self) {
        self.state.notification = None;
    }

    pub fn report_error(&mut self, message: impl Into<String>) {
        self.state.error(message);
    }

    pub fn report_notice(&mut self, message: impl Into<String>) {
        self.state.notify(message);
    }

    fn backup_database(&self) -> std::result::Result<Arc<Database>, String> {
        self.search_db
            .clone()
            .or_else(|| self.library.db().cloned())
            .ok_or_else(|| "the library database is not available".to_string())
    }

    /// Write a `.swarmiobackup` of the library database, plugins, posters and
    /// torrent resume state into `target`, on the UI thread.
    pub fn create_library_backup(
        &mut self,
        target: &Path,
    ) -> std::result::Result<crate::backup::BackupManifest, String> {
        let db = self.backup_database()?;
        create_library_backup_at(
            &self.search_data_dir,
            &self.state.settings.download_dir,
            &db,
            target,
        )
    }

    /// Restore a `.swarmiobackup` over the current data directory, on the UI
    /// thread. Writes a `pre-restore-*.swarmiobackup` next to `source` first; the
    /// running process keeps its old database until the app restarts.
    pub fn restore_library_backup(
        &mut self,
        source: &Path,
    ) -> std::result::Result<crate::backup::BackupManifest, String> {
        let db = self.backup_database()?;
        let manifest = restore_library_backup_at(
            &self.search_data_dir,
            &self.state.settings.download_dir,
            &db,
            source,
        )?;
        self.search.reload_from_disk();
        Ok(manifest)
    }

    /// Start a library backup in a background thread; clears
    /// `backup_creating` when [`AppEvent::BackupCreated`] arrives.
    fn spawn_library_backup(&mut self, target: PathBuf) {
        self.spawn_library_backup_inner(target, false);
    }

    fn spawn_library_backup_inner(&mut self, target: PathBuf, panic_for_test: bool) {
        let Some(db) = self.backup_database().ok() else {
            self.state
                .error("Backup failed: the library database is not available");
            self.state.backup_creating = false;
            return;
        };
        let data_dir = self.search_data_dir.clone();
        let download_dir = self.state.settings.download_dir.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::BackupCreated {
                ok: false,
                message: "Backup failed: worker panicked unexpectedly".to_string(),
            });
            if panic_for_test {
                panic!("injected backup worker panic");
            }
            let event = match create_library_backup_at(&data_dir, &download_dir, &db, &target) {
                Ok(manifest) => AppEvent::BackupCreated {
                    ok: true,
                    message: format!(
                        "Backup saved: {} torrents, {} media items, {} plugins.",
                        manifest.counts.torrents,
                        manifest.counts.media_items,
                        manifest.counts.plugins
                    ),
                },
                Err(error) => AppEvent::BackupCreated {
                    ok: false,
                    message: format!("Backup failed: {error}"),
                },
            };
            let _ = tx.send(event);
            guard.disarm();
        });
    }

    /// Start a library restore in a background thread; clears
    /// `backup_restoring` when [`AppEvent::BackupRestored`] arrives.
    fn spawn_library_restore(&mut self, source: PathBuf) {
        self.spawn_library_restore_inner(source, false);
    }

    fn spawn_library_restore_inner(&mut self, source: PathBuf, panic_for_test: bool) {
        let Some(db) = self.backup_database().ok() else {
            self.state
                .error("Restore failed: the library database is not available");
            self.state.backup_restoring = false;
            return;
        };
        let data_dir = self.search_data_dir.clone();
        let download_dir = self.state.settings.download_dir.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::BackupRestored {
                ok: false,
                message: "Restore failed: worker panicked unexpectedly".to_string(),
            });
            if panic_for_test {
                panic!("injected restore worker panic");
            }
            let event = match restore_library_backup_at(&data_dir, &download_dir, &db, &source) {
                Ok(manifest) => AppEvent::BackupRestored {
                    ok: true,
                    message: format!(
                        "Restored {} torrents, {} media items and {} plugins. Restart Swarmio to load the restored library.",
                        manifest.counts.torrents,
                        manifest.counts.media_items,
                        manifest.counts.plugins
                    ),
                },
                Err(error) => AppEvent::BackupRestored {
                    ok: false,
                    message: format!("Restore failed: {error}"),
                },
            };
            let _ = tx.send(event);
            guard.disarm();
        });
    }

    /// Persist the user's light/dark theme choice without going through the
    /// settings form or showing a save toast.
    pub fn set_theme_preference(&mut self, theme: &str) {
        if self.state.settings.theme == theme {
            return;
        }
        self.state.settings.theme = theme.to_string();
        if let Err(e) = self.library.save_settings(&self.state.settings) {
            self.state
                .error(format!("Failed to save theme preference: {e}"));
        }
    }

    /// Persisted state of the collapsible left navigation rail.
    pub fn sidebar_collapsed(&self) -> bool {
        self.library
            .db()
            .and_then(|db| db.get_setting("sidebar_collapsed").ok().flatten())
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    }

    /// Persist the collapse state of the left navigation rail.
    pub fn set_sidebar_collapsed(&mut self, collapsed: bool) {
        let Some(db) = self.library.db() else {
            return;
        };
        if let Err(e) = db.set_setting("sidebar_collapsed", if collapsed { "1" } else { "0" }) {
            self.state
                .error(format!("Failed to save sidebar preference: {e}"));
        }
    }

    pub fn state_mut(&mut self) -> &mut AppState {
        &mut self.state
    }

    pub fn set_screen(&mut self, screen: Screen) {
        log("ui", format!("set screen={screen:?}"));
        self.state.screen = screen;
    }

    fn restore_saved_torrents(&mut self) {
        let saved = self.library.saved_torrents();
        log(
            "restore",
            format!("found {} saved torrent(s) to restore", saved.len()),
        );
        for item in saved {
            let saved_files = self.library.saved_torrent_files(&item.info_hash);
            let mut selected_files: Vec<usize> = saved_files
                .iter()
                .filter(|f| f.selected)
                .map(|f| f.file_index)
                .collect();
            let selected_file = item
                .selected_file
                .filter(|sel| saved_files.iter().any(|f| f.file_index == *sel))
                .or_else(|| selected_files.first().copied());
            if let Some(sel) = selected_file
                && !selected_files.contains(&sel)
            {
                selected_files.push(sel);
            }
            selected_files.sort_unstable();
            selected_files.dedup();
            let files: Vec<TorrentFileEntry> = saved_files
                .into_iter()
                .map(|f| TorrentFileEntry {
                    file_index: f.file_index,
                    relative_path: f.relative_path,
                    size: f.file_size,
                    selected: selected_files.contains(&f.file_index),
                    is_video: f.is_video,
                })
                .collect();
            let saved_status = TorrentStatus::from_db_str(&item.status);
            let view = TorrentView {
                id: item.info_hash.clone(),
                info_hash: item.info_hash.clone(),
                name: item.torrent_name.clone(),
                source_reference: item.source_reference.clone(),
                source_engine: item.source_engine.clone(),
                download_dir: PathBuf::from(&item.download_directory),
                status: saved_status,
                priority: item.priority,
                files,
                selected_file,
                stats: DownloadStats::default(),
                error: None,
                added_at: item.added_at,
                updated_at: item.updated_at,
            };
            log(
                "restore",
                format!(
                    "restoring id={} name={:?} saved_status={:?} selected_file={:?} selected_files={:?} download_dir={} source={}",
                    item.info_hash,
                    item.torrent_name,
                    saved_status,
                    selected_file,
                    selected_files,
                    item.download_directory,
                    item.source_reference
                ),
            );
            if self.saved_torrent_is_cleaned(&item.info_hash, &selected_files) {
                // Its managed files were cleaned: keep the library/torrent row
                // for metadata and re-download, but do not restore/re-download
                // it automatically at startup.
                self.state.upsert_torrent(view);
                self.state.cleaned_torrents.insert(item.info_hash.clone());
                log(
                    "restore",
                    format!(
                        "skipping cleaned torrent id={} until the user opens it",
                        item.info_hash
                    ),
                );
                continue;
            }
            self.state.upsert_torrent(view);

            let input = match parse_torrent_input(&item.source_reference) {
                Ok(input) => input,
                Err(e) => {
                    log(
                        "restore",
                        format!("invalid saved source for id={}: {e}", item.info_hash),
                    );
                    if let Some(view) = self.state.torrent_mut(&item.info_hash) {
                        view.status = TorrentStatus::Failed;
                        view.error = Some(crate::core::errors::redact_sensitive(&format!(
                            "saved source is invalid: {e}"
                        )));
                    }
                    continue;
                }
            };
            let request_id = self.alloc_request_id();
            self.pending.insert(
                request_id.clone(),
                PendingRequest {
                    provisional_id: item.info_hash.clone(),
                    source_engine: item.source_engine.clone(),
                    restore: Some(RestoreTarget {
                        selected_file,
                        selected_files: selected_files.clone(),
                        saved_status,
                        added_at: item.added_at,
                        priority: item.priority,
                        resume: false,
                    }),
                    autoplay: None,
                },
            );
            log(
                "restore",
                format!(
                    "spawn restore resolve request_id={} id={}",
                    request_id, item.info_hash
                ),
            );
            self.state
                .restoring_torrents
                .insert(request_id.clone(), item.info_hash.clone());
            let params = self.add_params();
            self.manager.spawn_resolve(
                request_id,
                input,
                item.source_reference.clone(),
                PathBuf::from(&item.download_directory),
                params,
                self.event_tx.clone(),
            );
        }
        log("restore", "saved torrent restore requests scheduled");
    }

    fn alloc_request_id(&mut self) -> String {
        let id = format!("req-{}", self.next_request_id);
        self.next_request_id += 1;
        id
    }

    fn add_params(&self) -> AddTorrentParams {
        let to_rate = |kbps: Option<u32>| -> Option<NonZeroU32> {
            kbps.and_then(|v| NonZeroU32::new(v.saturating_mul(1024).max(1)))
        };
        AddTorrentParams {
            initial_peers: self.test_initial_peers.clone(),
            disable_trackers: false,
            ratelimits: LimitsConfig {
                download_bps: to_rate(self.state.settings.download_speed_limit_kbps),
                upload_bps: to_rate(self.state.settings.upload_speed_limit_kbps),
            },
            metadata_timeout: Duration::from_secs(30),
        }
    }

    pub fn submit_torrent(&mut self, reference: String, download_dir: Option<PathBuf>) {
        self.submit_torrent_with(reference, download_dir, None);
    }

    /// Submit a torrent that came from a search plugin, so the app can record
    /// where it came from.
    pub(crate) fn submit_torrent_from_engine(
        &mut self,
        reference: String,
        download_dir: Option<PathBuf>,
        autoplay: Option<bool>,
        source_engine: String,
    ) {
        let _ =
            self.submit_torrent_with_source(reference, download_dir, autoplay, Some(source_engine));
    }

    /// The already-resolved torrent for this infohash, when the app manages one
    /// in the live engine. Cleaned torrents keep their database row, but have
    /// no handle until they are restored, so they are not reusable as-is.
    fn reusable_torrent(&self, info_hash: &str) -> Option<TorrentView> {
        self.state
            .torrents
            .iter()
            .find(|t| {
                t.info_hash == info_hash
                    && !t.files.is_empty()
                    && self.manager.handle(&t.id).is_some()
            })
            .cloned()
    }

    /// Show a torrent that is already managed, playing its main video when
    /// asked to. Used instead of adding the same torrent a second time.
    fn reuse_torrent(&mut self, existing: &TorrentView, play: bool) {
        match (play, main_video_index(&existing.files)) {
            (true, Some(index)) => self.play_torrent(&existing.id, index, None),
            _ => self.select_torrent(existing.id.clone()),
        }
    }

    /// Submit a torrent with an explicit autoplay decision: `Some(true)` plays
    /// the main video as soon as metadata resolves (Play from a search
    /// result), `Some(false)` only adds it (Add to Library), `None` follows the
    /// `autoplay_on_open` setting (the normal Add Video flow).
    pub fn submit_torrent_with(
        &mut self,
        reference: String,
        download_dir: Option<PathBuf>,
        autoplay: Option<bool>,
    ) {
        let _ = self.submit_torrent_with_source(reference, download_dir, autoplay, None);
    }

    fn submit_torrent_with_source(
        &mut self,
        reference: String,
        download_dir: Option<PathBuf>,
        autoplay: Option<bool>,
        source_engine: Option<String>,
    ) -> Option<String> {
        log(
            "torrent",
            format!(
                "submit reference={} download_dir={:?}",
                reference, download_dir
            ),
        );
        let input = match parse_torrent_input(&reference) {
            Ok(input) => input,
            Err(e) => {
                self.state.error(e.to_string());
                return None;
            }
        };
        // A torrent this app already manages is never added again: the engine
        // would answer with the existing handle, but with the folder requested
        // now, which desyncs the saved path from where the files actually live.
        let known_infohash = match &input {
            TorrentInput::Magnet(raw) => crate::media::infohash_from_magnet(raw),
            TorrentInput::TorrentFile(path) => torrent_file_infohash(path),
            // A URL's infohash is only known after fetching it, so that add is
            // left to the engine's own duplicate handling.
            TorrentInput::Url(_) => None,
        };
        if let Some(existing) = known_infohash.and_then(|hash| self.reusable_torrent(&hash)) {
            log(
                "torrent",
                format!(
                    "submit reuses existing torrent id={} requested_download_dir={:?}",
                    existing.id, download_dir
                ),
            );
            self.state
                .notify("This torrent is already in your downloads");
            let idle = matches!(
                self.state.player.status,
                PlaybackStatus::Idle | PlaybackStatus::Ended | PlaybackStatus::Failed
            );
            let want_autoplay = autoplay.unwrap_or(self.state.settings.autoplay_on_open)
                && idle
                && self.player.has_backend();
            self.reuse_torrent(&existing, want_autoplay);
            return None;
        }
        let download_dir = download_dir.unwrap_or_else(|| self.state.settings.download_dir.clone());
        if let Err(e) = std::fs::create_dir_all(&download_dir) {
            self.state.error(format!(
                "cannot create download directory {}: {e}",
                download_dir.display()
            ));
            return None;
        }
        let request_id = self.alloc_request_id();
        let provisional = TorrentView {
            id: request_id.clone(),
            info_hash: String::new(),
            name: "Resolving metadata...".into(),
            source_reference: reference.clone(),
            source_engine: source_engine.clone(),
            download_dir: download_dir.clone(),
            status: TorrentStatus::ResolvingMetadata,
            priority: 0,
            files: Vec::new(),
            selected_file: None,
            stats: DownloadStats {
                total_bytes: 0,
                ..Default::default()
            },
            error: None,
            added_at: now_unix(),
            updated_at: now_unix(),
        };
        self.state.upsert_torrent(provisional);
        self.state.selected_torrent = Some(request_id.clone());
        self.state.screen = Screen::TorrentDetails;
        log("ui", "screen -> TorrentDetails (resolving metadata)");
        self.state.notification = None;

        self.pending.insert(
            request_id.clone(),
            PendingRequest {
                provisional_id: request_id.clone(),
                restore: None,
                source_engine,
                autoplay,
            },
        );
        let params = self.add_params();
        log("torrent", format!("spawn resolve request_id={request_id}"));
        self.manager.spawn_resolve(
            request_id.clone(),
            input,
            reference,
            download_dir,
            params,
            self.event_tx.clone(),
        );
        Some(request_id)
    }

    pub fn execute(&mut self, command: Command) {
        crate::logging::with_scope("cmd", || {
            log("command", format!("{command:?}"));
            match command {
                Command::OpenLocalFile { path } => self.open_local(path, 0.0),
                Command::AddTorrent {
                    reference,
                    download_dir,
                } => self.submit_torrent(reference, download_dir),
                Command::RestoreMediaSource { item_id } => self.restore_media_source(&item_id),
                Command::SelectFile {
                    torrent_id,
                    file_index,
                } => self.select_file(&torrent_id, file_index),
                Command::ToggleFileSelection {
                    torrent_id,
                    file_index,
                } => self.toggle_file_selection(&torrent_id, file_index),
                Command::SetFileSelection {
                    torrent_id,
                    file_indices,
                    selected,
                } => self.set_file_selection(&torrent_id, &file_indices, selected),
                Command::SelectAllVideos { torrent_id } => self.select_all_videos(&torrent_id),
                Command::DeselectAllVideos { torrent_id } => self.deselect_all_videos(&torrent_id),
                Command::StartDownload { torrent_id } => self.start_download(&torrent_id),
                Command::PauseDownload { torrent_id } => self.pause_download(&torrent_id),
                Command::ResumeDownload { torrent_id } => self.resume_download(&torrent_id),
                Command::RemoveTorrent {
                    torrent_id,
                    delete_files,
                } => self.remove_torrent(&torrent_id, delete_files),
                Command::RetryTorrent { torrent_id } => self.retry_torrent(&torrent_id),
                Command::SetTorrentPriority {
                    torrent_id,
                    priority,
                } => self.set_torrent_priority(&torrent_id, priority),
                Command::PlayTorrent {
                    torrent_id,
                    file_index,
                } => self.play_torrent(&torrent_id, file_index, None),
                Command::PlaybackPlay => {
                    if let Err(e) = self.player.play() {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::PlaybackPause => {
                    if let Err(e) = self.player.pause() {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                    self.save_playback_position(true);
                }
                Command::PlaybackToggle => {
                    // At end of media, "play" means replay from the start: the
                    // engine stays at EOF otherwise and nothing would happen.
                    let result = if self.player.state().status == PlaybackStatus::Ended {
                        self.player
                            .seek_absolute(0.0)
                            .and_then(|()| self.player.play())
                    } else {
                        self.player.toggle()
                    };
                    if let Err(e) = result {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                    self.save_playback_position(true);
                }
                Command::PlaybackSeek { position } => {
                    if let Err(e) = self.player.seek_absolute(position) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::PlaybackSeekBy { delta } => {
                    if let Err(e) = self.player.seek_relative(delta) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::SetVolume { volume } => {
                    if let Err(e) = self.player.set_volume(volume) {
                        self.state.error(e.to_string());
                    }
                    self.persist_volume();
                    self.sync_player_state();
                }
                Command::SetPlaybackSpeed { speed } => {
                    if let Err(e) = self.player.set_speed(speed) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::SelectAudioTrack { track_id } => {
                    if let Err(e) = self.player.select_audio_track(track_id) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::SelectSubtitleTrack { track_id } => {
                    if let Err(e) = self.player.select_subtitle_track(track_id) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::AdjustVolume { delta } => {
                    let volume = (self.player.state().volume + delta).clamp(0.0, 100.0);
                    if let Err(e) = self.player.set_volume(volume) {
                        self.state.error(e.to_string());
                    }
                    self.persist_volume();
                    self.sync_player_state();
                }
                Command::ToggleMute => {
                    if let Err(e) = self.player.toggle_mute() {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::LeavePlayer => self.leave_player(),
                Command::StopPlayback => {
                    self.save_playback_position(true);
                    if let Err(e) = self.player.stop() {
                        self.state.error(e.to_string());
                    }
                    self.playback_identity = None;
                    self.playback_downloads_stopped();
                    self.sync_player_state();
                    self.state.screen = Screen::Home;
                    log("ui", "screen -> Home (playback stopped)");
                    self.cleanup_managed_downloads("playback stopped");
                }
                Command::SaveSettings { settings } => self.save_settings(settings),
                Command::SearchSetQuery { query } => {
                    self.state.search.query = query;
                }
                Command::SearchSetCategory { category } => {
                    if crate::search::is_discover_category(&category) {
                        self.state.search.category = category;
                    }
                }
                Command::SearchSetEngine { engine } => {
                    self.state.search.engine = engine;
                }
                Command::SearchRun => self.start_search(),
                Command::SearchCancel => {
                    if let Some(flag) = &self.search_cancel {
                        flag.store(true, Ordering::Relaxed);
                        log("search", "cancel requested");
                    }
                    self.cancel_inspections();
                }
                Command::SearchOpenResult {
                    link,
                    engine,
                    autoplay,
                } => self.open_search_result(link, engine, autoplay),
                Command::SearchInstallPluginFromUrl { url } => {
                    self.state.search.plugin_message = None;
                    self.state.search.plugin_progress = Some(PluginProgress {
                        label: "Installing plugin".to_string(),
                        done: 0,
                        total: 1,
                        current: url.clone(),
                    });
                    self.spawn_plugin_install(move |manager| manager.install_url(&url));
                }
                Command::SearchInstallPluginsFromUrls { urls } => {
                    self.state.search.plugin_message = None;
                    let total = urls.len();
                    let current = urls.first().cloned().unwrap_or_default();
                    self.state.search.plugin_progress =
                        (!urls.is_empty()).then(|| PluginProgress {
                            label: if total == 1 {
                                "Installing plugin".to_string()
                            } else {
                                "Installing plugins".to_string()
                            },
                            done: 0,
                            total,
                            current,
                        });
                    self.spawn_plugins_install(urls);
                }
                Command::SearchInstallPluginFromFile { path } => {
                    self.state.search.plugin_message = None;
                    self.state.search.plugin_progress = Some(PluginProgress {
                        label: "Installing plugin".to_string(),
                        done: 0,
                        total: 1,
                        current: path.display().to_string(),
                    });
                    self.spawn_plugin_install(move |manager| manager.install_file(&path, None));
                }
                Command::SearchRemovePlugin { engine } => {
                    self.state.search.plugin_tests.remove(&engine);
                    let message = match self.search.remove(&engine) {
                        Ok(()) => {
                            self.search.reload_from_disk();
                            self.state.search.plugin_message =
                                Some((format!("Removed plugin '{engine}'"), false));
                            format!("Removed plugin '{engine}'")
                        }
                        Err(error) => {
                            self.state.search.plugin_message = Some((error.clone(), true));
                            self.state.error(error.clone());
                            error
                        }
                    };
                    log("search", message);
                }
                Command::SearchRemovePlugins { engines } => {
                    let mut removed = Vec::new();
                    let mut failed = Vec::new();
                    for engine in engines {
                        self.state.search.plugin_tests.remove(&engine);
                        match self.search.remove(&engine) {
                            Ok(()) => removed.push(engine),
                            Err(error) => failed.push((engine, error)),
                        }
                    }
                    if !removed.is_empty() {
                        self.search.reload_from_disk();
                    }
                    let mut message = format!(
                        "Removed {} plugin{}",
                        removed.len(),
                        if removed.len() == 1 { "" } else { "s" }
                    );
                    if !failed.is_empty() {
                        let details = failed
                            .iter()
                            .map(|(engine, error)| format!("{engine}: {error}"))
                            .collect::<Vec<_>>()
                            .join("; ");
                        message.push_str(&format!("; {} failed ({details})", failed.len()));
                    }
                    let is_error = !failed.is_empty();
                    self.state.search.plugin_message = Some((message.clone(), is_error));
                    if is_error {
                        self.state.error(message.clone());
                    }
                    log("search", message);
                }
                Command::SearchSetPluginEnabled { engine, enabled } => {
                    match self.search.set_enabled(&engine, enabled) {
                        Ok(()) => {
                            self.search.reload_from_disk();
                            self.state.search.plugin_message = Some((
                                format!(
                                    "{} plugin '{engine}'",
                                    if enabled { "Enabled" } else { "Disabled" }
                                ),
                                false,
                            ));
                        }
                        Err(error) => self.state.error(error),
                    }
                }
                Command::SearchSetPluginsEnabled { engines, enabled } => {
                    let mut changed = Vec::new();
                    let mut failed = Vec::new();
                    for engine in engines {
                        match self.search.set_enabled(&engine, enabled) {
                            Ok(()) => changed.push(engine),
                            Err(error) => failed.push((engine, error)),
                        }
                    }
                    if !changed.is_empty() {
                        self.search.reload_from_disk();
                    }
                    let verb = if enabled { "Enabled" } else { "Disabled" };
                    let mut message = format!(
                        "{verb} {} plugin{}",
                        changed.len(),
                        if changed.len() == 1 { "" } else { "s" }
                    );
                    if !failed.is_empty() {
                        let details = failed
                            .iter()
                            .map(|(engine, error)| format!("{engine}: {error}"))
                            .collect::<Vec<_>>()
                            .join("; ");
                        message.push_str(&format!("; {} failed ({details})", failed.len()));
                    }
                    let is_error = !failed.is_empty();
                    self.state.search.plugin_message = Some((message.clone(), is_error));
                    if is_error {
                        self.state.error(message.clone());
                    }
                    log("search", message);
                }
                Command::SearchResetReliability { engine } => {
                    self.search.reset_engine_reliability(&engine);
                    self.state.search.plugin_message =
                        Some((format!("Reset the reliability score of '{engine}'"), false));
                }
                Command::SearchTestPlugin { engine } => {
                    if self
                        .state
                        .search
                        .plugin_tests
                        .get(&engine)
                        .is_some_and(|test| test.running)
                    {
                        return;
                    }
                    if !self.search.plugins().iter().any(|p| p.engine == engine) {
                        self.state
                            .error(format!("no installed plugin named '{engine}'"));
                        self.state.search.plugin_tests.insert(
                            engine.clone(),
                            PluginTestState {
                                running: false,
                                report: None,
                                error: Some("Plugin is no longer installed".to_string()),
                            },
                        );
                        return;
                    }
                    self.state.search.plugin_tests.insert(
                        engine.clone(),
                        PluginTestState {
                            running: true,
                            report: None,
                            error: None,
                        },
                    );
                    self.spawn_plugin_test(engine);
                }
                Command::SearchRefreshPlugins => {
                    self.state.search.plugins_refreshing = true;
                    self.spawn_search_plugin_refresh_notifying(PluginOp::Refresh);
                }
                Command::SearchRecheckRuntime => self.recheck_search_runtime(),
                Command::SearchUpdatePlugin { engine } => {
                    self.state.search.plugin_message =
                        Some((format!("Updating plugin '{engine}'..."), false));
                    self.spawn_plugin_update(engine);
                }
                Command::SearchCheckPluginUpdates => {
                    self.state.search.plugin_message =
                        Some(("Checking plugin updates...".to_string(), false));
                    self.state.search.plugins_checking_updates = true;
                    self.spawn_plugin_updates_check_notifying();
                }
                Command::SearchSetContentCategory { category } => {
                    self.set_content_category(category);
                }
                Command::SearchSetSort { sort } => self.set_search_sort(sort),
                Command::SearchSetMinSeeders { min_seeders } => {
                    self.state.search.min_seeders = min_seeders.max(0);
                }
                Command::SearchSetSizeFilter { filter } => {
                    if let Some(parsed) = DiscoverSizeFilter::parse(&filter) {
                        self.state.search.size_filter = parsed;
                    }
                }
                Command::SearchSetAudioLanguage { language } => {
                    if let Some(parsed) = DiscoverAudioLanguage::parse(&language) {
                        self.state.search.audio_language = parsed;
                    }
                }
                Command::SearchSetShowAll { show_all } => {
                    self.state.search.show_all = show_all;
                }
                Command::SearchInspectResult { link, engine } => {
                    self.inspect_result_now(link, engine);
                }
                Command::SearchShowMoreResults => self.reveal_more_results(),
                Command::SearchCloseDetails => {
                    self.state.search.details_key = None;
                    self.close_media_details();
                }
                Command::BackupCreate { path } => {
                    if !self.state.backup_creating {
                        self.state.backup_creating = true;
                        self.spawn_library_backup(PathBuf::from(path));
                    }
                }
                Command::BackupRestore { path } => {
                    if !self.state.backup_restoring {
                        self.state.backup_restoring = true;
                        self.spawn_library_restore(PathBuf::from(path));
                    }
                }
                Command::MediaSetCategory { item_id, category } => {
                    self.set_media_category(&item_id, &category);
                }
                Command::MediaSetPoster {
                    item_id,
                    artwork_id,
                } => {
                    self.set_media_poster(&item_id, &artwork_id);
                }
                Command::MediaSetPosterFromUrl { item_id, url } => {
                    self.set_media_poster_from_url(&item_id, &url);
                }
                Command::MediaResetPoster { item_id } => self.reset_media_poster(&item_id),
                Command::MediaRefreshArtwork { item_id } => self.refresh_media_artwork(&item_id),
                Command::MediaSetPreferredSubtitle {
                    item_id,
                    subtitle_id,
                } => self.set_preferred_subtitle(&item_id, subtitle_id),
                Command::MediaReassignSubtitle {
                    item_id,
                    subtitle_id,
                    assigned,
                } => self.reassign_subtitle(&item_id, &subtitle_id, assigned),
                Command::MediaDeleteItem { item_id } => self.delete_media_item(&item_id),
                Command::PlaySubtitleAsset {
                    torrent_id,
                    subtitle_id,
                } => self.play_subtitle_asset(&torrent_id, &subtitle_id),
                Command::RemoveHistoryEntry { id } => match self.library.remove_history(id) {
                    Ok(()) => {
                        self.refresh_history();
                        log("history", format!("removed history entry id={id}"));
                        self.state.notify("Removed from history");
                    }
                    Err(error) => self
                        .state
                        .error(format!("Could not remove history entry: {error}")),
                },
                Command::ClearHistory => match self.library.clear_history() {
                    Ok(()) => {
                        self.refresh_history();
                        log("history", "cleared playback history");
                        self.state.notify("History cleared");
                    }
                    Err(error) => self
                        .state
                        .error(format!("Could not clear history: {error}")),
                },
                Command::ClearLibrary => self.clear_library(),
                Command::SetSubtitleDelay { seconds } => {
                    if let Err(e) = self.player.set_subtitle_delay(seconds) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::AdjustSubtitleDelay { delta } => {
                    let delay = self.player.state().subtitle_delay + delta;
                    if let Err(e) = self.player.set_subtitle_delay(delay) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::SetSubtitleFontSize { size } => {
                    if let Err(e) = self.player.set_subtitle_font_size(size) {
                        self.state.error(e.to_string());
                    }
                    self.sync_player_state();
                }
                Command::CheckForUpdates => self.check_for_updates(),
                Command::Shutdown => self.shutdown(),
            }
        });
    }

    fn refresh_history(&mut self) {
        self.state.history = self.library.history(100);
    }

    fn sync_player_state(&mut self) {
        let new_state = self.player.state().clone();
        let old = &self.state.player;
        if old.status != new_state.status || old.error != new_state.error {
            log(
                "player",
                format!(
                    "status {:?} -> {:?} position={:.2} duration={:.2} volume={:.0} muted={} error={:?}",
                    old.status,
                    new_state.status,
                    new_state.position,
                    new_state.duration,
                    new_state.volume,
                    new_state.muted,
                    new_state.error
                ),
            );
        } else if old.volume != new_state.volume || old.muted != new_state.muted {
            log(
                "player",
                format!(
                    "audio volume={:.0} muted={}",
                    new_state.volume, new_state.muted
                ),
            );
        }
        let available_subtitles = std::mem::take(&mut self.state.player.available_subtitles);
        self.state.player = new_state;
        self.state.player.available_subtitles = available_subtitles;
    }

    fn open_local(&mut self, path: PathBuf, position: f64) {
        log(
            "player",
            format!(
                "open local path={} start_position={:.2}",
                path.display(),
                position
            ),
        );
        if !self.player.has_backend() {
            self.state.error("Player backend is not initialized yet");
            return;
        }
        self.save_playback_position(true);
        match self.player.open_local_at(&path, position) {
            Ok(()) => {
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string());
                self.playback_identity = Some(PlaybackIdentity::Local {
                    path: path.clone(),
                    title: title.clone(),
                });
                if self.state.settings.autoplay_on_open {
                    let _ = self.player.play();
                } else {
                    let _ = self.player.pause();
                }
                self.sync_player_state();
                self.enter_player_screen();
                log("ui", "screen -> Player (local file)");
                log(
                    "player",
                    format!(
                        "local open succeeded title={:?} autoplay={}",
                        title, self.state.settings.autoplay_on_open
                    ),
                );
                self.save_playback_position(true);
                self.maybe_spawn_local_thumbnail(&path);
            }
            Err(e) => {
                self.state.error(e.to_string());
                self.sync_player_state();
            }
        }
    }

    fn select_file(&mut self, torrent_id: &str, file_index: usize) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        if !view.files.iter().any(|f| f.file_index == file_index) {
            self.state.error("Selected file does not exist in torrent");
            return;
        }
        if let Err(e) = self.manager.select_file(torrent_id, file_index) {
            self.state.error(e.to_string());
            return;
        }
        if let Some(view) = self.state.torrent_mut(torrent_id) {
            view.selected_file = Some(file_index);
            for file in &mut view.files {
                file.selected = file.file_index == file_index;
            }
            view.updated_at = now_unix();
        }
        log(
            "torrent",
            format!("select_file id={torrent_id} file_index={file_index}"),
        );
        self.persist_torrent(torrent_id);
    }

    fn toggle_file_selection(&mut self, torrent_id: &str, file_index: usize) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        if !view.files.iter().any(|f| f.file_index == file_index) {
            self.state.error("Selected file does not exist in torrent");
            return;
        }
        let mut selected = view.selected_file_indices();
        let was_selected = selected.contains(&file_index);
        if was_selected {
            selected.retain(|idx| *idx != file_index);
        } else {
            selected.push(file_index);
        }
        let primary = if !was_selected {
            Some(file_index)
        } else if view.selected_file == Some(file_index) {
            selected.first().copied()
        } else {
            view.selected_file
        };
        log(
            "torrent",
            format!(
                "toggle_selection id={torrent_id} file_index={file_index} was_selected={was_selected}"
            ),
        );
        self.apply_file_selection(torrent_id, selected, primary);
    }

    /// Select or deselect a batch of files, keeping the primary file when it
    /// survives the change.
    fn set_file_selection(&mut self, torrent_id: &str, file_indices: &[usize], selected: bool) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        let known: Vec<usize> = view
            .files
            .iter()
            .map(|f| f.file_index)
            .filter(|index| file_indices.contains(index))
            .collect();
        if known.is_empty() {
            self.state.error("No files selected by that action");
            return;
        }
        let mut selection = view.selected_file_indices();
        if selected {
            selection.extend(known.iter().copied());
        } else {
            selection.retain(|index| !known.contains(index));
        }
        let primary = if selected {
            Some(known[0])
        } else {
            view.selected_file
        };
        log(
            "torrent",
            format!("set_file_selection id={torrent_id} files={known:?} selected={selected}"),
        );
        self.apply_file_selection(torrent_id, selection, primary);
    }

    fn select_all_videos(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        let videos: Vec<usize> = view
            .files
            .iter()
            .filter(|f| f.is_video)
            .map(|f| f.file_index)
            .collect();
        if videos.is_empty() {
            self.state.error("No video files in this torrent");
            return;
        }
        let primary = view
            .selected_file
            .filter(|p| videos.contains(p))
            .or_else(|| videos.first().copied());
        log(
            "torrent",
            format!("select_all_videos id={torrent_id} count={}", videos.len()),
        );
        self.apply_file_selection(torrent_id, videos, primary);
    }

    fn deselect_all_videos(&mut self, torrent_id: &str) {
        if self.state.torrent(torrent_id).is_none() {
            self.state.error("Torrent not found");
            return;
        }
        log("torrent", format!("deselect_all_videos id={torrent_id}"));
        self.apply_file_selection(torrent_id, Vec::new(), None);
    }

    /// Applies a file selection set: engine `only_files`, per-file flags,
    /// primary file, empty-selection status transition, persistence and queue.
    fn apply_file_selection(
        &mut self,
        torrent_id: &str,
        mut selected: Vec<usize>,
        primary: Option<usize>,
    ) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        selected.sort_unstable();
        selected.dedup();
        if let Err(e) = self.manager.select_files(torrent_id, &selected) {
            self.state.error(e.to_string());
            return;
        }
        let mut primary = primary.or(view.selected_file);
        if let Some(p) = primary
            && !selected.contains(&p)
        {
            primary = selected.first().copied();
        }
        let mut status = view.status;
        if selected.is_empty()
            && matches!(
                status,
                TorrentStatus::Downloading
                    | TorrentStatus::Queued
                    | TorrentStatus::Paused
                    | TorrentStatus::Completed
            )
        {
            if matches!(status, TorrentStatus::Downloading | TorrentStatus::Queued) {
                let _ = self.manager.pause_download(torrent_id);
            }
            status = TorrentStatus::AwaitingSelection;
        }
        if let Some(v) = self.state.torrent_mut(torrent_id) {
            for file in &mut v.files {
                file.selected = selected.contains(&file.file_index);
            }
            v.selected_file = primary;
            v.status = status;
            v.updated_at = now_unix();
        }
        log(
            "torrent",
            format!(
                "apply_selection id={torrent_id} selected={selected:?} primary={primary:?} status={status:?}"
            ),
        );
        self.persist_torrent(torrent_id);
        if selected.is_empty() {
            self.enforce_queue();
        }
    }

    fn start_download(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        let selected = view.selected_file_indices();
        if selected.is_empty() {
            self.state
                .error("Select at least one video file before starting the download");
            return;
        }
        if let Err(e) = self.manager.select_files(torrent_id, &selected) {
            self.state.error(e.to_string());
            return;
        }
        let primary = view
            .selected_file
            .filter(|p| selected.contains(p))
            .or_else(|| selected.first().copied());
        if let Some(view) = self.state.torrent_mut(torrent_id) {
            view.selected_file = primary;
            view.status = TorrentStatus::Queued;
            view.error = None;
            view.updated_at = now_unix();
        }
        log(
            "torrent",
            format!(
                "start_download id={torrent_id} selected={selected:?} primary={primary:?} -> Queued"
            ),
        );
        self.persist_torrent(torrent_id);
        self.enforce_queue();
    }

    fn pause_download(&mut self, torrent_id: &str) {
        match self.manager.pause_download(torrent_id) {
            Ok(()) => {
                if let Some(view) = self.state.torrent_mut(torrent_id) {
                    view.status = TorrentStatus::Paused;
                    view.updated_at = now_unix();
                }
                log(
                    "torrent",
                    format!("pause_download id={torrent_id} -> Paused"),
                );
                self.persist_torrent(torrent_id);
                self.enforce_queue();
            }
            Err(e) => self.state.error(e.to_string()),
        }
    }

    fn resume_download(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        if view.selected_file_indices().is_empty() {
            self.state
                .error("Select at least one video file before resuming");
            return;
        }
        let engine_failed = self
            .manager
            .status_and_stats(torrent_id)
            .map(|(status, _)| status == TorrentStatus::Failed)
            .unwrap_or(false);
        if self.manager.handle(torrent_id).is_none() || engine_failed {
            // The torrent failed before a handle was created (e.g. startup
            // re-resolution failed) or its engine handle is in the fatal
            // error state (e.g. disk full). librqbit cannot unpause an error
            // state handle, so re-add it from its source and resume.
            log(
                "torrent",
                format!(
                    "resume_download id={torrent_id} handle_missing={} engine_failed={engine_failed} -> retry",
                    self.manager.handle(torrent_id).is_none()
                ),
            );
            self.retry_torrent(torrent_id);
            return;
        }
        if let Some(view) = self.state.torrent_mut(torrent_id) {
            view.status = TorrentStatus::Queued;
            view.error = None;
            view.updated_at = now_unix();
        }
        log(
            "torrent",
            format!("resume_download id={torrent_id} -> Queued"),
        );
        self.persist_torrent(torrent_id);
        self.enforce_queue();
    }

    /// Remove every media item, playback history entry and torrent entry from
    /// Home and Library, keeping downloaded files on disk.
    fn clear_library(&mut self) {
        let media_count = self.state.media_items.len();
        let history_count = self.state.history.len();
        let torrent_count = self.state.torrents.len();
        log(
            "library",
            format!(
                "clear_library media_items={media_count} history={history_count} torrents={torrent_count}"
            ),
        );
        // Stop playback and clear its identity first so nothing later saves a
        // new history row while we are clearing it.
        let _ = self.player.stop();
        self.playback_identity = None;
        self.playback_downloads_stopped();
        self.sync_player_state();
        if self.state.screen == Screen::Player {
            self.state.screen = Screen::Home;
        }
        let pending_request_ids: Vec<String> = self.pending.keys().cloned().collect();
        for request_id in pending_request_ids {
            self.cancelled_requests.insert(request_id);
        }
        self.pending.clear();
        let torrent_ids: Vec<String> = self.state.torrents.iter().map(|t| t.id.clone()).collect();
        for torrent_id in &torrent_ids {
            let _ = self.manager.remove_torrent(torrent_id, false);
        }
        self.state.torrents.clear();
        self.state.selected_torrent = None;
        self.state.restoring_torrents.clear();
        self.state.media_items.clear();
        self.state.history.clear();
        self.state.search.details_item = None;
        self.state.search.details_series_key = None;
        self.state.search.details_key = None;
        if let Some(db) = self.library.db() {
            if let Err(e) = db.clear_media_items() {
                log(
                    "library",
                    format!("clear_library failed to clear media items: {e}"),
                );
            }
            if let Err(e) = db.clear_torrents() {
                log(
                    "library",
                    format!("clear_library failed to clear torrents: {e}"),
                );
            }
        }
        if let Err(e) = self.library.clear_history() {
            self.state
                .error(format!("Could not clear playback history: {e}"));
        }
        self.state
            .notify("Home and Library cleared; downloaded files were kept");
    }

    fn remove_torrent(&mut self, torrent_id: &str, delete_files: bool) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        if let Some(request_id) = self
            .pending
            .iter()
            .find(|(_, pending)| pending.provisional_id == torrent_id)
            .map(|(id, _)| id.clone())
        {
            self.pending.remove(&request_id);
            self.cancelled_requests.insert(request_id.clone());
            self.state.restoring_torrents.remove(&request_id);
            self.pending_restores.remove(&request_id);
            if self.state.selected_torrent.as_deref() == Some(torrent_id) {
                self.state.selected_torrent = None;
            }
            self.state.torrents.retain(|t| t.id != torrent_id);
            if !view.info_hash.is_empty()
                && let Err(e) = self.library.remove_torrent(&view.info_hash)
            {
                self.state.error(format!("Failed to update library: {e}"));
            }
            log(
                "torrent",
                format!("remove_torrent id={torrent_id} cancelled pending resolution"),
            );
            self.state.notify("Torrent resolution cancelled");
            self.enforce_queue();
            return;
        }
        let was_playing = self.state.player.torrent_id.as_deref() == Some(torrent_id);
        if was_playing {
            self.save_playback_position(true);
            let _ = self.player.stop();
            self.playback_identity = None;
            self.sync_player_state();
        }
        log(
            "torrent",
            format!(
                "remove_torrent id={torrent_id} delete_files={delete_files} was_playing={was_playing}"
            ),
        );
        match self.manager.remove_torrent(torrent_id, delete_files) {
            Ok(()) => {
                if delete_files {
                    for fi in view.selected_file_indices() {
                        let thumb = thumbnails::torrent_thumbnail_path(
                            &self.thumbnail_dir,
                            &view.info_hash,
                            fi,
                        );
                        let _ = std::fs::remove_file(thumb);
                    }
                }
                self.state.torrents.retain(|t| t.id != torrent_id);
                self.state.restoring_torrents.remove(torrent_id);
                if self.state.selected_torrent.as_deref() == Some(torrent_id) {
                    self.state.selected_torrent = None;
                }
                if let Err(e) = self.library.remove_torrent(&view.info_hash) {
                    self.state.error(format!("Failed to update library: {e}"));
                }
                if was_playing && delete_files {
                    self.state
                        .notify("Playback stopped: the torrent and downloaded files were removed.");
                } else if was_playing {
                    self.state.notify(
                        "Playback stopped: the torrent was removed. Downloaded files were kept.",
                    );
                } else if delete_files {
                    self.state.notify("Torrent and downloaded files removed");
                } else {
                    self.state
                        .notify("Torrent removed; downloaded files were kept");
                }
                self.enforce_queue();
            }
            Err(e) => self.state.error(e.to_string()),
        }
    }

    /// Re-add a library item from the source it was added with, then download
    /// that item's file again. Only an explicit user action reaches this.
    fn restore_media_source(&mut self, item_id: &str) {
        let Some(item) = self
            .state
            .media_items
            .iter()
            .find(|item| item.id == item_id)
            .cloned()
        else {
            self.state.error("That library item no longer exists");
            return;
        };
        let Some(reference) = item.origin_reference().map(str::to_string) else {
            self.state
                .error("Source unavailable: this item has no saved magnet link or torrent address");
            return;
        };
        let file_index = item.video.torrent_file_index;
        if let Some(existing) = self.reusable_torrent(&item.info_hash) {
            // The torrent is already back (or never left): open the item.
            self.select_file(&existing.id, file_index);
            self.play_torrent(&existing.id, file_index, None);
            return;
        }
        // Keep the previously managed download directory so a restored item
        // lands in the same managed root it was cleaned from.
        let saved_dir = self
            .state
            .torrents
            .iter()
            .find(|t| t.info_hash == item.info_hash)
            .map(|t| t.download_dir.clone());
        log(
            "library",
            format!(
                "restore item_id={item_id} info_hash={} file_index={file_index} reference={reference}",
                item.info_hash
            ),
        );
        let Some(request_id) =
            self.submit_torrent_with_source(reference, saved_dir, Some(false), None)
        else {
            return;
        };
        self.pending_restores.insert(
            request_id,
            PendingRestore {
                info_hash: item.info_hash.clone(),
                file_index,
                autoplay: false,
                start_position: None,
            },
        );
        self.state.notify(format!("Re-downloading {}", item.title));
    }

    /// Finish a library restore once the torrent's metadata is back: select the
    /// item's file and start its download.
    fn complete_pending_restore(&mut self, torrent_id: &str, info_hash: &str, request_id: &str) {
        let Some(restore) = self.pending_restores.remove(request_id) else {
            return;
        };
        let file_index = restore.file_index;
        let present = self
            .state
            .torrent(torrent_id)
            .is_some_and(|view| view.files.iter().any(|f| f.file_index == file_index));
        if !present {
            self.state
                .error("Restored torrent does not contain the saved file any more");
            return;
        }
        self.select_file(torrent_id, file_index);
        self.start_download(torrent_id);
        self.state.cleaned_torrents.remove(info_hash);
        log(
            "library",
            format!("restored torrent_id={torrent_id} file_index={file_index}"),
        );
        if restore.autoplay {
            self.state.notify("Preparing to stream…");
            self.play_torrent(torrent_id, file_index, restore.start_position);
        } else {
            self.state
                .notify("Restored from its saved source; downloading");
        }
    }

    /// Open a cleaned torrent item: keep the saved identity, restore from its
    /// origin, then play the requested file and position when the stream is
    /// ready.
    fn restore_cleaned_torrent_for_playback(
        &mut self,
        view: &TorrentView,
        file_index: usize,
        start_position: Option<f64>,
    ) {
        let item_reference = self
            .state
            .media_items
            .iter()
            .find(|item| {
                item.info_hash == view.info_hash && item.video.torrent_file_index == file_index
            })
            .and_then(|item| item.origin_reference())
            .map(str::to_string);
        let reference = item_reference.or_else(|| {
            (!view.source_reference.trim().is_empty()).then(|| view.source_reference.clone())
        });
        let Some(reference) = reference else {
            self.state
                .error("Source unavailable: this item has no saved magnet link or torrent address");
            return;
        };
        log(
            "library",
            format!(
                "re-download cleaned item info_hash={} file_index={file_index} reference={reference}",
                view.info_hash
            ),
        );
        let Some(request_id) = self.submit_torrent_with_source(
            reference,
            Some(view.download_dir.clone()),
            Some(false),
            None,
        ) else {
            return;
        };
        self.pending_restores.insert(
            request_id,
            PendingRestore {
                info_hash: view.info_hash.clone(),
                file_index,
                autoplay: true,
                start_position,
            },
        );
        self.state.cleaned_torrents.remove(&view.info_hash);
        self.state.notify("Preparing to stream…");
    }

    fn retry_torrent(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        let input = match parse_torrent_input(&view.source_reference) {
            Ok(input) => input,
            Err(e) => {
                self.state.error(e.to_string());
                return;
            }
        };
        log(
            "torrent",
            format!(
                "retry_torrent id={torrent_id} reference={} download_dir={} selected_files={:?}",
                view.source_reference,
                view.download_dir.display(),
                view.selected_file_indices()
            ),
        );
        // Drop stale handle if present.
        let _ = self.manager.remove_torrent(torrent_id, false);
        if let Some(view) = self.state.torrent_mut(torrent_id) {
            view.status = TorrentStatus::ResolvingMetadata;
            view.error = None;
            view.updated_at = now_unix();
        }
        let request_id = self.alloc_request_id();
        self.pending.insert(
            request_id.clone(),
            PendingRequest {
                provisional_id: torrent_id.to_string(),
                source_engine: view.source_engine.clone(),
                restore: Some(RestoreTarget {
                    selected_file: view.selected_file,
                    selected_files: view.selected_file_indices(),
                    saved_status: TorrentStatus::Queued,
                    added_at: view.added_at,
                    priority: view.priority,
                    resume: true,
                }),
                autoplay: None,
            },
        );
        let params = self.add_params();
        self.manager.spawn_resolve(
            request_id,
            input,
            view.source_reference,
            view.download_dir,
            params,
            self.event_tx.clone(),
        );
    }

    /// Installed search plugins (from the manager; cheap to call from UI).
    pub fn search_plugins(&self) -> &[crate::search::InstalledPlugin] {
        self.search.plugins()
    }

    /// Directory holding installed search plugin `.py` files.
    pub fn search_plugins_dir(&self) -> &std::path::Path {
        &self.search.paths().engines_dir
    }

    /// Per `(engine, category)` reliability scores the search queue is ordered by.
    pub fn search_reliability(&self) -> Vec<(String, String, crate::search::Reliability)> {
        self.search.reliability_snapshot()
    }

    /// Disable plugins whose category-scoped reliability training shows
    /// repeated failures, and tell the user how to bring them back.
    fn maybe_auto_disable_unreliable_plugins(&mut self) {
        let disabled = self.search.auto_disable_unreliable_plugins();
        if disabled.is_empty() {
            return;
        }
        let details = disabled
            .iter()
            .map(|plugin| plugin.summary())
            .collect::<Vec<_>>()
            .join("; ");
        let message = format!(
            "Auto-disabled {} unreliable plugin{}: {details}. Re-enable {} on the Plugins page.",
            disabled.len(),
            if disabled.len() == 1 { "" } else { "s" },
            if disabled.len() == 1 { "it" } else { "them" },
        );
        log("search", message.clone());
        self.state.search.plugin_message = Some((message.clone(), false));
        self.state.notify(message);
    }

    /// Human-readable search runtime status, e.g. `Python 3.14.10`.
    pub fn search_runtime_status(&self) -> std::result::Result<String, String> {
        match self.search.python() {
            Ok(runtime) => Ok(format!("Python {}", runtime.version)),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Ask Nova for capabilities/import status in the background at startup
    /// (silent: no notification on success).
    fn spawn_search_plugin_refresh(&self) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard =
                FailureEventGuard::new(tx.clone(), move || AppEvent::SearchPluginsChanged {
                    ok: false,
                    message: "Loading plugins failed unexpectedly".to_string(),
                    op: PluginOp::Background,
                });
            let mut manager = SearchPluginManager::new(&data_dir, db);
            manager.refresh();
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok: true,
                message: String::new(),
                op: PluginOp::Background,
            });
            guard.disarm();
        });
    }

    /// Re-detect Python for the search runtime (after the user installed it)
    /// and refresh plugin status when it becomes available.
    fn recheck_search_runtime(&mut self) {
        match self.search.recheck_python() {
            Ok(version) => {
                log("search", format!("runtime recheck ok: {version}"));
                self.state.search.plugin_message =
                    Some((format!("{version} detected - reloading plugins…"), false));
                self.spawn_search_plugin_refresh_notifying(PluginOp::Background);
            }
            Err(error) => {
                log("search", format!("runtime recheck failed: {error}"));
                self.state.search.plugin_message =
                    Some((format!("Python runtime still unavailable: {error}"), true));
            }
        }
    }

    /// Refresh plugins from disk; reports the result. `op` says whether this
    /// was user-initiated (clears the refresh busy flag) or background.
    fn spawn_search_plugin_refresh_notifying(&self, op: PluginOp) {
        self.spawn_search_plugin_refresh_notifying_inner(op, false);
    }

    fn spawn_search_plugin_refresh_notifying_inner(&self, op: PluginOp, panic_for_test: bool) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard =
                FailureEventGuard::new(tx.clone(), move || AppEvent::SearchPluginsChanged {
                    ok: false,
                    message: "Reloading plugins failed unexpectedly".to_string(),
                    op,
                });
            if panic_for_test {
                panic!("injected plugin refresh worker panic");
            }
            let mut manager = SearchPluginManager::new(&data_dir, db);
            manager.refresh();
            let count = manager
                .plugins()
                .iter()
                .filter(|p| p.last_error.is_none())
                .count();
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok: true,
                message: format!("Checked {count} plugin(s)"),
                op,
            });
            guard.disarm();
        });
    }

    /// Silent automatic update pass for URL-installed plugins. Only changes
    /// produce a notification; failures are logged and leave the installed
    /// version untouched.
    fn spawn_search_plugin_auto_update(&self) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard =
                FailureEventGuard::new(tx.clone(), || AppEvent::PluginAutoUpdateFinished {
                    message: "Automatic plugin update failed unexpectedly.".to_string(),
                });
            let mut manager = SearchPluginManager::new(&data_dir, db);
            let summary = manager.update_all_from_sources();
            let message = if summary.updated.is_empty() {
                String::new()
            } else {
                summary.message()
            };
            let _ = tx.send(AppEvent::PluginAutoUpdateFinished { message });
            guard.disarm();
        });
    }

    /// Install a list of plugins in one background thread, reporting per-URL
    /// failures without aborting the remaining URLs.
    fn spawn_plugins_install(&self, urls: Vec<String>) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::SearchPluginsChanged {
                ok: false,
                message: "Installing plugins failed unexpectedly".to_string(),
                op: PluginOp::Management,
            });
            // Deduplicate exact URLs (the UI parser already does this, but the
            // command can be issued directly, e.g. by tests or tooling).
            let mut unique_urls: Vec<String> = Vec::new();
            for url in urls {
                let url = url.trim();
                if !url.is_empty() && !unique_urls.iter().any(|existing| existing == url) {
                    unique_urls.push(url.to_string());
                }
            }
            if unique_urls.is_empty() {
                let _ = tx.send(AppEvent::SearchPluginsChanged {
                    ok: false,
                    message: "Enter one or more plugin URLs".to_string(),
                    op: PluginOp::Management,
                });
                guard.disarm();
                return;
            }

            let mut manager = SearchPluginManager::new(&data_dir, db);
            let existing: Vec<(String, String)> = manager
                .plugins()
                .iter()
                .filter_map(|plugin| {
                    plugin
                        .source_url
                        .as_ref()
                        .map(|url| (url.trim().to_string(), plugin.name.clone()))
                })
                .collect();

            if unique_urls.len() == 1 {
                let url = &unique_urls[0];
                let _ = tx.send(AppEvent::PluginProgress {
                    label: "Installing plugin".to_string(),
                    done: 0,
                    total: 1,
                    current: url.clone(),
                });
                if let Some((_, name)) = existing.iter().find(|(source, _)| source == url) {
                    let _ = tx.send(AppEvent::SearchPluginsChanged {
                        ok: true,
                        message: format!("{name} is already installed"),
                        op: PluginOp::Management,
                    });
                    guard.disarm();
                    return;
                }
                let (ok, message) = match manager.install_url(url) {
                    Ok(plugin) => (
                        true,
                        if plugin.categories.is_empty() {
                            format!("Installed {}", plugin.name)
                        } else {
                            format!(
                                "Installed {} ({})",
                                plugin.name,
                                plugin.categories.join(", ")
                            )
                        },
                    ),
                    Err(error) => (false, error),
                };
                let _ = tx.send(AppEvent::SearchPluginsChanged {
                    ok,
                    message,
                    op: PluginOp::Management,
                });
                guard.disarm();
                return;
            }

            let mut installed: Vec<String> = Vec::new();
            let mut already_installed: Vec<String> = Vec::new();
            let mut failures: Vec<String> = Vec::new();
            for (index, url) in unique_urls.iter().enumerate() {
                let _ = tx.send(AppEvent::PluginProgress {
                    label: "Installing plugins".to_string(),
                    done: index,
                    total: unique_urls.len(),
                    current: url.clone(),
                });
                if let Some((_, name)) = existing.iter().find(|(source, _)| source == url) {
                    if !already_installed.contains(name) {
                        already_installed.push(name.clone());
                    }
                    continue;
                }
                match manager.install_url(url) {
                    Ok(plugin) => installed.push(plugin.name),
                    Err(error) => failures.push(format!("{url}: {error}")),
                }
            }
            let ok = failures.is_empty();
            let mut parts: Vec<String> = Vec::new();
            if !installed.is_empty() {
                let noun = if installed.len() == 1 {
                    "plugin"
                } else {
                    "plugins"
                };
                parts.push(format!(
                    "Installed {} {noun} ({})",
                    installed.len(),
                    installed.join(", ")
                ));
            }
            if !already_installed.is_empty() {
                parts.push(format!(
                    "Already installed: {}",
                    already_installed.join(", ")
                ));
            }
            if !failures.is_empty() {
                parts.push(format!(
                    "{} failed: {}",
                    failures.len(),
                    failures.join("; ")
                ));
            }
            let message = if installed.is_empty() && already_installed.is_empty() {
                format!("Install failed: {}", failures.join("; "))
            } else {
                parts.join(" · ")
            };
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok,
                message,
                op: PluginOp::Management,
            });
            guard.disarm();
        });
    }

    /// Run the predefined video-category test queries for one plugin in the
    /// background and report the per-category outcome to the Plugins page.
    fn spawn_plugin_test(&self, engine: String) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let engine_for_failure = engine.clone();
            let mut guard =
                FailureEventGuard::new(tx.clone(), move || AppEvent::PluginTestFinished {
                    engine: engine_for_failure,
                    outcome: Err("Plugin self-test failed unexpectedly".to_string()),
                });
            let manager = SearchPluginManager::new(&data_dir, db);
            let outcome = manager.test_plugin(&engine);
            let _ = tx.send(AppEvent::PluginTestFinished { engine, outcome });
            guard.disarm();
        });
    }

    /// Manual update of one plugin from its saved source URL.
    fn spawn_plugin_update(&self, engine: String) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::SearchPluginsChanged {
                ok: false,
                message: "Updating the plugin failed unexpectedly".to_string(),
                op: PluginOp::Management,
            });
            let mut manager = SearchPluginManager::new(&data_dir, db);
            let (ok, message) = match manager.update_plugin(&engine) {
                Ok(outcome) => (true, outcome.message()),
                Err(error) => (false, error),
            };
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok,
                message,
                op: PluginOp::Management,
            });
            guard.disarm();
        });
    }

    /// Manual check of every URL-installed plugin; reports updated, up to date
    /// and failed plugins.
    fn spawn_plugin_updates_check_notifying(&self) {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::SearchPluginsChanged {
                ok: false,
                message: "Checking plugin updates failed unexpectedly".to_string(),
                op: PluginOp::CheckUpdates,
            });
            let mut manager = SearchPluginManager::new(&data_dir, db);
            let summary = manager.update_all_from_sources();
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok: !summary.has_failures(),
                message: summary.message(),
                op: PluginOp::CheckUpdates,
            });
            guard.disarm();
        });
    }

    /// Install a plugin in a background thread (the install runs Nova's
    /// capabilities check, which imports the plugin). The user has already
    /// confirmed the trust warning in the UI.
    fn spawn_plugin_install<F>(&self, install: F)
    where
        F: FnOnce(
                &mut SearchPluginManager,
            ) -> std::result::Result<crate::search::InstalledPlugin, String>
            + Send
            + 'static,
    {
        let data_dir = self.search_data_dir.clone();
        let db = self.search_db.clone();
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let mut guard = FailureEventGuard::new(tx.clone(), || AppEvent::SearchPluginsChanged {
                ok: false,
                message: "Installing the plugin failed unexpectedly".to_string(),
                op: PluginOp::Management,
            });
            let mut manager = SearchPluginManager::new(&data_dir, db);
            let (ok, message) = match install(&mut manager) {
                Ok(plugin) => (
                    true,
                    if plugin.categories.is_empty() {
                        format!("Installed {}", plugin.name)
                    } else {
                        format!(
                            "Installed {} ({})",
                            plugin.name,
                            plugin.categories.join(", ")
                        )
                    },
                ),
                Err(error) => (false, error),
            };
            let _ = tx.send(AppEvent::SearchPluginsChanged {
                ok,
                message,
                op: PluginOp::Management,
            });
            guard.disarm();
        });
    }

    fn start_search(&mut self) {
        let query = self.state.search.query.trim().to_string();
        if query.is_empty() {
            self.state.error("Enter something to search for");
            return;
        }
        if let Some(flag) = self.search_cancel.take() {
            flag.store(true, Ordering::Relaxed);
        }
        let request_id = self.search_next_id;
        self.search_next_id += 1;
        self.state.search.request_id = request_id;
        if let Some(pool) = self.inspect_pool.take() {
            pool.cancel();
        }
        self.pending_open = None;
        self.state.search.results.clear();
        self.state.search.results_visible = crate::core::state::RESULT_PAGE_SIZE;
        self.state.search.reports.clear();
        self.state.search.engines_total = 0;
        self.state.search.engines_done = 0;
        self.state.search.inspections.clear();
        self.state.search.inspect_total = 0;
        self.state.search.inspect_done = 0;
        self.state.search.details_key = None;
        self.state.search.cancelled = false;
        self.state.search.elapsed_ms = 0;
        self.state.search.last_query = Some(query.clone());
        let category = self.state.search.category.clone();
        let request = SearchRequest {
            query,
            category: category.clone(),
            engines: self.state.search.engine.clone().into_iter().collect(),
        };
        let targets = self.search.resolve_engines(&request);
        if targets.is_empty() {
            self.state.search.running = false;
            let message = if self.search.plugins().is_empty() {
                "No search plugins installed yet".to_string()
            } else if let Some(runtime_error) = self.search.runtime_error() {
                runtime_error.to_string()
            } else if let Err(runtime_error) = self.search.python() {
                runtime_error.to_string()
            } else {
                format!("No enabled plugin supports the category '{category}'")
            };
            self.state.search.reports = vec![crate::search::EngineReport {
                engine: String::new(),
                engine_name: "Search".into(),
                error: Some(message),
                ..Default::default()
            }];
            return;
        }
        self.state.search.running = true;
        self.state.search.engines_total = targets.len();
        let cancel = Arc::new(AtomicBool::new(false));
        self.search_cancel = Some(cancel.clone());
        log(
            "search",
            format!(
                "run request_id={request_id} category={category} engines={:?}",
                targets.iter().map(|(engine, _)| engine).collect::<Vec<_>>()
            ),
        );
        self.search
            .search(request, request_id, cancel, self.event_tx.clone());
    }

    fn open_search_result(&mut self, link: String, engine: String, autoplay: bool) {
        self.open_search_result_with_inspection(link, engine, autoplay);
    }

    fn set_torrent_priority(&mut self, torrent_id: &str, priority: i64) {
        let priority = priority.clamp(0, 9);
        let Some(view) = self.state.torrent_mut(torrent_id) else {
            self.state.error("Torrent not found");
            return;
        };
        if view.priority == priority {
            return;
        }
        view.priority = priority;
        view.updated_at = now_unix();
        log(
            "torrent",
            format!("set_priority id={torrent_id} priority={priority}"),
        );
        let info_hash = view.info_hash.clone();
        if let Err(e) = self.library.set_torrent_priority(&info_hash, priority) {
            self.state.error(format!("Failed to save priority: {e}"));
        }
        self.enforce_queue();
    }

    fn play_torrent(&mut self, torrent_id: &str, file_index: usize, start_position: Option<f64>) {
        let view_status = self.state.torrent(torrent_id).map(|t| t.status);
        log(
            "player",
            format!(
                "play_torrent id={torrent_id} file_index={file_index} start_position={start_position:?} status={view_status:?}"
            ),
        );
        if !self.player.has_backend() {
            self.state.error("Player backend is not initialized yet");
            return;
        }
        self.save_playback_position(true);
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            self.state.error("Torrent not found");
            return;
        };
        let Some(file) = view
            .files
            .iter()
            .find(|f| f.file_index == file_index)
            .cloned()
        else {
            self.state.error("Selected file does not exist in torrent");
            return;
        };
        if self.manager.handle(torrent_id).is_none() {
            if self.state.cleaned_torrents.contains(&view.info_hash)
                || self.is_torrent_cleaned(&view.info_hash)
            {
                self.restore_cleaned_torrent_for_playback(&view, file_index, start_position);
                return;
            }
            self.state.error("Torrent is not ready for playback yet");
            return;
        }
        // Playing a torrent should make progress even if the download was
        // waiting for selection or paused. Playing an already-selected file
        // keeps the rest of the multi-selection intact.
        let file_selected = view
            .files
            .iter()
            .find(|f| f.file_index == file_index)
            .is_some_and(|f| f.selected);
        if !file_selected {
            self.select_file(torrent_id, file_index);
        } else if view.selected_file != Some(file_index) {
            if let Some(v) = self.state.torrent_mut(torrent_id) {
                v.selected_file = Some(file_index);
                v.updated_at = now_unix();
            }
            self.persist_torrent(torrent_id);
        }
        if matches!(
            view.status,
            TorrentStatus::AwaitingSelection | TorrentStatus::Queued | TorrentStatus::Paused
        ) {
            if let Some(v) = self.state.torrent_mut(torrent_id)
                && matches!(
                    v.status,
                    TorrentStatus::AwaitingSelection | TorrentStatus::Paused
                )
            {
                v.status = TorrentStatus::Queued;
                v.selected_file = Some(file_index);
            }
            self.persist_torrent(torrent_id);
            self.enforce_queue();
        }
        let label = format!("{} - {}", view.name, file.relative_path);
        log(
            "player",
            format!("open torrent stream label={label:?} size={}", file.size),
        );
        self.pending_play_position = start_position;
        self.prepare_playback_subtitles(torrent_id, file_index);
        let manager = self.manager.clone();
        let registry = self.player.stream_registry().clone();
        let runtime = self.manager.session().runtime_handle();
        let runtime_for_task = runtime.clone();
        let events = self.event_tx.clone();
        let id = torrent_id.to_string();
        let label_for_task = label.clone();
        runtime.spawn(async move {
            match manager
                .open_video_source(&id, file_index, label_for_task)
                .await
            {
                Ok((source, size)) => {
                    let token = registry.register(source, size, runtime_for_task);
                    let _ = events.send(AppEvent::StreamReady {
                        token,
                        size,
                        label,
                        torrent_id: id,
                        file_index,
                    });
                }
                Err(e) => {
                    let _ = events.send(AppEvent::StreamFailed {
                        torrent_id: id,
                        file_index,
                        error: e.to_string(),
                    });
                }
            }
        });
    }

    pub fn continue_history(&mut self, entry: &HistoryEntry) {
        log(
            "player",
            format!(
                "continue_history title={:?} torrent_id={:?} file_index={:?} position={:.2}",
                entry.title, entry.torrent_id, entry.file_index, entry.position
            ),
        );
        let resume = crate::library::manager::resume_position(entry.position, entry.duration);
        log(
            "player",
            format!(
                "continue_history resume={resume:?} (stored {:.2}/{:.2})",
                entry.position, entry.duration
            ),
        );
        if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index) {
            let status = self.state.torrent(torrent_id).map(|t| t.status);
            let streamable =
                self.manager.handle(torrent_id).is_some() && status != Some(TorrentStatus::Failed);
            if streamable {
                self.play_torrent(torrent_id, file_index, resume);
                return;
            }
            let fallback_allowed = matches!(
                status,
                None | Some(TorrentStatus::Completed) | Some(TorrentStatus::Failed)
            );
            if fallback_allowed && self.open_history_fallback(entry) {
                return;
            }
            self.play_torrent(torrent_id, file_index, resume);
        } else if let Some(path) = &entry.source_path {
            self.open_local(PathBuf::from(path), resume.unwrap_or(0.0));
        } else {
            self.state
                .error("This history entry has no playable source");
        }
    }

    fn open_history_fallback(&mut self, entry: &HistoryEntry) -> bool {
        let Some(path) = entry.fallback_path.as_deref() else {
            return false;
        };
        let path = PathBuf::from(path);
        if !path.is_file() {
            return false;
        }
        log(
            "player",
            format!(
                "history fallback for title={:?} path={} position={:.2}",
                entry.title,
                path.display(),
                entry.position
            ),
        );
        let resume = crate::library::manager::resume_position(entry.position, entry.duration);
        self.open_local(path, resume.unwrap_or(0.0));
        true
    }

    fn save_settings(&mut self, settings: AppSettings) {
        let mut settings = settings;
        if let Err(error) =
            crate::search::validate_discover_category(&settings.search_default_category)
        {
            self.state.error(error);
            return;
        }
        settings.volume = settings.volume.clamp(0.0, 100.0);
        settings.max_concurrent_downloads = settings.max_concurrent_downloads.max(1);
        log(
            "settings",
            format!(
                "save_settings download_dir={} max_concurrent={} download_limit_kbps={:?} upload_limit_kbps={:?} resume_on_start={} restore_position={} autoplay={}",
                settings.download_dir.display(),
                settings.max_concurrent_downloads,
                settings.download_speed_limit_kbps,
                settings.upload_speed_limit_kbps,
                settings.resume_downloads_on_start,
                settings.restore_playback_position,
                settings.autoplay_on_open
            ),
        );
        if settings.download_dir.as_os_str().is_empty() {
            self.state.error("Download directory cannot be empty");
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&settings.download_dir) {
            self.state
                .error(format!("Cannot create download directory: {e}"));
            return;
        }
        // Volume is changed from the player controls, not the settings form;
        // keep the live value rather than overwriting it with a stale draft.
        settings.volume = self.state.settings.volume;
        if let Err(e) = self.library.save_settings(&settings) {
            self.state.error(format!("Failed to save settings: {e}"));
            return;
        }
        let auto_update_was_off = !self.state.settings.plugin_auto_update;
        let auto_update_enabled = settings.plugin_auto_update;
        let cleanup_now = !settings.keep_downloaded_files;
        self.state.settings = settings;
        if cleanup_now {
            self.cleanup_managed_downloads("settings saved");
        }
        if auto_update_was_off && auto_update_enabled && !self.auto_plugin_update_running {
            self.last_auto_plugin_update = Instant::now();
            self.auto_plugin_update_running = true;
            self.spawn_search_plugin_auto_update();
        }
        self.refresh_automatic_downloads();
        self.refresh_media_config();
        if let Some(open_id) = self.state.search.details_item.clone() {
            self.start_availability_lookup(&open_id);
        }
        self.sync_player_state();
        self.state.notify("Settings saved");
        self.enforce_queue();
    }

    fn persist_volume(&mut self) {
        let volume = self.player.state().volume;
        self.state.settings.volume = volume;
        if let Err(e) = self.library.save_settings(&self.state.settings) {
            if self.last_saved_error.as_deref() != Some(&e.to_string()) {
                self.last_saved_error = Some(e.to_string());
                self.state.error(format!("Failed to save volume: {e}"));
            }
        } else {
            log("settings", format!("persisted volume={volume:.0}"));
        }
    }

    fn persist_torrent(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            return;
        };
        let result = if self.library.has_torrent(&view.info_hash) {
            self.library.update_torrent_status(&view)
        } else {
            self.library.save_torrent(&view)
        };
        if let Err(e) = result
            && self.last_saved_error.as_deref() != Some(&e.to_string())
        {
            self.last_saved_error = Some(e.to_string());
            self.state.error(format!("Library storage error: {e}"));
        }
    }

    fn enforce_queue(&mut self) {
        let max = self.state.settings.max_concurrent_downloads.max(1) as usize;
        let active = self
            .state
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Downloading)
            .count();
        let mut budget = max.saturating_sub(active);
        if budget == 0 {
            return;
        }
        let playback_targets = if self.playback_downloads_active() {
            Some(self.playback_download_targets())
        } else {
            None
        };
        let mut queued: Vec<(String, i64, i64)> = self
            .state
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Queued)
            // While a video plays only it and the next episode may take a slot;
            // the rest wait for playback to end.
            .filter(|t| {
                playback_targets
                    .as_ref()
                    .map(|targets| targets.contains(&t.id))
                    .unwrap_or(true)
            })
            .map(|t| (t.id.clone(), t.priority, t.added_at))
            .collect();
        queued.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
        let queued_ids: Vec<String> = queued.into_iter().map(|(id, _, _)| id).collect();
        for id in queued_ids {
            if budget == 0 {
                break;
            }
            let Some(view) = self.state.torrent(&id).cloned() else {
                continue;
            };
            let selected = view.selected_file_indices();
            if selected.is_empty() {
                if let Some(v) = self.state.torrent_mut(&id) {
                    v.status = TorrentStatus::AwaitingSelection;
                }
                continue;
            }
            if self.manager.handle(&id).is_none() {
                continue;
            }
            log(
                "queue",
                format!(
                    "starting queued torrent id={id} selected={selected:?} active={active} max={max}"
                ),
            );
            match self
                .manager
                .select_files(&id, &selected)
                .and_then(|_| self.manager.start_download(&id))
            {
                Ok(()) => {
                    if let Some(v) = self.state.torrent_mut(&id) {
                        v.status = TorrentStatus::Downloading;
                        v.error = None;
                        v.updated_at = now_unix();
                    }
                    log(
                        "queue",
                        format!("torrent started id={id} status=Downloading"),
                    );
                    self.persist_torrent(&id);
                    budget = budget.saturating_sub(1);
                }
                Err(e) => {
                    log(
                        "queue",
                        format!("failed to start queued torrent id={id}: {e}"),
                    );
                    if let Some(v) = self.state.torrent_mut(&id) {
                        v.status = TorrentStatus::Failed;
                        v.error = Some(crate::core::errors::redact_sensitive(&e.to_string()));
                    }
                    self.persist_torrent(&id);
                }
            }
        }
    }

    pub fn play_local_for_test(&mut self, path: PathBuf) {
        if !self.player.has_backend() {
            let _ = self
                .player
                .ensure_headless_backend(self.state.settings.volume);
        }
        self.open_local(path, 0.0);
    }

    /// Drain mpv player events and sync the player part of the app state.
    /// Returns true when UI-visible player state may have changed. Called by
    /// the foreground event task as soon as mpv signals something, and by the
    /// polling tick as a fallback.
    pub fn process_player_events(&mut self) -> crate::playback::events::PlayerEvents {
        crate::logging::with_scope("evt", || {
            let mut outcome = self.player.process_events();
            if outcome.changed {
                self.sync_player_state();
            }
            if self.maybe_auto_select_embedded_subtitle() {
                outcome.changed = true;
                outcome.position_only = false;
            }
            self.save_playback_position(false);
            outcome
        })
    }

    /// Drain backend events, poll engine stats, and manage the download queue.
    /// Returns true when UI-visible state may have changed.
    pub fn process_events(&mut self) -> bool {
        crate::logging::with_scope("evt", || {
            let mut changed = false;
            while let Ok(event) = self.event_rx.try_recv() {
                changed = true;
                self.apply_event(event);
            }
            if self.process_player_events().changed {
                changed = true;
            }
            if self
                .media_details_exit_deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                self.close_media_details();
                changed = true;
            }
            if self.last_stats_poll.elapsed() >= Duration::from_millis(400) {
                self.last_stats_poll = Instant::now();
                if self.poll_torrent_stats() {
                    changed = true;
                }
                self.playback_downloads_tick();
            }
            if self.state.settings.plugin_auto_update
                && !self.auto_plugin_update_running
                && self.last_auto_plugin_update.elapsed() >= PLUGIN_AUTO_UPDATE_INTERVAL
            {
                self.last_auto_plugin_update = Instant::now();
                self.auto_plugin_update_running = true;
                self.spawn_search_plugin_auto_update();
            }
            if self.state.update.staged_version.is_none()
                && self.last_update_check.elapsed() >= UPDATE_CHECK_INTERVAL
            {
                self.check_for_updates();
            }
            changed
        })
    }

    fn apply_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::TorrentResolveStarted {
                request_id,
                reference,
                download_dir,
            } => {
                log(
                    "event",
                    format!(
                        "TorrentResolveStarted request_id={request_id} reference={reference} download_dir={}",
                        download_dir.display()
                    ),
                );
            }
            AppEvent::TorrentMetadataResolved {
                request_id,
                id,
                info_hash,
                name,
                source_reference,
                download_dir,
                files,
                total_size,
                added_at,
            } => {
                log(
                    "event",
                    format!(
                        "TorrentMetadataResolved request_id={request_id} id={id} name={name:?} info_hash={info_hash} files={} total_size={total_size}",
                        files.len()
                    ),
                );
                let Some(pending) = self.pending.remove(&request_id) else {
                    log(
                        "torrent",
                        format!(
                            "ignoring metadata for cancelled/missing request_id={request_id} id={id}"
                        ),
                    );
                    self.state.restoring_torrents.remove(&request_id);
                    if self.cancelled_requests.remove(&request_id) {
                        let _ = self.manager.remove_torrent(&id, false);
                    }
                    return;
                };
                let available = |idx: usize| files.iter().any(|f| f.file_index == idx);
                let saved_primary = pending
                    .restore
                    .as_ref()
                    .and_then(|r| r.selected_file)
                    .filter(|sel| available(*sel));
                let mut selected_files: Vec<usize> = pending
                    .restore
                    .as_ref()
                    .map(|r| {
                        r.selected_files
                            .iter()
                            .copied()
                            .filter(|idx| available(*idx))
                            .collect()
                    })
                    .unwrap_or_default();
                // New torrents with exactly one video file are unambiguous: select
                // it automatically and start it so playback can begin right away.
                // Multi-video torrents keep the manual selection screen.
                let auto_video: Option<usize> = if pending.restore.is_none() {
                    let videos: Vec<usize> = files
                        .iter()
                        .filter(|f| f.is_video)
                        .map(|f| f.file_index)
                        .collect();
                    if videos.len() == 1 {
                        Some(videos[0])
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(idx) = auto_video {
                    selected_files = vec![idx];
                }
                if let Some(sel) = saved_primary
                    && !selected_files.contains(&sel)
                {
                    selected_files.push(sel);
                }
                selected_files.sort_unstable();
                selected_files.dedup();
                let selected = saved_primary
                    .or(auto_video)
                    .or_else(|| selected_files.first().copied());
                let mut files = files;
                for f in &mut files {
                    f.selected = selected_files.contains(&f.file_index);
                }
                let added = pending
                    .restore
                    .as_ref()
                    .map(|r| r.added_at)
                    .unwrap_or(added_at);
                let priority = pending.restore.as_ref().map(|r| r.priority).unwrap_or(0);
                let status = if let Some(restore) = &pending.restore {
                    if !selected_files.is_empty() {
                        let should_resume =
                            crate::library::manager::should_resume(restore.saved_status);
                        if restore.resume
                            || (should_resume && self.state.settings.resume_downloads_on_start)
                        {
                            TorrentStatus::Queued
                        } else if should_resume {
                            TorrentStatus::Paused
                        } else {
                            restore.saved_status
                        }
                    } else {
                        TorrentStatus::AwaitingSelection
                    }
                } else if auto_video.is_some() {
                    TorrentStatus::Queued
                } else {
                    TorrentStatus::AwaitingSelection
                };
                let provisional_id = pending.provisional_id.clone();
                self.state.restoring_torrents.remove(&request_id);
                let was_selected =
                    self.state.selected_torrent.as_deref() == Some(provisional_id.as_str());
                if provisional_id != id {
                    self.state.torrents.retain(|t| t.id != provisional_id);
                }
                let view = TorrentView {
                    id: id.clone(),
                    info_hash: info_hash.clone(),
                    name,
                    source_reference,
                    source_engine: pending.source_engine.clone(),
                    download_dir,
                    status,
                    priority,
                    files,
                    selected_file: selected,
                    stats: DownloadStats {
                        total_bytes: total_size,
                        ..Default::default()
                    },
                    error: None,
                    added_at: added,
                    updated_at: now_unix(),
                };
                log(
                    "torrent",
                    format!(
                        "resolved id={id} name={:?} status={:?} selected_file={:?} selected_files={selected_files:?} priority={priority} restore={} download_dir={}",
                        view.name,
                        view.status,
                        view.selected_file,
                        pending.restore.is_some(),
                        view.download_dir.display()
                    ),
                );
                self.state.upsert_torrent(view);
                {
                    let (media_name, media_files) = self
                        .state
                        .torrent(&id)
                        .map(|v| (v.name.clone(), v.files.clone()))
                        .unwrap_or_default();
                    self.register_media_for_torrent(&id, &media_name, &media_files, &request_id);
                }
                if was_selected || pending.restore.is_some() {
                    self.state.selected_torrent = Some(id.clone());
                }
                if !selected_files.is_empty()
                    && let Err(e) = self.manager.select_files(&id, &selected_files)
                {
                    log(
                        "torrent",
                        format!("restore selected files failed id={id}: {e}"),
                    );
                    if let Some(v) = self.state.torrent_mut(&id) {
                        v.error = Some(crate::core::errors::redact_sensitive(&format!(
                            "Failed to restore selected files: {e}"
                        )));
                    }
                }
                // Inspect actual engine state after selection/verification.
                if let Some((engine_status, stats)) = self.manager.status_and_stats(&id) {
                    log(
                        "torrent",
                        format!(
                            "engine state after resolve id={id} status={engine_status:?} progress={} total={} finished={}",
                            stats.progress_bytes, stats.total_bytes, stats.finished
                        ),
                    );
                    if let Some(v) = self.state.torrent_mut(&id) {
                        v.stats = stats;
                        if pending.restore.is_some()
                            && v.status != TorrentStatus::Queued
                            && engine_status == TorrentStatus::Completed
                        {
                            v.status = TorrentStatus::Completed;
                        }
                    }
                }
                self.persist_torrent(&id);
                self.enforce_queue();
                let playback_idle = matches!(
                    self.state.player.status,
                    crate::core::state::PlaybackStatus::Idle
                        | crate::core::state::PlaybackStatus::Ended
                        | crate::core::state::PlaybackStatus::Failed
                );
                let want_autoplay = pending
                    .autoplay
                    .unwrap_or(self.state.settings.autoplay_on_open);
                if let Some(file_index) = auto_video
                    && self.player.has_backend()
                    && want_autoplay
                    && playback_idle
                {
                    log(
                        "player",
                        format!("auto-play single video torrent id={id} file_index={file_index}"),
                    );
                    self.play_torrent(&id, file_index, None);
                }
            }
            AppEvent::TorrentResolveFailed {
                request_id,
                reference,
                error,
            } => {
                log(
                    "event",
                    format!(
                        "TorrentResolveFailed request_id={request_id} reference={reference} error={error}"
                    ),
                );
                self.cancelled_requests.remove(&request_id);
                if let Some(pending) = self.pending.remove(&request_id) {
                    self.state.restoring_torrents.remove(&request_id);
                    // A failed restore must not leave its library re-download
                    // armed: the next retry would consume it. Keyed by this
                    // request id, so a newer retry stays intact.
                    self.pending_restores.remove(&request_id);
                    if pending.restore.is_some() {
                        if let Some(view) = self.state.torrent_mut(&pending.provisional_id) {
                            view.status = TorrentStatus::Failed;
                            view.error = Some(crate::core::errors::redact_sensitive(&error));
                        }
                        self.persist_torrent(&pending.provisional_id);
                    } else {
                        self.state
                            .torrents
                            .retain(|t| t.id != pending.provisional_id);
                        if self.state.selected_torrent.as_deref()
                            == Some(pending.provisional_id.as_str())
                        {
                            self.state.selected_torrent = None;
                        }
                    }
                }
                self.state.error(format!("Torrent failed: {error}"));
            }
            AppEvent::StreamReady {
                token,
                size,
                label,
                torrent_id,
                file_index,
            } => {
                log(
                    "event",
                    format!(
                        "StreamReady torrent_id={torrent_id} file_index={file_index} label={label:?} size={size}"
                    ),
                );
                let restore_pos = self.pending_play_position.take().or_else(|| {
                    if self.state.settings.restore_playback_position {
                        self.library
                            .history_for(&torrent_id, file_index)
                            .and_then(|h| {
                                crate::library::manager::resume_position(h.position, h.duration)
                            })
                    } else {
                        None
                    }
                });
                match self.player.open_registered_stream(
                    &token,
                    size,
                    label.clone(),
                    Some(torrent_id.clone()),
                    Some(file_index),
                ) {
                    Ok(()) => {
                        log(
                            "player",
                            format!(
                                "torrent stream opened label={label:?} restore_position={restore_pos:?} autoplay={}",
                                self.state.settings.autoplay_on_open
                            ),
                        );
                        if let Some(pos) = restore_pos
                            && pos > 0.5
                        {
                            log(
                                "player",
                                format!("request initial playback position {pos:.2}"),
                            );
                            self.player.request_initial_position(pos);
                        }
                        if self.state.settings.autoplay_on_open {
                            if let Err(e) = self.player.play() {
                                self.state.error(e.to_string());
                            }
                        } else {
                            let _ = self.player.pause();
                        }
                        self.playback_identity = Some(PlaybackIdentity::Torrent {
                            id: torrent_id.clone(),
                            file_index,
                            title: label,
                        });
                        self.sync_player_state();
                        self.enter_player_screen();
                        log("ui", "screen -> Player (torrent stream)");
                        self.playback_downloads_started(&torrent_id, file_index);
                        self.maybe_auto_select_subtitles(&torrent_id, file_index);
                    }
                    Err(e) => {
                        log(
                            "player",
                            format!("failed to open registered torrent stream: {e}"),
                        );
                        self.player.stream_registry().unregister(&token);
                        self.state.error(e.to_string());
                    }
                }
            }
            AppEvent::StreamFailed {
                torrent_id,
                file_index,
                error,
            } => {
                log(
                    "event",
                    format!(
                        "StreamFailed torrent_id={torrent_id} file_index={file_index} error={error}"
                    ),
                );
                self.state.player.error = Some(crate::core::errors::redact_sensitive(&error));
                self.state.player.status = PlaybackStatus::Failed;
                self.state.error(format!("Playback failed: {error}"));
            }
            AppEvent::ThumbnailReady {
                torrent_id,
                file_index,
                local_path,
            } => {
                log(
                    "event",
                    format!(
                        "ThumbnailReady torrent_id={torrent_id:?} file_index={file_index:?} local={}",
                        local_path.as_ref().is_some_and(|path| path.exists())
                    ),
                );
                self.clear_thumbnail_inflight(
                    torrent_id.as_deref(),
                    file_index,
                    local_path.as_deref(),
                );
                if let (Some(torrent_id), Some(file_index)) = (torrent_id.as_deref(), file_index) {
                    self.apply_thumbnail_poster(torrent_id, file_index);
                }
            }
            AppEvent::ThumbnailFailed {
                torrent_id,
                file_index,
                local_path,
            } => {
                log(
                    "event",
                    format!("ThumbnailFailed torrent_id={torrent_id:?} file_index={file_index:?}"),
                );
                self.clear_thumbnail_inflight(
                    torrent_id.as_deref(),
                    file_index,
                    local_path.as_deref(),
                );
            }
            AppEvent::SearchEngineFinished {
                request_id,
                results,
                report,
                completed,
                total,
                elapsed_ms,
            } => {
                if request_id == self.state.search.request_id {
                    log(
                        "search",
                        format!(
                            "engine finished request_id={request_id} engine={} completed={completed}/{total} results={} error={:?}",
                            report.engine,
                            results.len(),
                            report.error
                        ),
                    );
                    self.state.search.results.extend(results);
                    if let Some(existing) = self
                        .state
                        .search
                        .reports
                        .iter_mut()
                        .find(|existing| existing.engine == report.engine)
                    {
                        *existing = report;
                    } else {
                        self.state.search.reports.push(report);
                    }
                    self.state.search.engines_total = total;
                    self.state.search.engines_done = completed;
                    self.state.search.elapsed_ms = elapsed_ms;
                    self.queue_inspections_for_results(request_id);
                }
            }
            AppEvent::SearchFinished {
                request_id,
                results,
                reports,
                elapsed_ms,
                cancelled,
            } => {
                if request_id == self.state.search.request_id {
                    self.state.search.running = false;
                    self.state.search.results = results;
                    self.state.search.reports = reports;
                    self.state.search.elapsed_ms = elapsed_ms;
                    self.state.search.cancelled = cancelled;
                    self.state.search.engines_done = self.state.search.engines_total;
                    log(
                        "search",
                        format!(
                            "finished request_id={request_id} results={} reports={} cancelled={cancelled} elapsed_ms={elapsed_ms}",
                            self.state.search.results.len(),
                            self.state.search.reports.len()
                        ),
                    );
                    if self.state.settings.plugin_auto_disable && !cancelled {
                        self.maybe_auto_disable_unreliable_plugins();
                    }
                    self.queue_inspections_for_results(request_id);
                }
            }
            AppEvent::BackupCreated { ok, message } => {
                self.state.backup_creating = false;
                if ok {
                    self.state.notify(message);
                } else {
                    self.state.error(message);
                }
            }
            AppEvent::BackupRestored { ok, message } => {
                self.state.backup_restoring = false;
                if ok {
                    self.search.reload_from_disk();
                    self.state.notify(message);
                } else {
                    self.state.error(message);
                }
            }
            AppEvent::PluginAutoUpdateFinished { message } => {
                self.auto_plugin_update_running = false;
                self.search.reload_from_disk();
                if !message.is_empty() {
                    self.state.search.plugin_message = Some((message.clone(), false));
                    self.state.notify(message);
                }
            }
            AppEvent::PluginProgress {
                label,
                done,
                total,
                current,
            } => {
                self.state.search.plugin_progress = Some(PluginProgress {
                    label,
                    done,
                    total,
                    current,
                });
            }
            AppEvent::PluginTestFinished { engine, outcome } => {
                let state = self
                    .state
                    .search
                    .plugin_tests
                    .entry(engine.clone())
                    .or_insert_with(|| PluginTestState {
                        running: false,
                        report: None,
                        error: None,
                    });
                state.running = false;
                match outcome {
                    Ok(report) => {
                        log(
                            "search",
                            format!(
                                "plugin test finished engine={engine} summary={}",
                                report.summary()
                            ),
                        );
                        state.report = Some(report);
                        state.error = None;
                    }
                    Err(error) => {
                        log(
                            "search",
                            format!("plugin test failed engine={engine} error={error}"),
                        );
                        state.report = None;
                        state.error = Some(error);
                    }
                }
            }
            AppEvent::SearchPluginsChanged { ok, message, op } => {
                match op {
                    PluginOp::Refresh => self.state.search.plugins_refreshing = false,
                    PluginOp::CheckUpdates => self.state.search.plugins_checking_updates = false,
                    PluginOp::Management => self.state.search.plugin_progress = None,
                    PluginOp::Background => {}
                }
                self.search.reload_from_disk();
                if !message.is_empty() {
                    self.state.search.plugin_message = Some((message.clone(), !ok));
                    if ok {
                        self.state.notify(message);
                    } else {
                        self.state.error(message);
                    }
                }
            }
            AppEvent::SearchHandoffReady {
                engine,
                engine_name,
                torrent_path,
                autoplay,
            } => {
                self.state.search.handoff_pending = None;
                log(
                    "search",
                    format!(
                        "handoff ready engine={engine} autoplay={autoplay} path={}",
                        torrent_path.display()
                    ),
                );
                self.submit_torrent_from_engine(
                    torrent_path.to_string_lossy().to_string(),
                    None,
                    Some(autoplay),
                    engine_name.clone(),
                );
                self.state
                    .notify(format!("Added torrent from {engine_name}"));
            }
            AppEvent::SearchHandoffFailed {
                engine,
                engine_name,
                message,
            } => {
                self.state.search.handoff_pending = None;
                log(
                    "search",
                    format!("handoff failed engine={engine} error={message}"),
                );
                self.state.error(format!(
                    "Could not download torrent from {engine_name}: {message}"
                ));
            }
            AppEvent::InspectionFinished {
                request_id,
                key,
                outcome,
                prefetched_torrent,
            } => {
                self.handle_inspection_finished(request_id, key, outcome, prefetched_torrent);
            }
            AppEvent::ArtworkReady {
                info_hash,
                artwork_id,
                file_index,
                outcome,
            } => {
                self.handle_artwork_ready(&info_hash, &artwork_id, file_index, outcome);
            }
            AppEvent::SubtitleReady {
                torrent_id,
                subtitle_id,
                label,
                path,
                error,
            } => {
                self.handle_subtitle_ready(&torrent_id, &subtitle_id, &label, path, error);
            }
            AppEvent::ExternalMetadataFinished { info_hash, outcome } => {
                self.handle_external_metadata_finished(&info_hash, *outcome);
            }
            AppEvent::ProviderTestFinished { provider, result } => {
                self.handle_provider_test_finished(provider, result);
            }
            AppEvent::AvailabilityFinished { item_id, outcome } => {
                self.handle_availability_finished(&item_id, outcome);
            }
            AppEvent::MediaLibraryChanged => {
                self.load_media_library();
            }
            AppEvent::InspectionQueued { key } => {
                log("search", format!("inspection queued key={key}"));
            }
            AppEvent::UpdateCheckFinished { release, error } => {
                self.update_check_running = false;
                self.state.update.checking = false;
                match (release, error) {
                    (Some(release), _) => {
                        log(
                            "update",
                            format!(
                                "available version={} asset={}",
                                release.version, release.asset_name
                            ),
                        );
                        self.state.update.available_version = Some(release.version.clone());
                        self.state.update.release_url = Some(release.html_url.clone());
                        self.state
                            .notify(format!("Downloading update v{}…", release.version));
                        self.spawn_update_download(release);
                    }
                    (None, Some(error)) => {
                        log("update", format!("check failed error={error}"));
                        self.state.update.error = Some(error);
                    }
                    (None, None) => {
                        log("update", "already up to date");
                        self.state.update.error = None;
                    }
                }
            }
            AppEvent::UpdateDownloadFinished { version, error } => {
                self.update_download_running = false;
                self.state.update.downloading = false;
                match (version, error) {
                    (Some(version), _) => {
                        log("update", format!("staged version={version}"));
                        self.state.update.staged_version = Some(version.clone());
                        self.state.update.error = None;
                        self.state
                            .notify(format!("Update v{version} ready - restart to install"));
                    }
                    (None, Some(error)) => {
                        log("update", format!("download failed error={error}"));
                        self.state.update.error = Some(error);
                    }
                    (None, None) => {}
                }
            }
            AppEvent::Notification { message, is_error } => {
                log(
                    "event",
                    format!("Notification is_error={is_error} message={message}"),
                );
                self.state.notification =
                    Some(crate::core::state::Notification { message, is_error });
            }
        }
    }

    fn poll_torrent_stats(&mut self) -> bool {
        let ids = self.manager.ids();
        let mut changed = false;
        let mut newly_completed = Vec::new();
        let mut thumbnail_targets: Vec<(String, usize)> = Vec::new();
        for id in ids {
            let Some((engine_status, stats)) = self.manager.status_and_stats(&id) else {
                continue;
            };
            let Some(view) = self.state.torrent_mut(&id) else {
                continue;
            };
            let old_status = view.status;
            let old_progress = view.stats.progress_bytes;
            let old_error = view.error.clone();
            let old_engine_state = view.stats.engine_state.clone();
            view.stats = stats.clone();
            if stats.error.is_some() {
                view.error = stats
                    .error
                    .as_deref()
                    .map(crate::core::errors::redact_sensitive);
            }
            let new_status = match old_status {
                TorrentStatus::ResolvingMetadata
                | TorrentStatus::AwaitingSelection
                | TorrentStatus::Queued => old_status,
                _ => engine_status,
            };
            view.status = new_status;
            if old_status != new_status || old_engine_state != view.stats.engine_state {
                log(
                    "torrent",
                    format!(
                        "id={id} status {:?} -> {:?} engine={:?}->{:?} progress={} total={} peers={}",
                        old_status,
                        new_status,
                        old_engine_state,
                        view.stats.engine_state,
                        view.stats.progress_bytes,
                        view.stats.total_bytes,
                        view.stats.peers
                    ),
                );
            }
            if stats.error.is_some() && view.error != old_error {
                log(
                    "torrent",
                    format!(
                        "id={id} engine error: {}",
                        view.error.as_deref().unwrap_or("unknown")
                    ),
                );
            }
            if stats.progress_bytes != old_progress {
                let percent = |bytes: u64| {
                    bytes
                        .saturating_mul(100)
                        .checked_div(stats.total_bytes)
                        .unwrap_or(0)
                };
                let old_pct = percent(old_progress);
                let new_pct = percent(stats.progress_bytes);
                if old_pct / 5 != new_pct / 5 {
                    log(
                        "torrent",
                        format!(
                            "id={id} progress {old_pct}% -> {new_pct}% ({}/{}) finished={}",
                            stats.progress_bytes, stats.total_bytes, stats.finished
                        ),
                    );
                }
            }
            if new_status == TorrentStatus::Completed {
                for fi in view.selected_file_indices() {
                    thumbnail_targets.push((id.clone(), fi));
                }
            }
            if old_status != new_status
                || old_progress != stats.progress_bytes
                || stats.error.is_some()
            {
                changed = true;
                view.updated_at = now_unix();
            }
            if new_status == TorrentStatus::Completed && old_status != TorrentStatus::Completed {
                newly_completed.push(id.clone());
            } else if old_status != new_status {
                self.persist_torrent(&id);
            }
            if new_status == TorrentStatus::Failed && old_status != TorrentStatus::Failed {
                self.persist_torrent(&id);
            }
        }
        for id in newly_completed {
            if let Some(view) = self.state.torrent_mut(&id) {
                view.stats.finished = true;
                view.updated_at = now_unix();
            }
            let name = self
                .state
                .torrent(&id)
                .map(|v| v.name.clone())
                .unwrap_or_else(|| id.clone());
            log(
                "torrent",
                format!("download completed id={id} name={name:?}"),
            );
            self.persist_torrent(&id);
            self.state.notify(format!("Download completed: {name}"));
            let info_hash = self
                .state
                .torrent(&id)
                .map(|v| v.info_hash.clone())
                .unwrap_or_else(|| id.clone());
            self.refresh_managed_fingerprints(&info_hash);
            self.cleanup_managed_downloads("download completed");
            changed = true;
        }
        for (id, file_index) in thumbnail_targets {
            self.maybe_spawn_torrent_thumbnail(&id, file_index);
        }
        self.enforce_queue();
        changed
    }

    fn save_playback_position(&mut self, force: bool) {
        if !force && self.last_position_save.elapsed() < Duration::from_secs(2) {
            return;
        }
        if force {
            self.capture_last_frame();
        }
        let Some(identity) = self.playback_identity.clone() else {
            return;
        };
        let player_state = self.player.state();
        let position = player_state.position;
        let duration = player_state.duration;
        if !force
            && !matches!(
                player_state.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused
            )
        {
            return;
        }
        self.last_position_save = Instant::now();
        if force {
            log(
                "playback",
                format!(
                    "save playback position title={:?} position={:.2} duration={:.2}",
                    match &identity {
                        PlaybackIdentity::Torrent { title, .. } => title,
                        PlaybackIdentity::Local { title, .. } => title,
                    },
                    position,
                    duration
                ),
            );
        }
        let result = match &identity {
            PlaybackIdentity::Torrent {
                id,
                file_index,
                title,
            } => {
                let fallback_path = self.state.torrent(id).and_then(|view| {
                    let file = view.files.iter().find(|f| f.file_index == *file_index)?;
                    Some(
                        view.download_dir
                            .join(&file.relative_path)
                            .to_string_lossy()
                            .into_owned(),
                    )
                });
                self.library.record_playback_with_fallback(
                    Some(id),
                    Some(*file_index),
                    title,
                    None,
                    fallback_path.as_deref(),
                    position,
                    duration,
                )
            }
            PlaybackIdentity::Local { path, title } => self.library.record_playback(
                None,
                None,
                title,
                Some(&path.to_string_lossy()),
                position,
                duration,
            ),
        };
        if let Err(e) = result {
            if self.last_saved_error.as_deref() != Some(&e.to_string()) {
                self.last_saved_error = Some(e.to_string());
                self.state
                    .error(format!("Failed to save playback position: {e}"));
            }
        } else {
            self.state.history = self.library.history(100);
        }
    }

    pub fn library_entries(&self) -> Vec<LibraryEntry> {
        self.state
            .torrents
            .iter()
            .map(LibraryEntry::from_torrent)
            .collect()
    }

    pub fn local_entries(&self) -> Vec<LibraryEntry> {
        let mut entries: Vec<LibraryEntry> = self
            .state
            .history
            .iter()
            .filter_map(|h| {
                if h.torrent_id.is_some() {
                    return None;
                }
                let path = h.source_path.as_ref()?;
                let path = PathBuf::from(path);
                Some(LibraryEntry {
                    id: format!("local:{}", path.display()),
                    name: h.title.clone(),
                    selected_filename: Some(path.to_string_lossy().to_string()),
                    selected_count: 1,
                    status: TorrentStatus::Completed,
                    progress_fraction: 1.0,
                    progress_bytes: 0,
                    total_bytes: 0,
                    download_bps: 0,
                    upload_bps: 0,
                    download_dir: path.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
                    file_index: None,
                    local_path: Some(path),
                    is_local: true,
                    can_play: true,
                    added_at: h.last_played_at,
                })
            })
            .collect();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        entries.dedup_by(|a, b| a.id == b.id);
        entries
    }

    pub fn shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        log(
            "shutdown",
            format!(
                "AppCoordinator shutdown starting screen={:?} torrents={}",
                self.state.screen,
                self.state.torrents.len()
            ),
        );
        // Stop playback before the torrent session so blocked stream reads are
        // cancelled before the runtime/session shuts down.
        if let Some(pool) = self.inspect_pool.take() {
            pool.cancel();
        }
        self.save_playback_position(true);
        self.player.shutdown();
        log("shutdown", "player stopped; stopping torrent session");
        self.stop_torrent_session_best_effort();
        log("shutdown", "AppCoordinator shutdown complete");
    }

    fn stop_torrent_session_best_effort(&self) {
        if tokio::runtime::Handle::try_current().is_ok() {
            log(
                "shutdown",
                "torrent session stop skipped (inside Tokio runtime)",
            );
            return;
        }
        let session = self.manager.session().session().clone();
        let runtime = self.manager.session().runtime_handle();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            runtime.block_on(async move {
                session.stop().await;
            });
        }));
    }
}

/// The video file to start with: the first non-sample video, else any video.
fn main_video_index(files: &[TorrentFileEntry]) -> Option<usize> {
    files
        .iter()
        .find(|f| f.is_video && !f.relative_path.to_ascii_lowercase().contains("sample"))
        .or_else(|| files.iter().find(|f| f.is_video))
        .map(|f| f.file_index)
}

impl Drop for AppCoordinator {
    fn drop(&mut self) {
        if !self.shutdown_done {
            // Best-effort orderly shutdown; ignore errors during unwind.
            log(
                "shutdown",
                "AppCoordinator dropped without explicit shutdown",
            );
            self.shutdown_done = true;
            self.save_playback_position(true);
            self.player.shutdown();
            self.stop_torrent_session_best_effort();
            log("shutdown", "AppCoordinator drop shutdown complete");
        }
    }
}

#[cfg(test)]
mod artwork_state_tests {
    use super::*;

    fn coordinator() -> (AppCoordinator, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        (coord, tmp)
    }

    #[test]
    fn cached_thumbnail_is_ready() {
        let (coord, _tmp) = coordinator();
        let path = thumbnails::torrent_thumbnail_path(&coord.thumbnail_dir, "hasha", 0);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"png").unwrap();
        assert_eq!(
            coord.artwork_state_for_torrent("hasha", 0),
            ArtworkState::Ready(path)
        );
    }

    #[test]
    fn cached_last_frame_is_available_for_history() {
        let (coord, _tmp) = coordinator();
        let hash = "f".repeat(40);
        let frame = thumbnails::torrent_last_frame_path(&coord.thumbnail_dir, &hash, 1);
        std::fs::create_dir_all(frame.parent().unwrap()).unwrap();
        std::fs::write(&frame, b"png").unwrap();
        assert_eq!(
            coord.last_frame_for_history(Some(&hash), Some(1), None),
            Some(frame)
        );
    }

    #[test]
    fn in_flight_generation_is_pending_and_never_for_a_deferred_file() {
        let (mut coord, _tmp) = coordinator();
        // No generation running for a file that is not complete yet.
        assert_eq!(
            coord.artwork_state_for_torrent("hashb", 0),
            ArtworkState::Unavailable
        );
        // Once a generation thread is registered the same key is actively
        // pending.
        coord.thumbnail_inflight.insert(("hashb".to_string(), 0));
        assert_eq!(
            coord.artwork_state_for_torrent("hashb", 0),
            ArtworkState::Pending
        );
    }

    #[test]
    fn failed_generation_settles_to_unavailable_and_keeps_the_attempt() {
        let (mut coord, _tmp) = coordinator();
        coord.thumbnail_inflight.insert(("hashc".to_string(), 0));
        coord.thumbnail_attempts.insert(("hashc".to_string(), 0));
        coord.apply_event(AppEvent::ThumbnailFailed {
            torrent_id: None,
            file_index: Some(0),
            local_path: None,
        });
        // A failure without a torrent id cannot clear a torrent key, but the
        // local path form must clear the local in-flight entry.
        let local = std::path::PathBuf::from("/tmp/movie.mkv");
        coord.local_thumbnail_inflight.insert(local.clone());
        coord.local_thumbnail_attempts.insert(local.clone());
        coord.apply_event(AppEvent::ThumbnailFailed {
            torrent_id: None,
            file_index: None,
            local_path: Some(local.clone()),
        });
        assert_eq!(
            coord.artwork_state_for_local(&local),
            ArtworkState::Unavailable,
            "a finished failure must not look pending"
        );
        assert!(
            coord.local_thumbnail_attempts.contains(&local),
            "the attempt stays recorded so rendering never re-requests it"
        );
    }

    #[test]
    fn stale_completion_for_a_removed_torrent_is_ignored() {
        let (mut coord, _tmp) = coordinator();
        coord.thumbnail_inflight.insert(("gone".to_string(), 0));
        // The torrent no longer exists in state, so the id cannot be mapped to
        // an info hash; the event must not panic or touch other entries.
        coord.apply_event(AppEvent::ThumbnailReady {
            torrent_id: Some("missing-torrent".to_string()),
            file_index: Some(0),
            local_path: None,
        });
        assert_eq!(
            coord.artwork_state_for_torrent("gone", 0),
            ArtworkState::Pending,
            "an unrelated in-flight entry must survive a stale event"
        );
    }

    #[test]
    fn local_failure_does_not_restart_generation() {
        let (mut coord, _tmp) = coordinator();
        let local = std::path::PathBuf::from("/tmp/failing.mkv");
        coord.local_thumbnail_attempts.insert(local.clone());
        coord.local_thumbnail_inflight.insert(local.clone());
        coord.apply_event(AppEvent::ThumbnailFailed {
            torrent_id: None,
            file_index: None,
            local_path: Some(local.clone()),
        });
        assert_eq!(
            coord.artwork_state_for_local(&local),
            ArtworkState::Unavailable
        );
        assert!(
            coord.local_thumbnail_attempts.contains(&local),
            "failed local artwork is remembered and not retried on render"
        );
    }

    #[test]
    fn torrent_success_sets_ready_for_the_right_key_and_clears_others_untouched() {
        use crate::core::state::{DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView};
        let (mut coord, _tmp) = coordinator();
        let make = |hash: &str| TorrentView {
            id: format!("id-{hash}"),
            info_hash: hash.to_string(),
            name: "show.mkv".to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{hash}"),
            source_engine: None,
            download_dir: std::path::PathBuf::from("/tmp"),
            status: TorrentStatus::Completed,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: "show.mkv".to_string(),
                size: 1,
                selected: true,
                is_video: true,
            }],
            selected_file: Some(0),
            stats: DownloadStats::default(),
            error: None,
            added_at: 0,
            updated_at: 0,
        };
        coord.state.torrents = vec![make("aa"), make("bb")];
        // The generated thumbnail for aa/0 lands on disk.
        let out = thumbnails::torrent_thumbnail_path(&coord.thumbnail_dir, "aa", 0);
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(&out, b"png").unwrap();
        coord.thumbnail_inflight.insert(("aa".to_string(), 0));
        coord.thumbnail_inflight.insert(("bb".to_string(), 0));
        coord.apply_event(AppEvent::ThumbnailReady {
            torrent_id: Some("id-aa".to_string()),
            file_index: Some(0),
            local_path: None,
        });
        // Cache invalidation: the finished generation resolves to Ready and
        // only its own key is affected.
        assert_eq!(
            coord.artwork_state_for_torrent("aa", 0),
            ArtworkState::Ready(out)
        );
        assert_eq!(
            coord.artwork_state_for_torrent("bb", 0),
            ArtworkState::Pending
        );
    }

    #[test]
    fn unrelated_completion_keeps_other_inflight_entries() {
        let (mut coord, _tmp) = coordinator();
        coord.thumbnail_inflight.insert(("hashd".to_string(), 0));
        let other = std::path::PathBuf::from("/tmp/unrelated.mkv");
        coord.local_thumbnail_inflight.insert(other.clone());
        coord.apply_event(AppEvent::ThumbnailReady {
            torrent_id: None,
            file_index: None,
            local_path: Some(other.clone()),
        });
        assert_eq!(
            coord.artwork_state_for_torrent("hashd", 0),
            ArtworkState::Pending,
            "finishing one local thumbnail must not clear a torrent entry"
        );
        assert_eq!(
            coord.artwork_state_for_local(&other),
            ArtworkState::Unavailable
        );
    }

    #[test]
    fn navigation_does_not_change_artwork_state() {
        let (mut coord, _tmp) = coordinator();
        coord.thumbnail_inflight.insert(("hashe".to_string(), 0));
        coord.state.screen = Screen::Library;
        assert_eq!(
            coord.artwork_state_for_torrent("hashe", 0),
            ArtworkState::Pending
        );
        coord.state.screen = Screen::History;
        assert_eq!(
            coord.artwork_state_for_torrent("hashe", 0),
            ArtworkState::Pending,
            "moving screens keeps the in-flight artwork pending"
        );
    }

    #[test]
    fn ready_event_for_a_local_file() {
        let (mut coord, _tmp) = coordinator();
        let local = std::path::PathBuf::from("/tmp/other.mkv");
        let out = thumbnails::local_thumbnail_path(&coord.thumbnail_dir, &local);
        std::fs::create_dir_all(out.parent().unwrap()).unwrap();
        std::fs::write(&out, b"png").unwrap();
        coord.local_thumbnail_inflight.insert(local.clone());
        coord.apply_event(AppEvent::ThumbnailReady {
            torrent_id: None,
            file_index: None,
            local_path: Some(local.clone()),
        });
        assert_eq!(
            coord.artwork_state_for_local(&local),
            ArtworkState::Ready(out)
        );
    }
}

#[cfg(test)]
mod plugin_busy_tests {
    use super::*;

    fn coordinator() -> (AppCoordinator, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        (coord, tmp)
    }

    #[test]
    fn refresh_and_update_check_busy_flags_are_independent() {
        let (mut coord, _tmp) = coordinator();
        coord.state.search.plugins_refreshing = true;
        coord.state.search.plugins_checking_updates = true;

        coord.apply_event(AppEvent::SearchPluginsChanged {
            ok: true,
            message: String::new(),
            op: PluginOp::Refresh,
        });
        assert!(!coord.state.search.plugins_refreshing);
        assert!(
            coord.state.search.plugins_checking_updates,
            "a refresh completion must not clear the update check"
        );

        coord.state.search.plugins_refreshing = true;
        coord.apply_event(AppEvent::SearchPluginsChanged {
            ok: false,
            message: "network down".to_string(),
            op: PluginOp::CheckUpdates,
        });
        assert!(coord.state.search.plugins_refreshing);
        assert!(
            !coord.state.search.plugins_checking_updates,
            "a failed check still clears only its own flag"
        );
    }

    #[test]
    fn management_and_background_completions_never_clear_manual_flags() {
        let (mut coord, _tmp) = coordinator();
        coord.state.search.plugins_refreshing = true;
        coord.state.search.plugins_checking_updates = true;
        for op in [PluginOp::Management, PluginOp::Background] {
            coord.apply_event(AppEvent::SearchPluginsChanged {
                ok: true,
                message: String::new(),
                op,
            });
            assert!(coord.state.search.plugins_refreshing);
            assert!(coord.state.search.plugins_checking_updates);
        }
    }

    #[test]
    fn dispatch_sets_the_matching_busy_flag_synchronously() {
        let (mut coord, _tmp) = coordinator();
        coord.execute(Command::SearchRefreshPlugins);
        assert!(coord.state.search.plugins_refreshing);
        assert!(!coord.state.search.plugins_checking_updates);

        let (mut coord, _tmp) = coordinator();
        coord.execute(Command::SearchCheckPluginUpdates);
        assert!(coord.state.search.plugins_checking_updates);
        assert!(!coord.state.search.plugins_refreshing);
    }
}

#[cfg(test)]
mod backup_busy_tests {
    use super::*;

    fn coordinator() -> (AppCoordinator, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        (coord, tmp)
    }

    #[test]
    fn backup_and_restore_flags_are_separate_and_clear_on_result() {
        let (mut coord, _tmp) = coordinator();
        coord.state.backup_creating = true;
        coord.state.backup_restoring = true;

        coord.apply_event(AppEvent::BackupCreated {
            ok: false,
            message: "Backup failed: disk full".to_string(),
        });
        assert!(!coord.state.backup_creating);
        assert!(
            coord.state.backup_restoring,
            "a backup failure must not clear the restore flag"
        );
        assert!(
            coord
                .state()
                .notification
                .as_ref()
                .is_some_and(|n| n.is_error),
            "failure is reported to the user"
        );

        coord.apply_event(AppEvent::BackupRestored {
            ok: true,
            message: "Restored".to_string(),
        });
        assert!(!coord.state.backup_restoring);
    }

    #[test]
    fn dispatch_sets_the_matching_backup_flag() {
        let (mut coord, tmp) = coordinator();
        let path = tmp.path().join("b.swarmiobackup");
        coord.execute(Command::BackupCreate {
            path: path.to_string_lossy().to_string(),
        });
        assert!(coord.state.backup_creating);
        assert!(!coord.state.backup_restoring);

        let (mut coord, _tmp) = coordinator();
        coord.execute(Command::BackupRestore {
            path: path.to_string_lossy().to_string(),
        });
        assert!(coord.state.backup_restoring);
        assert!(!coord.state.backup_creating);
    }
}

#[cfg(test)]
mod metadata_busy_tests {
    use super::*;
    use crate::media::MediaFile;
    use crate::media::inspect::Inspection;
    use crate::media::kinds::MediaRules;
    use crate::media::model::MediaItem;

    fn coordinator_with_item() -> (AppCoordinator, tempfile::TempDir, String) {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let hash = "f".repeat(40);
        let inspection = Inspection::from_files(
            &hash,
            "Lookup.Movie.2024",
            &[MediaFile::new(0, "Lookup.Movie.2024.mkv", 2_000)],
            &MediaRules::default(),
        );
        let item = MediaItem::from_inspection(&inspection, &hash).remove(0);
        coord.state.media_items.push(item);
        let id = coord.state.media_items[0].id.clone();
        (coord, tmp, id)
    }

    #[test]
    fn media_details_exit_retains_content_until_deadline_and_reopen_cancels_it() {
        let (mut coord, _tmp, id) = coordinator_with_item();
        coord.open_media_details(&id);
        assert!(coord.media_details_open());
        assert!(!coord.media_details_closing());

        coord.begin_close_media_details();
        assert!(coord.media_details_closing());
        assert!(
            coord.media_details_open(),
            "content stays available while the exit animation runs"
        );

        coord.open_media_details(&id);
        assert!(!coord.media_details_closing());

        coord.begin_close_media_details();
        std::thread::sleep(std::time::Duration::from_millis(200));
        coord.process_events();
        assert!(!coord.media_details_open());
        assert!(!coord.media_details_closing());
    }

    #[test]
    fn generated_thumbnail_becomes_a_poster_when_none_exists() {
        use crate::core::state::{DownloadStats, TorrentStatus, TorrentView};

        let (mut coord, _tmp, id) = coordinator_with_item();
        let hash = "f".repeat(40);
        coord.state.upsert_torrent(TorrentView {
            id: hash.clone(),
            info_hash: hash.clone(),
            name: "Lookup.Movie.2024".to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{hash}"),
            source_engine: None,
            download_dir: std::path::PathBuf::from("/tmp"),
            status: TorrentStatus::Completed,
            priority: 0,
            files: Vec::new(),
            selected_file: Some(0),
            stats: DownloadStats::default(),
            error: None,
            added_at: 0,
            updated_at: 0,
        });
        let poster =
            crate::library::thumbnails::torrent_thumbnail_path(&coord.thumbnail_dir, &hash, 0);
        std::fs::create_dir_all(poster.parent().unwrap()).unwrap();
        std::fs::write(&poster, b"png").unwrap();
        coord.apply_event(AppEvent::ThumbnailReady {
            torrent_id: Some(hash.clone()),
            file_index: Some(0),
            local_path: None,
        });
        let item = coord
            .state
            .media_items
            .iter()
            .find(|item| item.id == id)
            .unwrap();
        assert_eq!(
            item.poster_path.as_deref(),
            poster.to_str(),
            "a video frame fills the empty poster slot"
        );
    }

    #[test]
    fn media_details_metadata_pending_clears_when_provider_returns_nothing() {
        let (mut coord, _tmp, id) = coordinator_with_item();
        assert!(!coord.metadata_enrichment_in_flight(&id));
        coord.mark_metadata_inflight_for_test(&"f".repeat(40));
        assert!(coord.metadata_enrichment_in_flight(&id));

        coord.apply_event(AppEvent::ExternalMetadataFinished {
            info_hash: "f".repeat(40),
            outcome: Box::new(Ok(None)),
        });
        assert!(
            !coord.metadata_enrichment_in_flight(&id),
            "a provider that matches nothing must not leave a permanent spinner"
        );
    }

    #[test]
    fn media_details_metadata_pending_clears_on_provider_failure() {
        let (mut coord, _tmp, id) = coordinator_with_item();
        coord.mark_metadata_inflight_for_test(&"f".repeat(40));
        assert!(coord.metadata_enrichment_in_flight(&id));
        coord.apply_event(AppEvent::ExternalMetadataFinished {
            info_hash: "f".repeat(40),
            outcome: Box::new(Err("network timeout".to_string())),
        });
        assert!(!coord.metadata_enrichment_in_flight(&id));
    }
}

#[cfg(test)]
mod restoring_torrent_tests {
    use super::*;

    #[test]
    fn failed_reattach_clears_the_restoring_marker() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let hash = "a".repeat(40);
        coord
            .state
            .restoring_torrents
            .insert("req-restore".to_string(), hash.clone());
        coord.pending.insert(
            "req-restore".to_string(),
            PendingRequest {
                provisional_id: hash.clone(),
                restore: None,
                source_engine: None,
                autoplay: None,
            },
        );
        coord.pending_restores.insert(
            "req-restore".to_string(),
            PendingRestore {
                info_hash: hash.clone(),
                file_index: 0,
                autoplay: true,
                start_position: None,
            },
        );
        coord.apply_event(AppEvent::TorrentResolveFailed {
            request_id: "req-restore".to_string(),
            reference: "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
            error: "no peers".to_string(),
        });
        assert!(coord.state.restoring_torrents.is_empty());
        assert!(
            coord.pending_restores.is_empty(),
            "a failed restore must not leave its library re-download armed"
        );
    }

    #[test]
    fn failed_restore_only_clears_its_own_pending_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let old_hash = "1".repeat(40);
        let new_hash = "2".repeat(40);
        coord.pending.insert(
            "req-new".to_string(),
            PendingRequest {
                provisional_id: "new".to_string(),
                restore: None,
                source_engine: None,
                autoplay: None,
            },
        );
        for (request_id, info_hash) in [
            ("req-old", old_hash.as_str()),
            ("req-new", new_hash.as_str()),
        ] {
            coord.pending_restores.insert(
                request_id.to_string(),
                PendingRestore {
                    info_hash: info_hash.to_string(),
                    file_index: 0,
                    autoplay: true,
                    start_position: None,
                },
            );
        }
        coord.apply_event(AppEvent::TorrentResolveFailed {
            request_id: "req-new".to_string(),
            reference: format!("magnet:?xt=urn:btih:{new_hash}"),
            error: "timed out".to_string(),
        });
        assert!(
            coord.pending_restores.contains_key("req-old"),
            "a newer failed request must not clear an older restore"
        );
        assert!(!coord.pending_restores.contains_key("req-new"));
    }

    #[test]
    fn complete_pending_restore_consumes_only_its_request_id() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let hash = "3".repeat(40);
        coord.pending_restores.insert(
            "req-old".to_string(),
            PendingRestore {
                info_hash: hash.clone(),
                file_index: 0,
                autoplay: true,
                start_position: None,
            },
        );
        coord.complete_pending_restore("torrent-id", &hash, "req-new");
        assert!(
            coord.pending_restores.contains_key("req-old"),
            "another request must not consume a pending restore"
        );
    }

    #[test]
    fn cancelling_a_pending_restore_clears_the_restoring_marker() {
        use crate::core::state::{DownloadStats, TorrentView};
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let hash = "d".repeat(40);
        coord.state.torrents.push(TorrentView {
            id: hash.clone(),
            info_hash: hash.clone(),
            name: "Saved.mkv".to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{hash}"),
            source_engine: None,
            download_dir: tmp.path().join("downloads"),
            status: TorrentStatus::Paused,
            priority: 0,
            files: Vec::new(),
            selected_file: None,
            stats: DownloadStats::default(),
            error: None,
            added_at: 0,
            updated_at: 0,
        });
        coord
            .state
            .restoring_torrents
            .insert("req-cancel".to_string(), hash.clone());
        coord.pending.insert(
            "req-cancel".to_string(),
            PendingRequest {
                provisional_id: hash.clone(),
                restore: None,
                source_engine: None,
                autoplay: None,
            },
        );
        coord.pending_restores.insert(
            "req-cancel".to_string(),
            PendingRestore {
                info_hash: hash.clone(),
                file_index: 0,
                autoplay: true,
                start_position: None,
            },
        );
        coord.execute(Command::RemoveTorrent {
            torrent_id: hash.clone(),
            delete_files: false,
        });
        assert!(
            coord.state.restoring_torrents.is_empty(),
            "cancelling a pending restore must not leave its marker behind"
        );
        assert!(
            coord.pending_restores.is_empty(),
            "cancelling a pending restore must clear its library re-download"
        );
    }

    #[test]
    fn restore_marker_is_independent_of_the_persisted_status() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        let hash = "b".repeat(40);
        coord
            .state
            .restoring_torrents
            .insert("req-independent".to_string(), hash.clone());
        assert!(coord.state.restoring_torrents.values().any(|v| v == &hash));
        // No TorrentView exists yet for this saved torrent: the marker is its
        // own set so nothing about the persisted status has been touched.
        assert!(coord.state.torrents.is_empty());
    }
}

#[cfg(test)]
mod plugin_progress_isolation_tests {
    use super::*;
    use crate::core::state::PluginProgress;

    #[test]
    fn plugin_refresh_completion_does_not_clear_install_progress() {
        let tmp = tempfile::tempdir().unwrap();
        let mut coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        coord.state.search.plugin_progress = Some(PluginProgress {
            label: "Installing plugins".to_string(),
            done: 1,
            total: 3,
            current: "demo".to_string(),
        });
        coord.state.search.plugins_refreshing = true;
        coord.apply_event(AppEvent::SearchPluginsChanged {
            ok: true,
            message: String::new(),
            op: PluginOp::Refresh,
        });
        assert!(!coord.state.search.plugins_refreshing);
        assert!(
            coord.state.search.plugin_progress.is_some(),
            "a refresh finishing must not clear an in-flight install's progress"
        );

        coord.apply_event(AppEvent::SearchPluginsChanged {
            ok: true,
            message: String::new(),
            op: PluginOp::Management,
        });
        assert!(coord.state.search.plugin_progress.is_none());
    }
}

#[cfg(test)]
mod worker_panic_tests {
    use super::*;

    fn coordinator() -> (AppCoordinator, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let coord =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        (coord, tmp)
    }

    fn wait_for(mut condition: impl FnMut() -> bool, what: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if condition() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("timed out waiting for {what}");
    }

    #[test]
    fn plugin_worker_panic_releases_only_its_own_busy_flag() {
        let (mut coord, _tmp) = coordinator();
        coord.state.search.plugins_refreshing = true;
        coord.state.search.plugins_checking_updates = true;
        coord.spawn_search_plugin_refresh_notifying_inner(PluginOp::Refresh, true);
        wait_for(
            || {
                coord.process_events();
                !coord.state.search.plugins_refreshing
            },
            "plugin refresh panic cleanup",
        );
        assert!(
            coord.state.search.plugins_checking_updates,
            "a panic in refresh must not clear the update-check flag"
        );
        let notice = coord
            .state
            .notification
            .clone()
            .expect("panic failure notice");
        assert!(notice.is_error, "{notice:?}");
        assert!(notice.message.contains("failed unexpectedly"), "{notice:?}");
    }

    #[test]
    fn backup_and_restore_worker_panics_release_only_their_own_flag() {
        let (mut coord, tmp) = coordinator();
        coord.state.backup_creating = true;
        coord.state.backup_restoring = true;
        coord.spawn_library_backup_inner(tmp.path().join("b.swarmiobackup"), true);
        wait_for(
            || {
                coord.process_events();
                !coord.state.backup_creating
            },
            "backup panic cleanup",
        );
        assert!(coord.state.backup_restoring);
        assert!(
            coord
                .state
                .notification
                .as_ref()
                .is_some_and(|n| n.is_error),
            "backup panic is reported"
        );

        coord.state.backup_creating = true;
        coord.spawn_library_restore_inner(tmp.path().join("b.swarmiobackup"), true);
        wait_for(
            || {
                coord.process_events();
                !coord.state.backup_restoring
            },
            "restore panic cleanup",
        );
        assert!(
            coord.state.backup_creating,
            "a restore panic must not clear the backup flag"
        );
    }

    #[test]
    fn unwinding_async_worker_reports_failure_and_clears_relied_state() {
        use crate::core::events::FailureEventGuard;
        let (mut coord, _tmp) = coordinator();
        let hash = "e".repeat(40);
        coord.external_inflight.insert(hash.clone());
        coord.external_active = true;
        let tx = coord.event_tx.clone();
        let failure_hash = hash.clone();
        std::thread::spawn(move || {
            let mut guard =
                FailureEventGuard::new(tx, move || AppEvent::ExternalMetadataFinished {
                    info_hash: failure_hash,
                    outcome: Box::new(Err("controlled worker failure".to_string())),
                });
            if true {
                panic!("injected async worker panic");
            }
            #[allow(unreachable_code)]
            guard.disarm();
        });
        wait_for(
            || {
                coord.process_events();
                !coord.external_inflight.contains(&hash)
            },
            "async worker failure cleanup",
        );
        assert!(!coord.external_active);
    }
}
