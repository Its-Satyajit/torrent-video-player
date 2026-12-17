use crate::core::commands::Command;
use crate::core::errors::{AppError, Result};
use crate::core::events::AppEvent;
use crate::core::state::{
    AppSettings, AppState, DownloadStats, HistoryEntry, PlaybackStatus, Screen, TorrentFileEntry,
    TorrentStatus, TorrentView, default_download_dir, now_unix,
};
use crate::library::{LibraryManager, models::LibraryEntry, thumbnails};
use crate::persistence::Database;
use crate::playback::PlayerController;
use crate::torrent::manager::TorrentManager;
use crate::torrent::metadata::parse_torrent_input;
use crate::torrent::session::{AddTorrentParams, SessionConfig};
use librqbit::limits::LimitsConfig;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
    pub torrent_state_dir: PathBuf,
    pub default_download_dir: PathBuf,
}

impl AppPaths {
    pub fn app_default() -> Self {
        let data_dir = dirs::data_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("torrent-video-player");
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

pub struct AppCoordinator {
    state: AppState,
    manager: TorrentManager,
    library: LibraryManager,
    player: PlayerController,
    event_tx: Sender<AppEvent>,
    event_rx: Receiver<AppEvent>,
    pending: HashMap<String, PendingRequest>,
    cancelled_requests: HashSet<String>,
    next_request_id: u64,
    last_stats_poll: Instant,
    last_position_save: Instant,
    playback_identity: Option<PlaybackIdentity>,
    pending_play_position: Option<f64>,
    last_saved_error: Option<String>,
    shutdown_done: bool,
    test_initial_peers: Option<Vec<std::net::SocketAddr>>,
    thumbnail_dir: PathBuf,
    thumbnail_attempts: HashSet<(String, usize)>,
    local_thumbnail_attempts: HashSet<PathBuf>,
    pending_startup_restore: Option<HistoryEntry>,
}

impl AppCoordinator {
    pub fn new(paths: AppPaths) -> Result<Self> {
        let thumbnail_dir = paths.data_dir.join("thumbnails");
        let mut startup_error: Option<String> = None;
        let db = match Database::open(&paths.database_path) {
            Ok(db) => Some(Arc::new(db)),
            Err(e) => {
                startup_error = Some(format!(
                    "database unavailable ({}), running without persistence",
                    e
                ));
                None
            }
        };
        let library = LibraryManager::new(db.clone());
        let mut settings = library.load_settings();
        if settings.download_dir.as_os_str().is_empty() {
            settings.download_dir = paths.default_download_dir.clone();
        }
        let session_config = SessionConfig::app(
            settings.download_dir.clone(),
            Some(paths.torrent_state_dir.clone()),
        );
        let manager = TorrentManager::new(session_config)
            .map_err(|e| AppError::Torrent(format!("failed to start torrent engine: {e}")))?;

        let (event_tx, event_rx) = mpsc::channel();
        let player = PlayerController::new();
        let mut state = AppState::new(settings);
        state.history = library.history(100);
        if let Some(err) = startup_error {
            state.error(err);
        }

        let mut coordinator = Self {
            state,
            manager,
            library,
            player,
            event_tx,
            event_rx,
            pending: HashMap::new(),
            cancelled_requests: HashSet::new(),
            next_request_id: 1,
            last_stats_poll: Instant::now() - Duration::from_secs(10),
            last_position_save: Instant::now() - Duration::from_secs(10),
            playback_identity: None,
            pending_play_position: None,
            last_saved_error: None,
            shutdown_done: false,
            test_initial_peers: None,
            thumbnail_dir,
            thumbnail_attempts: HashSet::new(),
            local_thumbnail_attempts: HashSet::new(),
            pending_startup_restore: None,
        };
        coordinator.restore_saved_torrents();
        Ok(coordinator)
    }

    /// Build a coordinator suitable for tests with a local-only torrent session.
    pub fn new_local_test(data_dir: PathBuf, download_dir: PathBuf) -> Result<Self> {
        let paths = AppPaths::custom(data_dir, download_dir.clone());
        let thumbnail_dir = paths.data_dir.join("thumbnails");
        let db = Database::open(&paths.database_path).ok().map(Arc::new);
        let library = LibraryManager::new(db);
        let settings = library.load_settings();
        let session_config =
            SessionConfig::local_test(download_dir, Some(([127, 0, 0, 1], 0).into()));
        let manager = TorrentManager::new(session_config)?;
        let (event_tx, event_rx) = mpsc::channel();
        let player = PlayerController::new();
        let mut state = AppState::new(settings);
        state.history = library.history(100);
        let mut coordinator = Self {
            state,
            manager,
            library,
            player,
            event_tx,
            event_rx,
            pending: HashMap::new(),
            cancelled_requests: HashSet::new(),
            next_request_id: 1,
            last_stats_poll: Instant::now() - Duration::from_secs(10),
            last_position_save: Instant::now() - Duration::from_secs(10),
            playback_identity: None,
            pending_play_position: None,
            last_saved_error: None,
            shutdown_done: false,
            test_initial_peers: None,
            thumbnail_dir,
            thumbnail_attempts: HashSet::new(),
            local_thumbnail_attempts: HashSet::new(),
            pending_startup_restore: None,
        };
        coordinator.restore_saved_torrents();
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

    pub fn thumbnail_for_torrent(&self, info_hash: &str, file_index: usize) -> Option<PathBuf> {
        let path = thumbnails::torrent_thumbnail_path(&self.thumbnail_dir, info_hash, file_index);
        path.exists().then_some(path)
    }

    pub fn thumbnail_for_local(&self, source: &Path) -> Option<PathBuf> {
        let path = thumbnails::local_thumbnail_path(&self.thumbnail_dir, source);
        path.exists().then_some(path)
    }

    fn maybe_spawn_local_thumbnail(&mut self, path: &Path) {
        let output = thumbnails::local_thumbnail_path(&self.thumbnail_dir, path);
        if output.exists() || !path.is_file() {
            return;
        }
        if !self.local_thumbnail_attempts.insert(path.to_path_buf()) {
            return;
        }
        self.spawn_thumbnail(path.to_path_buf(), output, None);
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
        if !self.thumbnail_attempts.insert((info_hash, file_index)) {
            return;
        }
        self.spawn_thumbnail(source, output, Some((torrent_id.to_string(), file_index)));
    }

    fn spawn_thumbnail(&self, source: PathBuf, output: PathBuf, torrent: Option<(String, usize)>) {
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
                    });
                }
                Err(e) => tracing::debug!("thumbnail skipped: {e}"),
            },
        );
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
        self.state.screen = screen;
    }

    pub fn select_torrent(&mut self, id: String) {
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

    pub fn state_mut(&mut self) -> &mut AppState {
        &mut self.state
    }

    pub fn set_screen(&mut self, screen: Screen) {
        self.state.screen = screen;
    }

    fn restore_saved_torrents(&mut self) {
        let saved = self.library.saved_torrents();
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
            self.state.upsert_torrent(view);

            let input = match parse_torrent_input(&item.source_reference) {
                Ok(input) => input,
                Err(e) => {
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
                    restore: Some(RestoreTarget {
                        selected_file,
                        selected_files: selected_files.clone(),
                        saved_status,
                        added_at: item.added_at,
                        priority: item.priority,
                        resume: false,
                    }),
                },
            );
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
        let input = match parse_torrent_input(&reference) {
            Ok(input) => input,
            Err(e) => {
                self.state.error(e.to_string());
                return;
            }
        };
        let download_dir = download_dir.unwrap_or_else(|| self.state.settings.download_dir.clone());
        if let Err(e) = std::fs::create_dir_all(&download_dir) {
            self.state.error(format!(
                "cannot create download directory {}: {e}",
                download_dir.display()
            ));
            return;
        }
        let request_id = self.alloc_request_id();
        let provisional = TorrentView {
            id: request_id.clone(),
            info_hash: String::new(),
            name: "Resolving metadata...".into(),
            source_reference: reference.clone(),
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
        self.state.notification = None;

        self.pending.insert(
            request_id.clone(),
            PendingRequest {
                provisional_id: request_id.clone(),
                restore: None,
            },
        );
        let params = self.add_params();
        self.manager.spawn_resolve(
            request_id,
            input,
            reference,
            download_dir,
            params,
            self.event_tx.clone(),
        );
    }

    pub fn execute(&mut self, command: Command) {
        match command {
            Command::OpenLocalFile { path } => self.open_local(path, 0.0),
            Command::AddTorrent {
                reference,
                download_dir,
            } => self.submit_torrent(reference, download_dir),
            Command::SelectFile {
                torrent_id,
                file_index,
            } => self.select_file(&torrent_id, file_index),
            Command::ToggleFileSelection {
                torrent_id,
                file_index,
            } => self.toggle_file_selection(&torrent_id, file_index),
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
                if let Err(e) = self.player.toggle() {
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
            Command::StopPlayback => {
                self.save_playback_position(true);
                if let Err(e) = self.player.stop() {
                    self.state.error(e.to_string());
                }
                self.playback_identity = None;
                self.sync_player_state();
                self.state.screen = Screen::Home;
            }
            Command::SaveSettings { settings } => self.save_settings(settings),
            Command::Shutdown => self.shutdown(),
        }
    }

    fn sync_player_state(&mut self) {
        self.state.player = self.player.state().clone();
    }

    fn open_local(&mut self, path: PathBuf, position: f64) {
        self.pending_startup_restore = None;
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
                self.state.screen = Screen::Player;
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
        selected.sort_unstable();
        selected.dedup();
        if let Err(e) = self.manager.select_files(torrent_id, &selected) {
            self.state.error(e.to_string());
            return;
        }
        let mut primary = view.selected_file;
        if !was_selected {
            primary = Some(file_index);
        } else if primary == Some(file_index) {
            primary = selected.first().copied();
        }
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
            self.retry_torrent(torrent_id);
            return;
        }
        if let Some(view) = self.state.torrent_mut(torrent_id) {
            view.status = TorrentStatus::Queued;
            view.error = None;
            view.updated_at = now_unix();
        }
        self.persist_torrent(torrent_id);
        self.enforce_queue();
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
            self.cancelled_requests.insert(request_id);
            if self.state.selected_torrent.as_deref() == Some(torrent_id) {
                self.state.selected_torrent = None;
            }
            self.state.torrents.retain(|t| t.id != torrent_id);
            if !view.info_hash.is_empty()
                && let Err(e) = self.library.remove_torrent(&view.info_hash)
            {
                self.state.error(format!("Failed to update library: {e}"));
            }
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
                restore: Some(RestoreTarget {
                    selected_file: view.selected_file,
                    selected_files: view.selected_file_indices(),
                    saved_status: TorrentStatus::Queued,
                    added_at: view.added_at,
                    priority: view.priority,
                    resume: true,
                }),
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
        let info_hash = view.info_hash.clone();
        if let Err(e) = self.library.set_torrent_priority(&info_hash, priority) {
            self.state.error(format!("Failed to save priority: {e}"));
        }
        self.enforce_queue();
    }

    fn play_torrent(&mut self, torrent_id: &str, file_index: usize, start_position: Option<f64>) {
        self.pending_startup_restore = None;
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
        let label = format!("{} — {}", view.name, file.relative_path);
        self.pending_play_position = start_position;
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
        if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index) {
            let status = self.state.torrent(torrent_id).map(|t| t.status);
            let streamable =
                self.manager.handle(torrent_id).is_some() && status != Some(TorrentStatus::Failed);
            if streamable {
                self.play_torrent(torrent_id, file_index, Some(entry.position));
                return;
            }
            let fallback_allowed = matches!(
                status,
                None | Some(TorrentStatus::Completed) | Some(TorrentStatus::Failed)
            );
            if fallback_allowed && self.open_history_fallback(entry) {
                return;
            }
            self.play_torrent(torrent_id, file_index, Some(entry.position));
        } else if let Some(path) = &entry.source_path {
            self.open_local(PathBuf::from(path), entry.position);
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
        self.open_local(path, entry.position);
        true
    }

    /// Restore the most recent playback after startup, honoring playback
    /// settings. Local files open immediately; torrent entries wait until their
    /// metadata/handle is ready and are retried from `process_events`.
    pub fn restore_last_playback_on_start(&mut self) -> bool {
        if !self.player.has_backend() || !self.state.settings.restore_playback_position {
            return false;
        }
        let Some(entry) = self.state.history.first().cloned() else {
            return false;
        };
        self.try_start_playback_restore(entry)
    }

    fn try_start_playback_restore(&mut self, entry: HistoryEntry) -> bool {
        if let (Some(torrent_id), Some(file_index)) = (entry.torrent_id.clone(), entry.file_index) {
            let status = self.state.torrent(&torrent_id).map(|t| t.status);
            if status == Some(TorrentStatus::Failed) {
                return self.open_history_fallback(&entry);
            }
            let ready = self.manager.handle(&torrent_id).is_some()
                && self
                    .state
                    .torrent(&torrent_id)
                    .map(|t| t.files.iter().any(|f| f.file_index == file_index))
                    .unwrap_or(false);
            if ready {
                self.pending_startup_restore = None;
                self.play_torrent(&torrent_id, file_index, Some(entry.position));
                return true;
            }
            self.pending_startup_restore = Some(entry);
            return false;
        }
        if let Some(path) = &entry.source_path {
            let path = PathBuf::from(path);
            if path.is_file() {
                self.open_local(path, entry.position);
                return true;
            }
        }
        false
    }

    fn save_settings(&mut self, settings: AppSettings) {
        let mut settings = settings;
        settings.volume = settings.volume.clamp(0.0, 100.0);
        settings.max_concurrent_downloads = settings.max_concurrent_downloads.max(1);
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
        self.state.settings = settings;
        self.sync_player_state();
        self.state.notify("Settings saved");
        self.enforce_queue();
    }

    fn persist_volume(&mut self) {
        let volume = self.player.state().volume;
        self.state.settings.volume = volume;
        if let Err(e) = self.library.save_settings(&self.state.settings)
            && self.last_saved_error.as_deref() != Some(&e.to_string())
        {
            self.last_saved_error = Some(e.to_string());
            self.state.error(format!("Failed to save volume: {e}"));
        }
    }

    fn persist_torrent(&mut self, torrent_id: &str) {
        let Some(view) = self.state.torrent(torrent_id).cloned() else {
            return;
        };
        let result = if self
            .library
            .saved_torrents()
            .iter()
            .any(|s| s.info_hash == view.info_hash)
        {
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
        let mut queued: Vec<(String, i64, i64)> = self
            .state
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Queued)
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
                    self.persist_torrent(&id);
                    budget = budget.saturating_sub(1);
                }
                Err(e) => {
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

    /// Drain backend events, poll engine stats, and manage the download queue.
    /// Returns true when UI-visible state may have changed.
    pub fn process_events(&mut self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.event_rx.try_recv() {
            changed = true;
            self.apply_event(event);
        }
        if self.player.process_events() {
            self.sync_player_state();
            changed = true;
        }
        if self.last_stats_poll.elapsed() >= Duration::from_millis(400) {
            self.last_stats_poll = Instant::now();
            if self.poll_torrent_stats() {
                changed = true;
            }
        }
        if let Some(entry) = self.pending_startup_restore.clone() {
            if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index) {
                let status = self.state.torrent(torrent_id).map(|t| t.status);
                if status == Some(TorrentStatus::Failed) {
                    self.pending_startup_restore = None;
                    if self.open_history_fallback(&entry) {
                        changed = true;
                    }
                } else {
                    let ready = self.manager.handle(torrent_id).is_some()
                        && self
                            .state
                            .torrent(torrent_id)
                            .map(|t| t.files.iter().any(|f| f.file_index == file_index))
                            .unwrap_or(false);
                    if ready {
                        self.pending_startup_restore = None;
                        self.play_torrent(torrent_id, file_index, Some(entry.position));
                        changed = true;
                    }
                }
            } else {
                self.pending_startup_restore = None;
            }
        }
        self.save_playback_position(false);
        changed
    }

    fn apply_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::TorrentResolveStarted {
                request_id: _,
                reference: _,
                download_dir: _,
            } => {}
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
                let Some(pending) = self.pending.remove(&request_id) else {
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
                if let Some(sel) = saved_primary
                    && !selected_files.contains(&sel)
                {
                    selected_files.push(sel);
                }
                selected_files.sort_unstable();
                selected_files.dedup();
                let selected = saved_primary.or_else(|| selected_files.first().copied());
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
                } else {
                    TorrentStatus::AwaitingSelection
                };
                let provisional_id = pending.provisional_id.clone();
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
                self.state.upsert_torrent(view);
                if was_selected || pending.restore.is_some() {
                    self.state.selected_torrent = Some(id.clone());
                }
                if !selected_files.is_empty()
                    && let Err(e) = self.manager.select_files(&id, &selected_files)
                    && let Some(v) = self.state.torrent_mut(&id)
                {
                    v.error = Some(crate::core::errors::redact_sensitive(&format!(
                        "Failed to restore selected files: {e}"
                    )));
                }
                // Inspect actual engine state after selection/verification.
                if let Some((engine_status, stats)) = self.manager.status_and_stats(&id)
                    && let Some(v) = self.state.torrent_mut(&id)
                {
                    v.stats = stats;
                    if pending.restore.is_some()
                        && v.status != TorrentStatus::Queued
                        && engine_status == TorrentStatus::Completed
                    {
                        v.status = TorrentStatus::Completed;
                    }
                }
                self.persist_torrent(&id);
                self.enforce_queue();
            }
            AppEvent::TorrentResolveFailed {
                request_id,
                reference: _,
                error,
            } => {
                self.cancelled_requests.remove(&request_id);
                if let Some(pending) = self.pending.remove(&request_id) {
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
                let restore_pos = self.pending_play_position.take().or_else(|| {
                    if self.state.settings.restore_playback_position {
                        self.library
                            .history_for(&torrent_id, file_index)
                            .map(|h| h.position)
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
                        if let Some(pos) = restore_pos
                            && pos > 0.5
                        {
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
                            id: torrent_id,
                            file_index,
                            title: label,
                        });
                        self.sync_player_state();
                        self.state.screen = Screen::Player;
                    }
                    Err(e) => {
                        self.player.stream_registry().unregister(&token);
                        self.state.error(e.to_string());
                    }
                }
            }
            AppEvent::StreamFailed {
                torrent_id: _,
                file_index: _,
                error,
            } => {
                self.state.player.error = Some(crate::core::errors::redact_sensitive(&error));
                self.state.player.status = PlaybackStatus::Failed;
                self.state.error(format!("Playback failed: {error}"));
            }
            AppEvent::ThumbnailReady {
                torrent_id: _,
                file_index: _,
            } => {}
            AppEvent::Notification { message, is_error } => {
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
            self.persist_torrent(&id);
            self.state.notify(format!("Download completed: {name}"));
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
        // Stop playback before the torrent session so blocked stream reads are
        // cancelled before the runtime/session shuts down.
        self.save_playback_position(true);
        self.player.shutdown();
        self.stop_torrent_session_best_effort();
    }

    fn stop_torrent_session_best_effort(&self) {
        if tokio::runtime::Handle::try_current().is_ok() {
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

impl Drop for AppCoordinator {
    fn drop(&mut self) {
        if !self.shutdown_done {
            // Best-effort orderly shutdown; ignore errors during unwind.
            self.shutdown_done = true;
            self.save_playback_position(true);
            self.player.shutdown();
            self.stop_torrent_session_best_effort();
        }
    }
}
