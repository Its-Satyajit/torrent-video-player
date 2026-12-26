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
    /// Re-add a library item from the source reference stored on it, then
    /// download that item's file again.
    RestoreMediaSource {
        item_id: String,
    },
    SelectFile {
        torrent_id: String,
        file_index: usize,
    },
    ToggleFileSelection {
        torrent_id: String,
        file_index: usize,
    },
    /// Select or deselect an explicit set of files, used by per-folder toggles.
    SetFileSelection {
        torrent_id: String,
        file_indices: Vec<usize>,
        selected: bool,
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
    /// Leave the player the way Back does: pause and keep the stream, restore
    /// download limits and return to the screen the player was opened from.
    LeavePlayer,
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
    /// Install one or more plugins from URLs (after trust confirmation).
    SearchInstallPluginsFromUrls {
        urls: Vec<String>,
    },
    SearchInstallPluginFromFile {
        path: PathBuf,
    },
    SearchRemovePlugin {
        engine: String,
    },
    /// Remove several installed plugins at once.
    SearchRemovePlugins {
        engines: Vec<String>,
    },
    SearchSetPluginEnabled {
        engine: String,
        enabled: bool,
    },
    /// Enable or disable several installed plugins at once.
    SearchSetPluginsEnabled {
        engines: Vec<String>,
        enabled: bool,
    },
    SearchRefreshPlugins,
    /// Re-detect the Python runtime after it was installed or updated.
    SearchRecheckRuntime,
    /// Re-fetch one installed plugin from its saved source URL.
    SearchUpdatePlugin {
        engine: String,
    },
    /// Check every URL-installed plugin for updates and install changes.
    SearchCheckPluginUpdates,
    // --- Discover media organization ----------------------------------------
    SearchSetContentCategory {
        category: String,
    },
    SearchSetSort {
        sort: String,
    },
    SearchSetMinSeeders {
        min_seeders: i64,
    },
    SearchSetSizeFilter {
        filter: String,
    },
    SearchSetAudioLanguage {
        language: String,
    },
    SearchSetShowAll {
        show_all: bool,
    },
    /// Queue an on-demand inspection for a deferred/unavailable result.
    SearchInspectResult {
        link: String,
        engine: String,
    },
    /// Forget an engine's reliability score (all categories).
    SearchResetReliability {
        engine: String,
    },
    /// Run the predefined video-category test queries against one plugin.
    SearchTestPlugin {
        engine: String,
    },
    /// Reveal the next page of search results in the Discover grid.
    SearchShowMoreResults,
    SearchCloseDetails,
    /// Write a `.swarmiobackup` of the library, plugins and torrent state.
    BackupCreate {
        path: String,
    },
    /// Restore a `.swarmiobackup`; the app must restart to load it.
    BackupRestore {
        path: String,
    },
    // --- Media library items (classification, subtitles, artwork) ------------
    MediaSetCategory {
        item_id: String,
        category: String,
    },
    MediaSetPoster {
        item_id: String,
        artwork_id: String,
    },
    /// Download an image from a URL and use it as the item's poster.
    MediaSetPosterFromUrl {
        item_id: String,
        url: String,
    },
    MediaResetPoster {
        item_id: String,
    },
    MediaRefreshArtwork {
        item_id: String,
    },
    MediaSetPreferredSubtitle {
        item_id: String,
        subtitle_id: Option<String>,
    },
    MediaReassignSubtitle {
        item_id: String,
        subtitle_id: String,
        assigned: bool,
    },
    MediaDeleteItem {
        item_id: String,
    },
    // --- Playback history ---------------------------------------------------
    RemoveHistoryEntry {
        id: i64,
    },
    ClearHistory,
    /// Remove all media items, history and torrent entries from Home and
    /// Library while keeping downloaded files on disk.
    ClearLibrary,
    // --- Subtitles in the player --------------------------------------------
    /// Fetch (when needed) and select an external subtitle asset.
    PlaySubtitleAsset {
        torrent_id: String,
        subtitle_id: String,
    },
    SetSubtitleDelay {
        seconds: f64,
    },
    AdjustSubtitleDelay {
        delta: f64,
    },
    SetSubtitleFontSize {
        size: f64,
    },
    CheckForUpdates,
    Shutdown,
}
