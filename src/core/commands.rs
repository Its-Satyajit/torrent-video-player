use std::path::PathBuf;

/// User-facing commands. Every UI action maps to one command and is executed
/// through the coordinator / backend modules.
#[derive(Clone, Debug)]
pub enum Command {
    OpenLocalFile {
        path: PathBuf,
    },
    AddTorrent {
        reference: String,
        download_dir: Option<PathBuf>,
    },
    SelectFile {
        torrent_id: String,
        file_index: usize,
    },
    ToggleFileSelection {
        torrent_id: String,
        file_index: usize,
    },
    SelectAllVideos {
        torrent_id: String,
    },
    DeselectAllVideos {
        torrent_id: String,
    },
    StartDownload {
        torrent_id: String,
    },
    PauseDownload {
        torrent_id: String,
    },
    ResumeDownload {
        torrent_id: String,
    },
    RemoveTorrent {
        torrent_id: String,
        delete_files: bool,
    },
    RetryTorrent {
        torrent_id: String,
    },
    SetTorrentPriority {
        torrent_id: String,
        priority: i64,
    },
    PlayTorrent {
        torrent_id: String,
        file_index: usize,
    },
    PlaybackPlay,
    PlaybackPause,
    PlaybackToggle,
    PlaybackSeek {
        position: f64,
    },
    PlaybackSeekBy {
        delta: f64,
    },
    SetVolume {
        volume: f64,
    },
    SetPlaybackSpeed {
        speed: f64,
    },
    SelectAudioTrack {
        track_id: i64,
    },
    SelectSubtitleTrack {
        track_id: Option<i64>,
    },
    AdjustVolume {
        delta: f64,
    },
    ToggleMute,
    StopPlayback,
    SaveSettings {
        settings: crate::core::state::AppSettings,
    },
    // --- qBittorrent search plugins -----------------------------------------
    SearchSetQuery {
        query: String,
    },
    SearchSetCategory {
        category: String,
    },
    /// `None` searches every enabled plugin.
    SearchSetEngine {
        engine: Option<String>,
    },
    SearchRun,
    SearchCancel,
    /// Open a result: magnet results go straight to the torrent engine, other
    /// links go through the plugin's download handler first.
    SearchOpenResult {
        link: String,
        engine: String,
        autoplay: bool,
    },
    SearchInstallPluginFromUrl {
        url: String,
    },
    SearchInstallPluginFromFile {
        path: PathBuf,
    },
    SearchRemovePlugin {
        engine: String,
    },
    SearchSetPluginEnabled {
        engine: String,
        enabled: bool,
    },
    SearchRefreshPlugins,
    Shutdown,
}
