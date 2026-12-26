use crate::coordinator::AppCoordinator;
use crate::core::commands::Command;
use crate::core::state::{AppSettings, Screen, TorrentStatus};
use crate::logging::log;
use crate::ui::player::{PlayerAction, PlayerMenu, UP_NEXT_DELAY, UpNext};
use crate::ui::player_controls::PlayerControlsState;
use crate::ui::widgets::{self, TextInput};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, DragMoveEvent, Entity, ExternalPaths,
    FileDropEvent, FocusHandle, KeyBinding, PathPromptOptions, Render, SharedString, Subscription,
    Task, Window, WindowAppearance, actions, div, prelude::*, px, relative, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Dropped paths grouped by how the app handles them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DroppedPaths {
    pub torrents: Vec<PathBuf>,
    pub videos: Vec<PathBuf>,
    pub unsupported: Vec<PathBuf>,
}

/// Classify external file-drop paths: `.torrent` files are added as torrents,
/// video files open in the player, everything else is reported unsupported.
pub fn classify_dropped_paths(paths: &[PathBuf]) -> DroppedPaths {
    let mut dropped = DroppedPaths::default();
    for path in paths {
        let is_torrent = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("torrent"));
        if is_torrent {
            dropped.torrents.push(path.clone());
        } else if crate::torrent::files::is_video_file(path) {
            dropped.videos.push(path.clone());
        } else {
            dropped.unsupported.push(path.clone());
        }
    }
    dropped
}

actions!(
    swarmio_player,
    [
        TogglePlay,
        SeekBackward,
        SeekForward,
        VolumeUp,
        VolumeDown,
        ToggleFullscreen,
        LeaveFullscreen,
        StopPlayback,
        ToggleDebugOverlay,
        CloseDialog,
        ConfirmAddVideo,
        SearchSubmit,
        FocusDiscoverSearch,
        ActivateControl,
        FocusNextControl,
        FocusPreviousControl,
        ToggleMute,
        ToggleSubtitles,
        NextEpisode,
        PreviousEpisode,
        ToggleShortcuts
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("space", TogglePlay, Some("Player")),
        KeyBinding::new("left", SeekBackward, Some("Player")),
        KeyBinding::new("right", SeekForward, Some("Player")),
        KeyBinding::new("up", VolumeUp, Some("Player")),
        KeyBinding::new("down", VolumeDown, Some("Player")),
        KeyBinding::new("f", ToggleFullscreen, Some("Player")),
        KeyBinding::new("escape", LeaveFullscreen, Some("Player")),
        KeyBinding::new("s", StopPlayback, Some("Player")),
        KeyBinding::new("m", ToggleMute, Some("Player")),
        KeyBinding::new("c", ToggleSubtitles, Some("Player")),
        KeyBinding::new("n", NextEpisode, Some("Player")),
        KeyBinding::new("p", PreviousEpisode, Some("Player")),
        KeyBinding::new("?", ToggleShortcuts, Some("Player")),
        KeyBinding::new("shift-/", ToggleShortcuts, Some("Player")),
        KeyBinding::new("tab", FocusNextControl, Some("App")),
        KeyBinding::new("shift-tab", FocusPreviousControl, Some("App")),
        KeyBinding::new("space", ActivateControl, Some("PlayerControl")),
        KeyBinding::new("enter", ActivateControl, Some("PlayerControl")),
        KeyBinding::new("escape", CloseDialog, None),
        KeyBinding::new("escape", CloseDialog, Some("Dialog")),
        KeyBinding::new("enter", ConfirmAddVideo, Some("Dialog")),
        KeyBinding::new("enter", SearchSubmit, Some("DiscoverSearch")),
        KeyBinding::new("secondary-k", FocusDiscoverSearch, None),
        KeyBinding::new("backspace", widgets::Backspace, Some("TextInput")),
        KeyBinding::new("delete", widgets::Delete, Some("TextInput")),
        KeyBinding::new("left", widgets::Left, Some("TextInput")),
        KeyBinding::new("right", widgets::Right, Some("TextInput")),
        KeyBinding::new("home", widgets::Home, Some("TextInput")),
        KeyBinding::new("end", widgets::End, Some("TextInput")),
        KeyBinding::new("shift-left", widgets::SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", widgets::SelectRight, Some("TextInput")),
        KeyBinding::new("secondary-a", widgets::SelectAll, Some("TextInput")),
        KeyBinding::new("secondary-v", widgets::Paste, Some("TextInput")),
    ]);
    #[cfg(debug_assertions)]
    cx.bind_keys([KeyBinding::new("ctrl-shift-d", ToggleDebugOverlay, None)]);
}

/// A plugin install waiting for the user's explicit trust confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginInstallTarget {
    Urls(Vec<String>),
    File(PathBuf),
}

/// A destructive or hard-to-reverse action awaiting explicit confirmation.
/// The UI renders a modal with the specific consequences and an action-specific
/// confirm button; permanent actions also require typing a confirmation word.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DestructiveAction {
    RemoveTorrent {
        torrent_id: String,
        name: String,
        download_dir: PathBuf,
        delete_files: bool,
    },
    RemoveHistoryEntry {
        id: i64,
        title: String,
    },
    ClearHistory {
        count: usize,
    },
    ClearLibrary {
        media_items: usize,
        history_entries: usize,
        torrents: usize,
    },
    DeleteMediaItem {
        item_id: String,
        title: String,
    },
    ResetPoster {
        item_id: String,
        title: String,
    },
    ClearProviderCache {
        cached: usize,
    },
    RemoveProviderKey {
        provider: crate::media::providers::ProviderId,
    },
    RestoreBackup {
        path: String,
    },
    RemovePlugin {
        engine: String,
        name: String,
    },
    RemovePlugins {
        engines: Vec<String>,
        names: Vec<String>,
    },
    ResetPluginScore {
        engine: String,
        name: String,
    },
    DiscardSettingsChanges {
        target: Screen,
    },
}

impl DestructiveAction {
    fn title(&self) -> String {
        match self {
            Self::RemoveTorrent {
                name, delete_files, ..
            } => {
                if *delete_files {
                    format!("Delete \"{name}\" and its downloaded files?")
                } else {
                    format!("Remove \"{name}\"?")
                }
            }
            Self::RemoveHistoryEntry { .. } => "Remove history entry?".to_string(),
            Self::ClearHistory { .. } => "Clear all playback history?".to_string(),
            Self::ClearLibrary { .. } => "Clear Home and Library?".to_string(),
            Self::DeleteMediaItem { title, .. } => {
                format!("Remove \"{title}\" from your library?")
            }
            Self::ResetPoster { title, .. } => {
                format!("Reset the poster for \"{title}\"?")
            }
            Self::ClearProviderCache { .. } => "Clear cached provider responses?".to_string(),
            Self::RemoveProviderKey { provider } => {
                format!("Remove the {} API key?", provider.display_name())
            }
            Self::RestoreBackup { .. } => "Restore your library from this backup?".to_string(),
            Self::RemovePlugin { name, .. } => format!("Remove the \"{name}\" plugin?"),
            Self::RemovePlugins { names, .. } => {
                if names.len() == 1 {
                    format!("Remove the \"{}\" plugin?", names[0])
                } else {
                    format!("Remove {} plugins?", names.len())
                }
            }
            Self::ResetPluginScore { name, .. } => {
                format!("Reset the reliability score for \"{name}\"?")
            }
            Self::DiscardSettingsChanges { .. } => "Discard unsaved settings changes?".to_string(),
        }
    }

    fn body(&self) -> String {
        match self {
            Self::RemoveTorrent {
                name, delete_files, ..
            } => {
                if *delete_files {
                    format!(
                        "This stops any active transfer for \"{name}\", removes it from your library, and permanently deletes its downloaded files. This cannot be undone."
                    )
                } else {
                    format!(
                        "This stops any active transfer for \"{name}\" and removes it from your library. Downloaded files stay on disk."
                    )
                }
            }
            Self::RemoveHistoryEntry { title, .. } => format!(
                "\"{title}\" is removed from playback history and its saved playback position is forgotten. Your library and files are not changed."
            ),
            Self::ClearHistory { count } => format!(
                "This removes all {count} history {} and their saved playback positions. Your library, downloads and files are not changed.",
                if *count == 1 { "entry" } else { "entries" }
            ),
            Self::ClearLibrary {
                media_items,
                history_entries,
                torrents,
            } => format!(
                "This removes {media_items} media {}, {history_entries} history {} and {torrents} {} from Home and Library. Downloaded files stay on disk. This cannot be undone in the app.",
                if *media_items == 1 { "item" } else { "items" },
                if *history_entries == 1 { "entry" } else { "entries" },
                if *torrents == 1 { "torrent" } else { "torrents" }
            ),
            Self::DeleteMediaItem { title, .. } => format!(
                "\"{title}\" is removed from your library along with its saved metadata and artwork choices. The torrent and downloaded files are not deleted."
            ),
            Self::ResetPoster { title, .. } => format!(
                "The poster you chose for \"{title}\" is cleared and the best automatically detected artwork is used instead."
            ),
            Self::ClearProviderCache { cached } => format!(
                "This deletes {cached} cached lookup {}. The next search fetches fresh data and counts against provider quotas.",
                if *cached == 1 { "response" } else { "responses" }
            ),
            Self::RemoveProviderKey { provider } => format!(
                "The stored {} API key is deleted and cached {} responses are cleared. Lookups that need {} stop working until you add a key again.",
                provider.display_name(),
                provider.display_name(),
                provider.display_name()
            ),
            Self::RestoreBackup { .. } => "This replaces your current library, playback history and installed plugins with the contents of this backup. Plugins are code and will run after you restart. A pre-restore snapshot is saved next to the backup.".to_string(),
            Self::RemovePlugin { name, .. } => format!(
                "The installed \"{name}\" plugin file and its reliability history are deleted. Discover searches stop using it until you install it again."
            ),
            Self::RemovePlugins { names, .. } => {
                if names.len() == 1 {
                    format!(
                        "The installed \"{}\" plugin file and its reliability history are deleted. Discover searches stop using it until you install it again.",
                        names[0]
                    )
                } else {
                    format!(
                        "The installed plugin files ({}) and their reliability histories are deleted. Discover searches stop using them until you install them again.",
                        names.join(", ")
                    )
                }
            }
            Self::ResetPluginScore { name, .. } => format!(
                "The recorded search reliability history for \"{name}\" is cleared and it returns to the neutral starting score."
            ),
            Self::DiscardSettingsChanges { .. } => {
                "You have unsaved changes in Settings. Leaving now will discard them."
                    .to_string()
            }
        }
    }

    fn detail(&self) -> Option<String> {
        match self {
            Self::RemoveTorrent {
                download_dir,
                delete_files,
                ..
            } => Some(format!(
                "{}: {}",
                if *delete_files {
                    "Files deleted from"
                } else {
                    "Files kept in"
                },
                download_dir.display()
            )),
            Self::RestoreBackup { path } => Some(format!("Backup: {path}")),
            _ => None,
        }
    }

    fn confirm_label(&self) -> String {
        match self {
            Self::RemoveTorrent {
                delete_files: true, ..
            } => "Delete torrent and files".to_string(),
            Self::RemoveTorrent {
                delete_files: false,
                ..
            } => "Remove torrent".to_string(),
            Self::RemoveHistoryEntry { .. } => "Remove entry".to_string(),
            Self::ClearHistory { .. } => "Clear history".to_string(),
            Self::ClearLibrary { .. } => "Clear Home and Library".to_string(),
            Self::DeleteMediaItem { .. } => "Remove from library".to_string(),
            Self::ResetPoster { .. } => "Reset poster".to_string(),
            Self::ClearProviderCache { .. } => "Clear cache".to_string(),
            Self::RemoveProviderKey { .. } => "Remove API key".to_string(),
            Self::RestoreBackup { .. } => "Restore and replace data".to_string(),
            Self::RemovePlugin { .. } => "Remove plugin".to_string(),
            Self::RemovePlugins { names, .. } => {
                if names.len() == 1 {
                    "Remove plugin".to_string()
                } else {
                    "Remove plugins".to_string()
                }
            }
            Self::ResetPluginScore { .. } => "Reset score".to_string(),
            Self::DiscardSettingsChanges { .. } => "Discard changes".to_string(),
        }
    }

    fn confirm_icon(&self) -> LucideIcon {
        match self {
            Self::RemoveTorrent { .. }
            | Self::RemoveHistoryEntry { .. }
            | Self::ClearHistory { .. }
            | Self::ClearLibrary { .. }
            | Self::DeleteMediaItem { .. }
            | Self::RemovePlugin { .. }
            | Self::RemovePlugins { .. } => LucideIcon::Trash,
            Self::ResetPoster { .. } | Self::ResetPluginScore { .. } => LucideIcon::RotateCcw,
            Self::ClearProviderCache { .. } | Self::RemoveProviderKey { .. } => LucideIcon::Eraser,
            Self::RestoreBackup { .. } => LucideIcon::DatabaseBackup,
            Self::DiscardSettingsChanges { .. } => LucideIcon::Undo2,
        }
    }

    /// Permanent, high-impact actions require typing a word before the confirm
    /// button becomes active.
    fn typed_confirmation_word(&self) -> Option<&'static str> {
        match self {
            // Removing one download and its files is a normal confirmation; the
            // typed word is reserved for the whole-library clears in Settings.
            Self::ClearLibrary { .. } => Some("CLEAR"),
            Self::RestoreBackup { .. } => Some("RESTORE"),
            _ => None,
        }
    }

    fn execute(self, view: &mut AppView, cx: &mut Context<AppView>) {
        match self {
            Self::RemoveTorrent {
                torrent_id,
                delete_files,
                ..
            } => view.handle_command(
                Command::RemoveTorrent {
                    torrent_id,
                    delete_files,
                },
                cx,
            ),
            Self::RemoveHistoryEntry { id, .. } => {
                view.handle_command(Command::RemoveHistoryEntry { id }, cx);
            }
            Self::ClearHistory { .. } => {
                view.handle_command(Command::ClearHistory, cx);
            }
            Self::ClearLibrary { .. } => {
                view.handle_command(Command::ClearLibrary, cx);
            }
            Self::DeleteMediaItem { item_id, .. } => {
                view.coordinator
                    .execute(Command::MediaDeleteItem { item_id });
            }
            Self::ResetPoster { item_id, .. } => {
                view.coordinator
                    .execute(Command::MediaResetPoster { item_id });
            }
            Self::ClearProviderCache { .. } => view.coordinator.clear_provider_cache(),
            Self::RemoveProviderKey { provider } => view.remove_provider_key(provider, cx),
            Self::RestoreBackup { path } => {
                view.coordinator.execute(Command::BackupRestore { path });
            }
            Self::RemovePlugin { engine, .. } => {
                view.plugins_selected.remove(&engine);
                view.coordinator
                    .execute(Command::SearchRemovePlugin { engine });
            }
            Self::RemovePlugins { engines, .. } => {
                for engine in &engines {
                    view.plugins_selected.remove(engine);
                }
                view.coordinator
                    .execute(Command::SearchRemovePlugins { engines });
            }
            Self::ResetPluginScore { engine, .. } => {
                view.coordinator
                    .execute(Command::SearchResetReliability { engine });
            }
            Self::DiscardSettingsChanges { target } => {
                view.reset_settings_form(cx);
                view.coordinator.navigate(target);
            }
        }
        cx.notify();
    }
}

/// Split a comma-or-newline separated list of plugin URLs, trimming blanks
/// and removing duplicates while preserving order.
pub(crate) fn parse_plugin_urls(input: &str) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    for part in input.split([',', '\n', '\r']) {
        let url = part.trim();
        if url.is_empty() || urls.iter().any(|existing| existing == url) {
            continue;
        }
        urls.push(url.to_string());
    }
    urls
}

/// An in-flight Add Video submission. Metadata resolution replaces the
/// provisional request id with the torrent info hash, so remember the source
/// reference as well and keep tracking it after resolution.
#[derive(Clone)]
pub(crate) struct PendingAddVideo {
    pub(crate) provisional_id: String,
    pub(crate) reference: String,
}

fn find_pending_add_video<'a>(
    torrents: &'a [crate::core::state::TorrentView],
    pending: &PendingAddVideo,
) -> Option<&'a crate::core::state::TorrentView> {
    torrents
        .iter()
        .find(|t| t.id == pending.provisional_id || t.source_reference == pending.reference)
}

/// Cached player episode context and the key it was built for.
pub(crate) struct CachedEpisodeContext {
    pub(crate) fingerprint: u64,
    pub(crate) torrent_id: Option<String>,
    pub(crate) file_index: Option<usize>,
    pub(crate) context: Option<std::rc::Rc<crate::ui::player::EpisodeContext>>,
}

pub struct AppView {
    pub(crate) coordinator: AppCoordinator,
    pub(crate) torrent_input: Entity<TextInput>,
    pub(crate) add_video_presence: crate::ui::animation::transitions::DialogPresence,
    /// Inline validation message for the Add Video dialog. Kept here so the
    /// dialog stays open with the user's text on an invalid link or path.
    pub(crate) add_video_error: Option<String>,
    /// Torrent created by an Add Video submission. The dialog stays open, with
    /// the Add button disabled, until that torrent resolves metadata or fails.
    pub(crate) add_video_pending: Option<PendingAddVideo>,
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) discover_source_filter: Entity<TextInput>,
    pub(crate) library_search_input: Entity<TextInput>,
    pub(crate) plugins_search_input: Entity<TextInput>,
    pub(crate) settings_search_input: Entity<TextInput>,
    pub(crate) plugin_url_input: Entity<TextInput>,
    pub(crate) poster_url_input: Entity<TextInput>,
    pub(crate) pending_plugin_install: Option<PluginInstallTarget>,
    pub(crate) plugin_trust_presence: crate::ui::animation::transitions::DialogPresence,
    pub(crate) pending_confirmation: Option<DestructiveAction>,
    pub(crate) confirm_presence: crate::ui::animation::transitions::DialogPresence,
    /// A confirmed restore is running; the dialog stays open until the
    /// coordinator clears `backup_restoring`.
    pub(crate) restore_in_dialog: bool,
    pub(crate) confirm_input: Entity<TextInput>,
    pub(crate) confirm_cancel_focus: FocusHandle,
    confirm_focus_pending: bool,
    pub(crate) settings_download_dir: Entity<TextInput>,
    pub(crate) settings_max_concurrent: Entity<TextInput>,
    pub(crate) settings_dl_limit: Entity<TextInput>,
    /// Speed cap applied while nothing is playing (automatic management).
    pub(crate) settings_low_limit: Entity<TextInput>,
    pub(crate) settings_ul_limit: Entity<TextInput>,
    pub(crate) settings_video_extensions: Entity<TextInput>,
    /// Two-letter region code for streaming availability offers.
    pub(crate) settings_availability_region: Entity<TextInput>,
    /// Scroll state and per-field anchors for revealing invalid Settings fields.
    pub(crate) settings_list_state: gpui::ListState,
    pub(crate) settings_sections: Vec<crate::ui::settings::SettingsSection>,
    pub(crate) settings_no_matches: bool,
    pub(crate) settings_shared: crate::ui::settings::SettingsShared,
    pub(crate) settings_sections_shape:
        (usize, String, crate::ui::settings::SettingsCategory, bool),
    pub(crate) settings_anchors:
        std::collections::HashMap<crate::ui::settings::SettingsField, gpui::ScrollAnchor>,
    /// First invalid Settings field to focus/scroll after the next render.
    pub(crate) settings_pending_focus: Option<crate::ui::settings::SettingsField>,
    /// Masked API key inputs for third-party providers (never pre-filled).
    pub(crate) provider_key_inputs:
        std::collections::HashMap<crate::media::providers::ProviderId, Entity<TextInput>>,
    pub(crate) settings_draft: AppSettings,
    pub(crate) is_fullscreen: bool,
    /// Explicit light/dark override; `None` follows the platform appearance.
    pub(crate) theme_override: Option<bool>,
    pub(crate) pending_auto_open: Option<PathBuf>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) backend_error: Option<String>,
    pub(crate) player_controls: PlayerControlsState,
    pub(crate) library_filter: crate::ui::library::LibraryFilter,
    pub(crate) library_source: crate::ui::library::LibrarySource,
    pub(crate) library_raw_torrents_open: bool,
    pub(crate) library_sort: crate::ui::library::LibrarySort,
    pub(crate) library_view: crate::ui::library::LibraryView,
    pub(crate) downloads_filter: crate::ui::downloads::DownloadsFilter,
    pub(crate) plugins_filter: crate::ui::search_plugins::PluginsFilter,
    pub(crate) plugins_sort: crate::ui::search_plugins::PluginsSort,
    /// Installed plugin engines selected for bulk actions. Kept independent of
    /// the current search/filter so selection survives query changes.
    pub(crate) plugins_selected: std::collections::HashSet<String>,
    /// Plugin engines whose reliability breakdown is expanded on Plugins.
    pub(crate) plugins_reliability_open: std::collections::HashSet<String>,
    /// Plugins whose details strip is collapsed (expanded by default).
    pub(crate) plugins_details_collapsed: std::collections::HashSet<String>,
    pub(crate) settings_category: crate::ui::settings::SettingsCategory,
    pub(crate) player_menu: Option<PlayerMenu>,
    pub(crate) player_diagnostics_open: bool,
    /// Countdown to the next episode while an episode's end card is showing.
    pub(crate) up_next: Option<UpNext>,
    /// How long "Up next" waits before starting the next episode.
    pub(crate) up_next_delay: std::time::Duration,
    pub(crate) player_focus_handles: std::collections::HashMap<String, FocusHandle>,
    pub(crate) last_rendered_screen: Option<Screen>,
    /// Last title pushed to the platform window, to avoid redundant updates.
    last_window_title: String,
    pub(crate) notification_seen: Option<(String, Instant)>,
    pub(crate) downloads_advanced: std::collections::HashSet<String>,
    /// Torrents whose raw Technical details disclosure is open on Downloads.
    pub(crate) downloads_technical: std::collections::HashSet<String>,
    pub(crate) downloads_compact: bool,
    /// Filtered, sorted Downloads data and its row list state.
    pub(crate) downloads_view_cache: Option<(
        u64,
        crate::ui::downloads::DownloadsFilter,
        std::rc::Rc<crate::ui::downloads::DownloadsData>,
    )>,
    pub(crate) downloads_list_state: gpui::ListState,
    pub(crate) downloads_rows_shape: (
        crate::ui::downloads::DownloadsFilter,
        bool,
        bool,
        usize,
        u64,
    ),
    pub(crate) discover_filters_open: bool,
    /// Which section of the Discover advanced-filters dialog is showing.
    pub(crate) discover_filters_section: usize,
    /// Scroll position of the Discover list, used to reveal the next page of
    /// results when the user reaches the bottom.
    pub(crate) discover_scroll: gpui::ScrollHandle,
    /// Scroll state of the virtualized Discover results grid (used to detect
    /// the bottom for infinite scroll without side effects in row rendering).
    pub(crate) discover_list_scroll: gpui::UniformListScrollHandle,
    /// Rows of the library page, rendered lazily as they scroll into view.
    pub(crate) library_list_state: gpui::ListState,
    /// Filtered, sorted library data, rebuilt only when its inputs change.
    pub(crate) library_view_cache: Option<(
        u64,
        crate::ui::library::LibraryFilter,
        crate::ui::library::LibrarySource,
        crate::ui::library::LibrarySort,
        String,
        std::rc::Rc<crate::ui::library::LibraryData>,
    )>,
    /// What the current library rows were built from, so the list is only reset
    /// or remeasured when they actually change.
    pub(crate) library_rows_shape: (
        crate::ui::library::LibraryFilter,
        crate::ui::library::LibrarySource,
        crate::ui::library::LibrarySort,
        crate::ui::library::LibraryView,
        String,
        usize,
        usize,
        usize,
        usize,
        bool,
    ),
    /// Last organised Discover view, keyed by
    /// [`AppCoordinator::discover_summary_fingerprint`]. The Discover screen is
    /// redrawn ~10-30 times a second and organising every result is far too
    /// expensive to do per frame.
    pub(crate) discover_cache: Option<(u64, std::rc::Rc<crate::search::organize::DiscoverSummary>)>,
    /// Grouped media library cache, keyed by the media-library fingerprint.
    pub(crate) media_library_cache:
        Option<(u64, std::rc::Rc<crate::media::model::MediaLibraryView>)>,
    /// Episode context for the playing item, keyed by the media-library
    /// fingerprint plus the torrent/file being played. The player redraws ~30
    /// times a second and building the playlist is a full scan plus clones.
    pub(crate) episode_cache: Option<CachedEpisodeContext>,
    pub(crate) topnav_menu_open: bool,
    pub(crate) profile_menu_open: bool,
    /// User preference: the desktop sidebar rendered as the 64 px icon rail.
    pub(crate) sidebar_collapsed: bool,
    /// Set after the first explicit toggle so startup does not animate the rail.
    pub(crate) sidebar_animate: bool,
    pub(crate) details_torrent_id: Option<String>,
    pub(crate) details_show_technical: bool,
    pub(crate) details_show_other_files: bool,
    /// Folder paths (“section:path”) collapsed in the torrent file tree.
    pub(crate) details_collapsed_folders: std::collections::HashSet<String>,
    pub(crate) drag_overlay: bool,
    #[cfg(debug_assertions)]
    pub(crate) debug_overlay: bool,
    pub(crate) _tick_task: Task<()>,
    pub(crate) _event_task: Task<()>,
    #[cfg(debug_assertions)]
    pub(crate) _debug_bridge_task: Option<Task<()>>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        mut coordinator: AppCoordinator,
        auto_open: Option<PathBuf>,
        start_debug_bridge: bool,
    ) -> Self {
        #[cfg(not(debug_assertions))]
        let _ = start_debug_bridge;
        log(
            "ui",
            format!(
                "AppView::new creating window auto_open={:?} restore_playback_position={} autoplay_on_open={}",
                auto_open,
                coordinator.state().settings.restore_playback_position,
                coordinator.state().settings.autoplay_on_open
            ),
        );
        // Follow the platform light/dark appearance unless the user picked one.
        let theme_override = match coordinator.state().settings.theme.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        };
        let sidebar_collapsed = coordinator.sidebar_collapsed();
        if let Some(dark) = theme_override {
            crate::ui::theme::set_dark(dark);
            cx.set_window_appearance(Some(if dark {
                WindowAppearance::Dark
            } else {
                WindowAppearance::Light
            }));
        } else {
            crate::ui::theme::follow_appearance(window.appearance());
        }
        let appearance_subscription = cx.observe_window_appearance(window, |view, window, cx| {
            if view.theme_override.is_none() {
                crate::ui::theme::follow_appearance(window.appearance());
                cx.notify();
            }
        });
        let focus_handle = cx.focus_handle();
        let confirm_cancel_focus = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let settings = coordinator.state().settings.clone();
        let torrent_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "add_video.input",
                "Paste a magnet link, .torrent path, or HTTP(S) URL",
            )
        });
        let search_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "search.query_input",
                "Search movies, anime, shows, torrents...",
            )
            .with_leading_icon(gpui_icons::LucideIcon::Search)
            .with_large_style()
            .with_trailing_hint("Ctrl K")
        });
        let discover_source_filter = cx.new(|cx| {
            TextInput::new(cx, "search.source_filter_input", "Find a source...")
                .with_leading_icon(gpui_icons::LucideIcon::Search)
        });
        let library_search_input = cx.new(|cx| {
            TextInput::new(cx, "library.search_input", "Search your library...")
                .with_leading_icon(gpui_icons::LucideIcon::Search)
        });
        let plugins_search_input = cx.new(|cx| {
            TextInput::new(cx, "plugins.search_input", "Search plugins...")
                .with_leading_icon(gpui_icons::LucideIcon::Search)
        });
        let settings_search_input = cx.new(|cx| {
            TextInput::new(cx, "settings.search_input", "Search settings...")
                .with_leading_icon(gpui_icons::LucideIcon::Search)
        });
        let confirm_input =
            cx.new(|cx| TextInput::new(cx, "confirm.input", "Type the confirmation word"));
        let torrent_input_sub = cx.observe(&torrent_input, |view, _, cx| {
            if view.add_video_error.is_some() {
                view.add_video_error = None;
            }
            cx.notify();
        });
        let discover_source_filter_sub =
            cx.observe(&discover_source_filter, |_, _, cx| cx.notify());
        let library_search_sub = cx.observe(&library_search_input, |_, _, cx| cx.notify());
        let plugins_search_sub = cx.observe(&plugins_search_input, |_, _, cx| cx.notify());
        let settings_search_sub = cx.observe(&settings_search_input, |_, _, cx| cx.notify());
        let poster_url_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "media_details.poster.url_input",
                "Paste a poster image URL (https://...)",
            )
        });
        let poster_url_sub = cx.observe(&poster_url_input, |_, _, cx| cx.notify());
        let plugin_url_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "plugins.url_input",
                "Paste plugin .py URLs (comma or new line separated)",
            )
            .with_newline_separator(',')
        });
        let settings_download_dir =
            cx.new(|cx| TextInput::new(cx, "settings.download_dir_input", "Download directory"));
        let settings_download_dir = {
            settings_download_dir.update(cx, |i, cx| {
                i.set_text(settings.download_dir.to_string_lossy().to_string(), cx)
            });
            settings_download_dir
        };
        let settings_max_concurrent = cx.new(|cx| {
            TextInput::new(
                cx,
                "settings.max_concurrent_input",
                "Max concurrent downloads",
            )
        });
        settings_max_concurrent.update(cx, |i, cx| {
            i.set_text(settings.max_concurrent_downloads.to_string(), cx)
        });
        let settings_dl_limit =
            cx.new(|cx| TextInput::new(cx, "settings.dl_limit_input", "Unlimited"));
        settings_dl_limit.update(cx, |i, cx| {
            i.set_text(
                settings
                    .download_speed_limit_kbps
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        let settings_low_limit =
            cx.new(|cx| TextInput::new(cx, "settings.low_limit_input", "Unlimited"));
        settings_low_limit.update(cx, |i, cx| {
            i.set_text(
                settings
                    .low_priority_download_limit_kbps
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        let settings_ul_limit =
            cx.new(|cx| TextInput::new(cx, "settings.ul_limit_input", "Unlimited"));
        settings_ul_limit.update(cx, |i, cx| {
            i.set_text(
                settings
                    .upload_speed_limit_kbps
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        let settings_video_extensions = cx.new(|cx| {
            TextInput::new(
                cx,
                "settings.video_extensions_input",
                "mkv, mp4, avi, mov, wmv, webm, m4v, mpg, mpeg, ts, m2ts, ogv, 3gp, vob, flv",
            )
        });
        settings_video_extensions.update(cx, |i, cx| {
            i.set_text(settings.video_extensions.clone().unwrap_or_default(), cx)
        });
        let settings_availability_region =
            cx.new(|cx| TextInput::new(cx, "settings.availability_region_input", "US"));
        settings_availability_region.update(cx, |input, cx| {
            input.set_text(settings.streaming_availability_region.clone(), cx)
        });
        // Every Settings text/numeric field feeds dirty tracking and inline
        // validation, so edits must repaint the Settings header and rows.
        let settings_download_dir_sub = cx.observe(&settings_download_dir, |_, _, cx| cx.notify());
        let settings_max_concurrent_sub =
            cx.observe(&settings_max_concurrent, |_, _, cx| cx.notify());
        let settings_dl_limit_sub = cx.observe(&settings_dl_limit, |_, _, cx| cx.notify());
        let settings_low_limit_sub = cx.observe(&settings_low_limit, |_, _, cx| cx.notify());
        let settings_ul_limit_sub = cx.observe(&settings_ul_limit, |_, _, cx| cx.notify());
        let settings_video_extensions_sub =
            cx.observe(&settings_video_extensions, |_, _, cx| cx.notify());
        let settings_availability_region_sub =
            cx.observe(&settings_availability_region, |_, _, cx| cx.notify());
        // Row-level `anchor_scroll` handles are kept only so field rows keep
        // their shape; scrolling to a field now goes through the list state.
        let settings_scroll = gpui::ScrollHandle::new();
        let settings_anchors = crate::ui::settings::SettingsField::ALL
            .iter()
            .map(|field| {
                (
                    *field,
                    gpui::ScrollAnchor::for_handle(settings_scroll.clone()),
                )
            })
            .collect();
        let mut provider_key_inputs = std::collections::HashMap::new();
        for provider in crate::media::providers::ProviderId::ALL {
            if !provider.requires_key() {
                continue;
            }
            let id = match provider {
                crate::media::providers::ProviderId::Tmdb => "settings.provider.tmdb.key_input",
                crate::media::providers::ProviderId::Omdb => "settings.provider.omdb.key_input",
                _ => continue,
            };
            let input =
                cx.new(|cx| TextInput::new(cx, id, provider.key_placeholder()).with_masked());
            provider_key_inputs.insert(provider, input);
        }

        // mpv wakes one foreground task when it has player events or a new
        // video frame, so playback is not driven by the polling tick.
        let (waker, mut wake_signal) = crate::playback::wake::WakeSignal::new();
        coordinator.player_mut().set_waker(waker);

        let event_task = cx.spawn(async move |view, cx| {
            let mut last_draw = Instant::now();
            while wake_signal.wait().await {
                let updated = view.update(cx, |view, cx| {
                    let before_status = view.coordinator.state().player.status;
                    let outcome = view.coordinator.process_player_events();
                    let on_player = view.coordinator.state().screen == Screen::Player;
                    let mut produced = false;
                    if on_player {
                        let sw_started = Instant::now();
                        produced = view.coordinator.player_mut().update_software_frame();
                        crate::perf::software_frame(sw_started.elapsed(), produced);
                    }
                    while let Some(frame) = view.coordinator.player_mut().take_stale_frame() {
                        cx.drop_image(frame, None);
                    }
                    let status = view.coordinator.state().player.status;
                    let controls_changed =
                        view.player_controls
                            .sync(status, Instant::now(), cx.reduce_motion());
                    let redraw = if on_player {
                        produced
                            || controls_changed
                            || (outcome.changed && !outcome.position_only)
                            // Position-only updates still need a frame when
                            // nothing else is drawing one (audio-only playback).
                            || (outcome.changed
                                && last_draw.elapsed() >= Duration::from_millis(100))
                    } else {
                        status != before_status
                    };
                    if redraw {
                        last_draw = Instant::now();
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    log("ui", "playback event task stopped");
                    break;
                }
            }
        });

        let tick_task = cx.spawn(async move |view, cx| {
            let mut interval = Duration::from_millis(100);
            loop {
                cx.background_executor().timer(interval).await;
                let updated = view.update(cx, |view, cx| {
                    let tick_started = Instant::now();
                    let mut changed = view.coordinator.process_events();
                    if view.sync_add_video_submission(cx) {
                        changed = true;
                    }
                    // Track new notices so informational toasts auto-dismiss.
                    let current = view
                        .coordinator
                        .state()
                        .notification
                        .as_ref()
                        .map(|n| (n.message.clone(), n.is_error));
                    match &current {
                        Some((message, _))
                            if view
                                .notification_seen
                                .as_ref()
                                .map(|(seen, _)| seen != message)
                                .unwrap_or(true) =>
                        {
                            view.notification_seen = Some((message.clone(), Instant::now()));
                        }
                        None => view.notification_seen = None,
                        _ => {}
                    }
                    if let Some((_, is_error)) = &current
                        && !is_error
                        && view
                            .notification_seen
                            .as_ref()
                            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(4))
                    {
                        view.coordinator.clear_notification();
                        view.notification_seen = None;
                        changed = true;
                    }
                    let is_player = view.coordinator.state().screen == Screen::Player;
                    if is_player {
                        let now = Instant::now();
                        if view.coordinator.player_mut().poll_surface_pointer_moved()
                            && view.player_controls.record_activity(now)
                        {
                            changed = true;
                        }
                    }
                    while let Some(frame) = view.coordinator.player_mut().take_stale_frame() {
                        cx.drop_image(frame, None);
                    }
                    if is_player && view.tick_up_next(cx) {
                        changed = true;
                    }
                    let status = view.coordinator.state().player.status;
                    if view
                        .player_controls
                        .sync(status, Instant::now(), cx.reduce_motion())
                    {
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                    crate::perf::tick(changed, tick_started.elapsed());
                    // Keep the controls fade smooth when no video frames drive
                    // the redraws; otherwise the tick stays at 10 Hz.
                    if is_player && view.player_controls.is_animating() {
                        Duration::from_millis(16)
                    } else {
                        Duration::from_millis(100)
                    }
                });
                match updated {
                    Ok(next_interval) => interval = next_interval,
                    Err(_) => {
                        log("ui", "event tick task stopped");
                        break;
                    }
                }
            }
        });

        let quit_subscription = cx.on_app_quit(|view, _cx| {
            log("ui", "on_app_quit received; shutting down");
            view.coordinator.shutdown();
            async {}
        });

        // The window-close path tears down the view/window before the app-wide
        // quit observer runs, so shut the coordinator down while the window is
        // still alive (especially before libmpv/X11 child surfaces are torn down).
        let view_for_close = cx.weak_entity();
        window.on_window_should_close(cx, move |_window, cx| {
            if let Some(view) = view_for_close.upgrade() {
                log("ui", "window close requested; shutting down");
                view.update(cx, |view, _cx| {
                    view.coordinator.shutdown();
                });
            }
            true
        });

        #[cfg(debug_assertions)]
        let debug_bridge_task = if start_debug_bridge {
            crate::debug::bridge::start_bridge(window, cx)
        } else {
            None
        };

        Self {
            coordinator,
            torrent_input,
            add_video_presence: crate::ui::animation::transitions::DialogPresence::default(),
            add_video_error: None,
            add_video_pending: None,
            search_input,
            discover_source_filter,
            library_search_input,
            plugins_search_input,
            settings_search_input,
            plugin_url_input,
            poster_url_input,
            pending_plugin_install: None,
            plugin_trust_presence: crate::ui::animation::transitions::DialogPresence::default(),
            pending_confirmation: None,
            confirm_presence: crate::ui::animation::transitions::DialogPresence::default(),
            restore_in_dialog: false,
            confirm_input,
            confirm_cancel_focus,
            confirm_focus_pending: false,
            settings_download_dir,
            settings_max_concurrent,
            settings_dl_limit,
            settings_low_limit,
            settings_ul_limit,
            settings_video_extensions,
            settings_availability_region,
            settings_list_state: gpui::ListState::new(0, gpui::ListAlignment::Top, px(600.0)),
            settings_sections: Vec::new(),
            settings_no_matches: false,
            settings_shared: crate::ui::settings::SettingsShared::default(),
            settings_sections_shape: (
                0,
                String::new(),
                crate::ui::settings::SettingsCategory::All,
                false,
            ),
            settings_anchors,
            settings_pending_focus: None,
            provider_key_inputs,
            settings_draft: settings,
            is_fullscreen: false,
            theme_override,
            up_next: None,
            up_next_delay: UP_NEXT_DELAY,
            pending_auto_open: auto_open,
            focus_handle,
            backend_error: None,
            player_controls: PlayerControlsState::default(),
            library_filter: crate::ui::library::LibraryFilter::All,
            library_source: crate::ui::library::LibrarySource::All,
            library_raw_torrents_open: false,
            library_sort: crate::ui::library::LibrarySort::Recent,
            library_view: crate::ui::library::LibraryView::Grid,
            downloads_filter: crate::ui::downloads::DownloadsFilter::All,
            plugins_filter: crate::ui::search_plugins::PluginsFilter::All,
            plugins_sort: crate::ui::search_plugins::PluginsSort::Name,
            plugins_selected: std::collections::HashSet::new(),
            plugins_reliability_open: std::collections::HashSet::new(),
            plugins_details_collapsed: std::collections::HashSet::new(),
            settings_category: crate::ui::settings::SettingsCategory::All,
            player_menu: None,
            player_diagnostics_open: false,
            player_focus_handles: std::collections::HashMap::new(),
            last_rendered_screen: None,
            last_window_title: String::new(),
            notification_seen: None,
            downloads_advanced: std::collections::HashSet::new(),
            downloads_technical: std::collections::HashSet::new(),
            downloads_compact: false,
            downloads_view_cache: None,
            downloads_list_state: gpui::ListState::new(0, gpui::ListAlignment::Top, px(120.0)),
            downloads_rows_shape: (
                crate::ui::downloads::DownloadsFilter::default(),
                false,
                false,
                0,
                0,
            ),
            discover_filters_open: false,
            discover_filters_section: 0,
            discover_scroll: gpui::ScrollHandle::new(),
            discover_list_scroll: gpui::UniformListScrollHandle::new(),
            library_list_state: gpui::ListState::new(0, gpui::ListAlignment::Top, px(600.0)),
            library_view_cache: None,
            library_rows_shape: (
                crate::ui::library::LibraryFilter::All,
                crate::ui::library::LibrarySource::All,
                crate::ui::library::LibrarySort::Recent,
                crate::ui::library::LibraryView::Grid,
                String::new(),
                0,
                0,
                0,
                0,
                false,
            ),
            discover_cache: None,
            episode_cache: None,
            media_library_cache: None,
            topnav_menu_open: false,
            profile_menu_open: false,
            sidebar_collapsed,
            sidebar_animate: false,
            details_torrent_id: None,
            details_show_technical: false,
            details_show_other_files: false,
            details_collapsed_folders: std::collections::HashSet::new(),
            drag_overlay: false,
            #[cfg(debug_assertions)]
            debug_overlay: false,
            _tick_task: tick_task,
            _event_task: event_task,
            #[cfg(debug_assertions)]
            _debug_bridge_task: debug_bridge_task,
            _subscriptions: vec![
                quit_subscription,
                appearance_subscription,
                torrent_input_sub,
                discover_source_filter_sub,
                library_search_sub,
                plugins_search_sub,
                settings_search_sub,
                settings_download_dir_sub,
                settings_max_concurrent_sub,
                settings_dl_limit_sub,
                settings_low_limit_sub,
                settings_ul_limit_sub,
                settings_video_extensions_sub,
                settings_availability_region_sub,
                poster_url_sub,
            ],
        }
    }

    /// Collapse the sidebar to its icon rail, or expand it back, and remember
    /// the choice for the next launch.
    pub(crate) fn toggle_sidebar_collapsed(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.sidebar_animate = true;
        self.coordinator
            .set_sidebar_collapsed(self.sidebar_collapsed);
        cx.notify();
    }

    /// Toggle between the light and dark palettes and remember the choice.
    pub(crate) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let dark = !crate::ui::theme::is_dark();
        self.set_theme_preference(if dark { "dark" } else { "light" }, cx);
    }

    /// Apply and persist an appearance preference: `system` follows the
    /// platform appearance again, `dark`/`light` pin it. The palette, the
    /// window appearance and the saved setting always move together.
    pub(crate) fn set_theme_preference(&mut self, preference: &str, cx: &mut Context<Self>) {
        self.theme_override = match preference {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        };
        match self.theme_override {
            Some(dark) => {
                crate::ui::theme::set_dark(dark);
                cx.set_window_appearance(Some(if dark {
                    WindowAppearance::Dark
                } else {
                    WindowAppearance::Light
                }));
            }
            // Handing the appearance back to the platform is what makes
            // System live-observable again after a pinned choice.
            None => cx.set_window_appearance(None),
        }
        self.coordinator.set_theme_preference(preference);
        cx.notify();
    }

    /// Read-only coordinator access for tests and development tooling.
    pub fn coordinator(&self) -> &AppCoordinator {
        &self.coordinator
    }

    /// Grouped media library (movies, series with seasons, other videos),
    /// rebuilt only when the media items change. Grouping walks every item and
    /// clones it, and Home asks for this twice per redraw.
    pub(crate) fn media_library_cached(
        &mut self,
    ) -> std::rc::Rc<crate::media::model::MediaLibraryView> {
        let fingerprint = self.coordinator.media_items_fingerprint();
        if let Some((cached, view)) = &self.media_library_cache
            && *cached == fingerprint
        {
            return view.clone();
        }
        let view = std::rc::Rc::new(self.coordinator.media_library_view());
        self.media_library_cache = Some((fingerprint, view.clone()));
        view
    }

    /// Episode context (playlist, previous, next) for what the player is
    /// showing, rebuilt only when the media library or the playing item
    /// changes.
    pub(crate) fn episode_context_cached(
        &mut self,
    ) -> Option<std::rc::Rc<crate::ui::player::EpisodeContext>> {
        let fingerprint = self.coordinator.media_items_fingerprint();
        let (torrent_id, file_index) = {
            let player = &self.coordinator.state().player;
            (player.torrent_id.clone(), player.file_index)
        };
        if let Some(cached) = &self.episode_cache
            && cached.fingerprint == fingerprint
            && cached.torrent_id == torrent_id
            && cached.file_index == file_index
        {
            return cached.context.clone();
        }
        let context = crate::ui::player::episode_context(
            self.coordinator.media_items(),
            torrent_id.as_deref(),
            file_index,
        )
        .map(std::rc::Rc::new);
        self.episode_cache = Some(CachedEpisodeContext {
            fingerprint,
            torrent_id,
            file_index,
            context: context.clone(),
        });
        context
    }

    /// The organised Discover view, recomputed only when its inputs change.
    ///
    /// Organising a large result list costs milliseconds, and the Discover
    /// screen redraws ten to thirty times a second, so the previous summary is
    /// kept and its cheap input fingerprint compared instead.
    pub(crate) fn discover_summary_cached(
        &mut self,
    ) -> std::rc::Rc<crate::search::organize::DiscoverSummary> {
        let fingerprint = self.coordinator.discover_summary_fingerprint();
        if let Some((cached, summary)) = &self.discover_cache
            && *cached == fingerprint
        {
            return summary.clone();
        }
        let summary = std::rc::Rc::new(self.coordinator.discover_summary());
        self.discover_cache = Some((fingerprint, summary.clone()));
        summary
    }

    /// Mutable coordinator access for tests that need to drive backend state.
    pub fn coordinator_mut(&mut self) -> &mut AppCoordinator {
        &mut self.coordinator
    }

    /// Shorten the "Up next" countdown so tests do not wait for it.
    pub fn set_up_next_delay_for_test(&mut self, delay: std::time::Duration) {
        self.up_next_delay = delay;
    }

    /// Reveal the player controls, as pointer activity does. Used by the
    /// screenshot harness so a capture never lands on a hidden overlay.
    pub fn show_player_controls_for_test(&mut self) {
        self.player_controls.record_activity(Instant::now());
    }

    /// Select a Settings category, as the category rail does. Used by the
    /// screenshot harness.
    pub fn set_settings_category_for_test(
        &mut self,
        category: crate::ui::settings::SettingsCategory,
        cx: &mut Context<Self>,
    ) {
        self.settings_category = category;
        cx.notify();
    }

    /// Open or close the compact navigation drawer, as the context-bar
    /// hamburger does. Used by the screenshot harness.
    pub fn toggle_compact_nav_for_test(&mut self, cx: &mut Context<Self>) {
        self.topnav_menu_open = !self.topnav_menu_open;
        self.profile_menu_open = false;
        cx.notify();
    }

    /// Collapse or expand the desktop sidebar, as the rail toggle does. Used
    /// by the screenshot harness.
    pub fn toggle_sidebar_collapsed_for_test(&mut self, cx: &mut Context<Self>) {
        self.toggle_sidebar_collapsed(cx);
    }

    /// Advance the player's timed UI logic one step. UI tests call this
    /// directly because the app's event-loop tick is not pumped in tests.
    pub fn tick_player_ui_for_test(&mut self, cx: &mut Context<Self>) -> bool {
        self.tick_up_next(cx)
    }

    /// Whether the developer debug overlay is currently visible.
    pub fn debug_overlay_visible(&self) -> bool {
        #[cfg(debug_assertions)]
        {
            self.debug_overlay
        }
        #[cfg(not(debug_assertions))]
        {
            false
        }
    }

    pub(crate) fn ensure_backend(&mut self, window: &mut Window) {
        if !self.coordinator.player().has_backend() {
            let volume = self.coordinator.state().settings.volume;
            match self
                .coordinator
                .player_mut()
                .ensure_backend(&*window, volume)
            {
                Ok(()) => log("player", "mpv backend initialized"),
                Err(e) => {
                    log("player", format!("mpv backend initialization failed: {e}"));
                    if self.backend_error.is_none() {
                        self.backend_error = Some(e.to_string());
                        self.coordinator
                            .report_error(format!("Video backend failed to initialize: {e}"));
                    }
                }
            }
        }
        if self.coordinator.player().has_backend()
            && let Some(path) = self.pending_auto_open.take()
        {
            log("ui", format!("auto-open local path={}", path.display()));
            self.coordinator.execute(Command::OpenLocalFile { path });
        }
        self.update_surface_bounds(window);
    }

    fn update_surface_bounds(&mut self, window: &mut Window) {
        if !self.coordinator.player().has_backend() {
            return;
        }
        let screen = self.coordinator.state().screen;
        let status = self.coordinator.state().player.status;
        let visible = video_surface_visible(screen, status);
        if !visible {
            self.coordinator.player_mut().set_surface_visible(false);
            return;
        }
        let viewport = window.viewport_size();
        let scale = window.scale_factor();
        let width = (viewport.width.as_f32() * scale).round().max(1.0) as u32;
        let height = (viewport.height.as_f32() * scale).round().max(1.0) as u32;
        self.coordinator
            .player_mut()
            .set_software_surface_size(width, height);
        self.coordinator.player_mut().set_surface_visible(true);
    }

    fn on_pointer_activity(&mut self, cx: &mut Context<Self>) {
        if self.coordinator.state().screen != Screen::Player {
            return;
        }
        if self.player_controls.record_activity(Instant::now()) {
            cx.notify();
        }
    }

    pub(crate) fn handle_command(&mut self, command: Command, cx: &mut Context<Self>) {
        if self.coordinator.state().screen == Screen::Player {
            self.player_controls.record_activity(Instant::now());
        }
        self.coordinator.execute(command);
        cx.notify();
    }

    pub(crate) fn paste_add_video_input(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            self.coordinator
                .report_error("Clipboard has no text to paste");
            cx.notify();
            return;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            self.coordinator
                .report_error("Clipboard has no text to paste");
            cx.notify();
            return;
        }
        self.torrent_input
            .update(cx, |input, cx| input.set_text(text, cx));
        cx.notify();
    }

    pub(crate) fn submit_torrent_input(&mut self, cx: &mut Context<Self>) {
        let reference = self.torrent_input.read(cx).text().trim().to_string();
        if reference.is_empty() {
            self.add_video_error =
                Some("Enter a magnet link, .torrent path or HTTP(S) URL.".to_string());
            cx.notify();
            return;
        }
        // Validate before closing so a typo or truncated paste keeps the
        // dialog open with the user's text intact.
        if let Err(error) = crate::torrent::parse_torrent_input(&reference) {
            let detail = match &error {
                crate::core::errors::AppError::InvalidInput(message) => message.clone(),
                other => other.to_string(),
            };
            self.add_video_error = Some(format!("That doesn't look right: {detail}"));
            log(
                "ui",
                format!("submit torrent input rejected reference={reference} error={detail}"),
            );
            cx.notify();
            return;
        }
        if self.add_video_pending.is_some() {
            return;
        }
        self.add_video_error = None;
        log("ui", format!("submit torrent input reference={reference}"));
        self.coordinator.execute(Command::AddTorrent {
            reference: reference.clone(),
            download_dir: None,
        });
        // The engine adds a provisional torrent while metadata resolves. Any
        // synchronous outcome (duplicate reuse, parse/storage failure) creates
        // no such entry and is reported through the notification state.
        let pending = self
            .coordinator
            .state()
            .torrents
            .iter()
            .find(|t| {
                t.source_reference == reference && t.status == TorrentStatus::ResolvingMetadata
            })
            .map(|t| t.id.clone());
        if let Some(id) = pending {
            self.add_video_pending = Some(PendingAddVideo {
                provisional_id: id,
                reference,
            });
        } else {
            let failure = self
                .coordinator
                .state()
                .notification
                .as_ref()
                .filter(|n| n.is_error)
                .map(|n| n.message.clone());
            if let Some(message) = failure {
                self.add_video_error = Some(message);
            } else {
                self.torrent_input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.add_video_presence.force_close();
            }
        }
        cx.notify();
    }

    /// Settle an in-flight Add Video submission once its provisional torrent
    /// resolves or disappears. Returns true when the dialog state changed.
    pub fn sync_add_video_submission(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pending) = self.add_video_pending.clone() else {
            return false;
        };
        let state = self.coordinator.state();
        match find_pending_add_video(&state.torrents, &pending) {
            Some(torrent) if torrent.status == TorrentStatus::ResolvingMetadata => false,
            Some(_) => {
                self.add_video_pending = None;
                self.add_video_error = None;
                self.add_video_presence.force_close();
                self.torrent_input
                    .update(cx, |input, cx| input.set_text("", cx));
                cx.notify();
                true
            }
            None => {
                self.add_video_pending = None;
                self.add_video_error = state
                    .notification
                    .as_ref()
                    .filter(|n| n.is_error)
                    .map(|n| n.message.clone())
                    .or_else(|| Some("Torrent failed to resolve.".to_string()));
                cx.notify();
                true
            }
        }
    }

    /// Whether the drag-and-drop overlay is currently shown.
    pub fn drag_overlay_visible(&self) -> bool {
        self.drag_overlay
    }

    /// Handle files dropped onto the window: add torrents, open the first
    /// video locally, and report unsupported files.
    pub fn handle_dropped_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.drag_overlay = false;
        self.add_video_presence.force_close();
        let dropped = classify_dropped_paths(paths);
        log(
            "ui",
            format!(
                "drop paths total={} torrents={} videos={} unsupported={}",
                paths.len(),
                dropped.torrents.len(),
                dropped.videos.len(),
                dropped.unsupported.len()
            ),
        );
        let mut notices: Vec<String> = Vec::new();
        if !dropped.unsupported.is_empty() {
            let names: Vec<String> = dropped
                .unsupported
                .iter()
                .take(3)
                .map(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| p.display().to_string())
                })
                .collect();
            let extra = dropped.unsupported.len().saturating_sub(3);
            let suffix = if extra > 0 {
                format!(" (+{extra} more)")
            } else {
                String::new()
            };
            notices.push(format!(
                "Unsupported dropped file(s): {}{}. Drop a .torrent file or a video file.",
                names.join(", "),
                suffix
            ));
        }
        for torrent in &dropped.torrents {
            self.coordinator.execute(Command::AddTorrent {
                reference: torrent.to_string_lossy().to_string(),
                download_dir: None,
            });
        }
        if let Some(first) = dropped.videos.first() {
            if dropped.videos.len() > 1 {
                notices.push(format!(
                    "Opened {}; {} other dropped video(s) were ignored.",
                    first
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| first.display().to_string()),
                    dropped.videos.len() - 1
                ));
            }
            self.coordinator.execute(Command::OpenLocalFile {
                path: first.clone(),
            });
        }
        if let Some(message) = notices.first() {
            let has_supported = !dropped.torrents.is_empty() || !dropped.videos.is_empty();
            if !has_supported {
                self.coordinator.report_error(message.clone());
            } else if self.coordinator.state().notification.is_none() {
                self.coordinator.report_notice(message.clone());
            }
        }
        cx.notify();
    }

    pub(crate) fn prompt_open_torrent_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from("Open .torrent file")),
        });
        cx.spawn(async move |view, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = view.update(cx, |view, cx| {
                        view.add_video_presence.force_close();
                        view.coordinator.execute(Command::AddTorrent {
                            reference: path.to_string_lossy().to_string(),
                            download_dir: None,
                        });
                        cx.notify();
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => {
                let _ = view.update(cx, |view, cx| {
                    view.coordinator.report_error(format!(
                        "File dialog unavailable: {e}. Drag a file onto the window or type its path."
                    ));
                    cx.notify();
                });
            }
            Err(_) => {}
        })
        .detach();
    }

    /// Open a destructive-action confirmation dialog. The dialog states the
    /// exact consequences; nothing runs until the user confirms.
    pub(crate) fn request_confirmation(
        &mut self,
        action: DestructiveAction,
        cx: &mut Context<Self>,
    ) {
        self.pending_confirmation = Some(action);
        self.confirm_presence.open();
        self.confirm_focus_pending = true;
        self.confirm_input
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    pub(crate) fn cancel_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.restore_in_dialog {
            return;
        }
        if self.confirm_presence.is_closing() {
            return;
        }
        window.focus(&self.focus_handle, cx);
        self.begin_confirm_exit(cx);
    }

    fn begin_confirm_exit(&mut self, cx: &mut Context<Self>) {
        let Some(epoch) = self.confirm_presence.begin_close() else {
            return;
        };
        cx.notify();
        if cx.reduce_motion() {
            if self.confirm_presence.finish_close(epoch) {
                self.pending_confirmation = None;
                self.confirm_focus_pending = false;
                cx.notify();
            }
            return;
        }
        cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(180))
                .await;
            let _ = view.update(cx, |view, cx| {
                if view.confirm_presence.finish_close(epoch) {
                    view.pending_confirmation = None;
                    view.confirm_focus_pending = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn confirm_pending_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.pending_confirmation.clone() else {
            return;
        };
        if let Some(word) = action.typed_confirmation_word() {
            let typed = self.confirm_input.read(cx).text().trim().to_string();
            if !typed.eq_ignore_ascii_case(word) {
                return;
            }
        }
        if matches!(action, DestructiveAction::RestoreBackup { .. }) {
            // Keep the dialog open while the restore runs; the coordinator
            // clears `backup_restoring` when the result event arrives.
            if self.restore_in_dialog {
                return;
            }
            self.restore_in_dialog = true;
            self.confirm_focus_pending = false;
            action.execute(self, cx);
            window.focus(&self.focus_handle, cx);
            cx.notify();
            return;
        }
        if self.confirm_presence.is_closing() {
            return;
        }
        self.confirm_focus_pending = false;
        action.execute(self, cx);
        window.focus(&self.focus_handle, cx);
        self.begin_confirm_exit(cx);
        cx.notify();
    }

    fn render_confirmation_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::theme;
        let closing = self.confirm_presence.is_closing();
        if self.restore_in_dialog && !self.coordinator.state().backup_restoring {
            self.restore_in_dialog = false;
            self.pending_confirmation = None;
            self.confirm_presence.force_close();
        }
        let action = self.pending_confirmation.clone()?;
        let title = action.title();
        let body = action.body();
        let detail = action.detail();
        let restore_running =
            self.restore_in_dialog && matches!(action, DestructiveAction::RestoreBackup { .. });
        let confirm_label = if restore_running {
            "Restoring…".to_string()
        } else {
            action.confirm_label()
        };
        let confirm_icon = action.confirm_icon();
        let typed_word = action.typed_confirmation_word();
        let typed_ok = typed_word.is_none_or(|word| {
            self.confirm_input
                .read(cx)
                .text()
                .trim()
                .eq_ignore_ascii_case(word)
        });
        let accept_ok = typed_ok && !restore_running;
        let accept = widgets::danger_button_with_loading_icon(
            "confirm.accept",
            confirm_label,
            restore_running,
            confirm_icon,
        )
        .aria_disabled(!accept_ok)
        .opacity(if accept_ok { 1.0 } else { 0.5 })
        .on_click(cx.listener(|view, _, window, cx| {
            view.confirm_pending_action(window, cx);
        }));
        let cancel = widgets::button("confirm.cancel", "Cancel")
            .aria_disabled(restore_running)
            .when(restore_running, |el| el.opacity(0.5))
            .track_focus(&self.confirm_cancel_focus)
            .tab_stop(true)
            .on_click(cx.listener(|view, _, window, cx| {
                view.cancel_confirmation(window, cx);
            }));
        let mut dialog = div()
            .id("confirm.dialog")
            .key_context("Dialog")
            .role(gpui::Role::Dialog)
            .aria_label(title.clone())
            .aria_modal(true)
            .accessibility_id("confirm.dialog")
            .debug_selector(|| "confirm.dialog".to_string())
            .occlude()
            .w_full()
            .max_w(px(520.0))
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .rounded(px(theme::RADIUS_XL))
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgb(theme::elevated()))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    .child(
                        widgets::icon(LucideIcon::CircleAlert)
                            .flex_none()
                            .size(px(20.0))
                            .text_color(rgb(theme::danger_text())),
                    )
                    .child(
                        div()
                            .id("confirm.title")
                            .role(gpui::Role::Heading)
                            .aria_label(title.clone())
                            .accessibility_id("confirm.title")
                            .debug_selector(|| "confirm.title".to_string())
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_normal()
                            .line_clamp(2)
                            .text_lg()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child(title),
                    )
                    .child(
                        widgets::icon_only_button("confirm.close_x", "Close dialog", LucideIcon::X)
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.cancel_confirmation(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("confirm.message")
                    .role(gpui::Role::Group)
                    .aria_label(body.clone())
                    .accessibility_id("confirm.message")
                    .debug_selector(|| "confirm.message".to_string())
                    .w_full()
                    .min_w_0()
                    .whitespace_normal()
                    .text_sm()
                    .text_color(rgb(theme::text()))
                    .child(body),
            );
        if let Some(detail) = detail {
            dialog = dialog.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::bg()))
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::text_muted()))
                    .child(detail),
            );
        }
        if restore_running {
            dialog = dialog.child(
                div()
                    .id("confirm.restore_progress")
                    .role(gpui::Role::Status)
                    .aria_label("Restoring backup")
                    .accessibility_id("confirm.restore_progress")
                    .debug_selector(|| "confirm.restore_progress".to_string())
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(crate::ui::animation::spinner::spinner(
                        "confirm.restore_progress.spinner",
                        13.0,
                        rgb(theme::accent_soft()),
                    ))
                    .child("Restoring backup…"),
            );
        }
        if let Some(word) = typed_word {
            dialog = dialog.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(format!("Type {word} to confirm this permanent action.")),
                    )
                    .child(self.confirm_input.clone()),
            );
        }
        dialog = dialog.child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(cancel)
                .child(accept),
        );
        Some(
            div()
                .id("confirm.overlay")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .bg(rgba(theme::scrim()))
                .occlude()
                .child(
                    dialog.with_animation(
                        if closing {
                            "confirm.dialog.exit"
                        } else {
                            "confirm.dialog.enter"
                        },
                        Animation::new(std::time::Duration::from_millis(if closing {
                            180
                        } else {
                            220
                        }))
                        .with_easing(gpui::ease_out_quint()),
                        move |el, delta| {
                            let value = if closing { 1.0 - delta } else { delta };
                            el.opacity(value.clamp(0.0, 1.0))
                        },
                    ),
                )
                .into_any_element(),
        )
    }

    fn render_add_video_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        use crate::ui::theme;
        let closing = self.add_video_presence.is_closing();
        let download_dir_label = format!(
            "Torrent downloads go to {}",
            self.coordinator.state().settings.download_dir.display()
        );
        div()
            .id("add_video.overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .bg(rgba(theme::scrim()))
            .occlude()
            .child(
                div()
                    .id("add_video.dialog")
                    .key_context("Dialog")
                    .role(gpui::Role::Dialog)
                    .aria_label("Add Video")
                    .aria_modal(true)
                    .accessibility_id("add_video.dialog")
                    .debug_selector(|| "add_video.dialog".to_string())
                    .occlude()
                    .w_full()
                    .max_w(px(560.0))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .rounded(px(theme::RADIUS_XL))
                    .bg(rgba(theme::glass_strong())).backdrop_blur(px(20.0))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child("Add Video"),
                            )
                            .child(
                                widgets::icon_only_button(
                                    "add_video.close",
                                    "Close Add Video dialog",
                                    LucideIcon::X,
                                )
                                .aria_disabled(self.add_video_pending.is_some())
                                .when(self.add_video_pending.is_some(), |el| el.opacity(0.5))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.close_add_video(cx);
                                })),
                            ),
                    )
                    .child(
                        div()
                            .id("add_video.intro")
                            .role(gpui::Role::Group)
                            .aria_label(
                                "Open a local video from this computer, or add a torrent to stream while it downloads.",
                            )
                            .accessibility_id("add_video.intro")
                            .debug_selector(|| "add_video.intro".to_string())
                            .text_sm()
                            .text_color(rgb(theme::text_muted()))
                            .child(
                                "Open a local video from this computer, or add a torrent to stream while it downloads.",
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                widgets::primary_button_with_icon(
                                    "add_video.open_video_file",
                                    "Open local video...",
                                    LucideIcon::FolderOpen,
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.prompt_open_file(cx);
                                })),
                            )
                            .child(
                                widgets::button_with_icon(
                                    "add_video.open_torrent_file",
                                    "Open .torrent file...",
                                    LucideIcon::FileText,
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.prompt_open_torrent_file(cx);
                                })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text_muted()))
                            .child("Or add a torrent"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().child(self.torrent_input.clone()))
                            .child(
                                widgets::button_with_icon(
                                    "add_video.paste",
                                    "Paste",
                                    LucideIcon::ClipboardPaste,
                                )
                                .on_click(
                                    cx.listener(|view, _, _, cx| view.paste_add_video_input(cx)),
                                ),
                            )
                            .child(
                                widgets::button_with_loading_icon(
                                    "add_video.submit",
                                    if self.add_video_pending.is_some() {
                                        "Adding…"
                                    } else {
                                        "Add"
                                    },
                                    self.add_video_pending.is_some(),
                                    LucideIcon::Plus,
                                    true,
                                )
                                .aria_disabled(self.add_video_pending.is_some())
                                .when(self.add_video_pending.is_some(), |el| el.opacity(0.5))
                                .on_click(
                                    cx.listener(|view, _, _, cx| view.submit_torrent_input(cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .id("add_video.download_dir")
                            .role(gpui::Role::Label)
                            .aria_label(download_dir_label.clone())
                            .accessibility_id("add_video.download_dir")
                            .debug_selector(|| "add_video.download_dir".to_string())
                            .flex()
                            .items_center()
                            .gap_2()
                            .w_full()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(widgets::icon(LucideIcon::Folder).size(px(14.0)))
                            .child(div().flex_1().min_w_0().child(download_dir_label)),
                    )
                    .when_some(self.add_video_error.clone(), |dialog, error| {
                        dialog.child(
                            div()
                                .id("add_video.error")
                                .role(gpui::Role::Status)
                                .aria_label(error.clone())
                                .accessibility_id("add_video.error")
                                .debug_selector(|| "add_video.error".to_string())
                                .flex()
                                .items_start()
                                .gap_2()
                                .w_full()
                                .text_sm()
                                .text_color(rgb(theme::danger_text()))
                                .child(
                                    widgets::icon(LucideIcon::CircleAlert)
                                        .size(px(15.0))
                                        .text_color(rgb(theme::danger_text())),
                                )
                                .child(div().flex_1().min_w_0().child(error)),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("Tip: drag and drop a .torrent or video file anywhere on the window. Press Enter to add, Escape to close."),
                    ),
            )
            .with_animation(
                if closing {
                    "add_video.dialog.exit"
                } else {
                    "add_video.dialog.enter"
                },
                Animation::new(std::time::Duration::from_millis(if closing { 180 } else { 220 }))
                    .with_easing(gpui::ease_out_quint()),
                move |el, delta| {
                    let value = if closing { 1.0 - delta } else { delta };
                    el.opacity(value.clamp(0.0, 1.0))
                },
            )
            .into_any_element()
    }

    /// Show the trust confirmation for one or more plugin URLs. Nothing is
    /// downloaded or executed until the user confirms.
    pub(crate) fn request_plugin_install_urls(&mut self, input: String, cx: &mut Context<Self>) {
        let urls = parse_plugin_urls(&input);
        if urls.is_empty() {
            self.coordinator
                .report_error("Enter one or more plugin URLs or choose a plugin file");
            cx.notify();
            return;
        }
        self.pending_plugin_install = Some(PluginInstallTarget::Urls(urls));
        self.plugin_trust_presence.open();
        cx.notify();
    }

    /// Pick a local plugin file, then show the trust confirmation.
    pub(crate) fn prompt_install_plugin_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from("Choose a search plugin (.py)")),
        });
        cx.spawn(async move |view, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = view.update(cx, |view, cx| {
                        view.pending_plugin_install = Some(PluginInstallTarget::File(path));
                        view.plugin_trust_presence.open();
                        cx.notify();
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => {
                let _ = view.update(cx, |view, cx| {
                    view.coordinator.report_error(format!(
                        "File dialog unavailable: {e}. Download the plugin and copy it into the engines folder."
                    ));
                    cx.notify();
                });
            }
            Err(_) => {}
        })
        .detach();
    }

    fn confirm_plugin_install(&mut self, cx: &mut Context<Self>) {
        self.plugin_trust_presence.force_close();
        let Some(target) = self.pending_plugin_install.take() else {
            return;
        };
        match target {
            PluginInstallTarget::Urls(urls) => {
                self.plugin_url_input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.coordinator
                    .execute(Command::SearchInstallPluginsFromUrls { urls });
            }
            PluginInstallTarget::File(path) => {
                self.coordinator
                    .execute(Command::SearchInstallPluginFromFile { path });
            }
        }
        cx.notify();
    }

    fn render_plugin_trust_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        use crate::ui::theme;
        let closing = self.plugin_trust_presence.is_closing();
        let targets: Vec<String> = match &self.pending_plugin_install {
            Some(PluginInstallTarget::Urls(urls)) => urls.clone(),
            Some(PluginInstallTarget::File(path)) => vec![path.display().to_string()],
            None => Vec::new(),
        };
        let plugin_count = targets.len();
        let plural = plugin_count > 1;
        let dialog_label = if plural {
            "Install search plugins"
        } else {
            "Install search plugin"
        };
        let title = if plural {
            format!("Install these {plugin_count} plugins?")
        } else {
            "Install this plugin?".to_string()
        };
        let confirm_label = if plural {
            "I trust these plugins - Install"
        } else {
            "I trust this plugin - Install"
        };
        div()
            .id("plugin_trust.overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .bg(rgba(theme::scrim()))
            .occlude()
            .child(
                div()
                    .id("plugin_trust.dialog")
                    .key_context("Dialog")
                    .role(gpui::Role::Dialog)
                    .aria_label(dialog_label)
                    .aria_modal(true)
                    .accessibility_id("plugin_trust.dialog")
                    .debug_selector(|| "plugin_trust.dialog".to_string())
                    .occlude()
                    .w_full()
                    .max_w(px(560.0))
                    .max_h(relative(0.9))
                    .min_h_0()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .rounded(px(theme::RADIUS_XL))
                    .bg(rgba(theme::glass_strong())).backdrop_blur(px(20.0))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child(title),
                            )
                            .child(
                                widgets::icon_only_button(
                                    "plugin_trust.close_x",
                                    "Close install dialog",
                                    LucideIcon::X,
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.close_plugin_trust(cx);
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(rgb(theme::text()))
                            .child("Search plugins are third-party Python code. Once installed, a plugin runs with your user permissions: it can read files you can read and make network requests."),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("Plugins run in a separate process with a timeout, a private working directory and a minimal environment, but that is process isolation, not a sandbox. Only continue if you trust the source."),
                    )
                    .child(
                        div()
                            .id("plugin_trust.urls")
                            .role(gpui::Role::Group)
                            .aria_label(format!(
                                "{plugin_count} plugin source{} to install",
                                if plugin_count == 1 { "" } else { "s" }
                            ))
                            .accessibility_id("plugin_trust.urls")
                            .debug_selector(|| "plugin_trust.urls".to_string())
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap_1()
                            .max_h(px(200.0))
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .px_3()
                            .py_2()
                            .rounded(px(theme::RADIUS_MD))
                            .bg(rgb(theme::bg()))
                            .text_xs()
                            .font_family(theme::FONT_MONO)
                            .text_color(rgb(theme::text_muted()))
                            .children(targets.into_iter().map(|target| {
                                div()
                                    .flex_none()
                                    .w_full()
                                    .min_w_0()
                                    .truncate()
                                    .child(target)
                            })),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                widgets::button_with_icon(
                                    "plugin_trust.cancel",
                                    "Cancel",
                                    LucideIcon::X,
                                )
                                .on_click(
                                    cx.listener(|view, _, _, cx| {
                                        view.close_plugin_trust(cx);
                                    }),
                                ),
                            )
                            .child(
                                widgets::primary_button_with_icon(
                                    "plugin_trust.confirm",
                                    confirm_label,
                                    LucideIcon::ShieldCheck,
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.confirm_plugin_install(cx);
                                })),
                            ),
                    ),
            )
            .with_animation(
                if closing {
                    "plugin_trust.dialog.exit"
                } else {
                    "plugin_trust.dialog.enter"
                },
                Animation::new(std::time::Duration::from_millis(if closing { 180 } else { 220 }))
                    .with_easing(gpui::ease_out_quint()),
                move |el, delta| {
                    let value = if closing { 1.0 - delta } else { delta };
                    el.opacity(value.clamp(0.0, 1.0))
                },
            )
            .into_any_element()
    }

    fn render_drop_overlay(&self) -> AnyElement {
        div()
            .id("dropped.overlay")
            .role(gpui::Role::Status)
            .aria_label("Drop .torrent or video to add")
            .accessibility_id("dropped.overlay")
            .debug_selector(|| "dropped.overlay".to_string())
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(crate::ui::theme::selected_bg()))
            .border_2()
            .border_color(rgb(crate::ui::theme::accent()))
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(crate::ui::theme::text()))
                    .child("Drop .torrent or video to add"),
            )
            .with_animation(
                "dropped.overlay.enter",
                Animation::new(std::time::Duration::from_millis(220))
                    .with_easing(gpui::ease_out_quint()),
                |el, delta| el.opacity(delta.clamp(0.0, 1.0)),
            )
            .into_any_element()
    }

    /// Open the global Add Video dialog and focus its input.
    pub fn open_add_video(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_video_presence.open();
        self.add_video_error = None;
        self.torrent_input
            .update(cx, |input, cx| input.set_text("", cx));
        self.torrent_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// Close the Add Video dialog without adding anything.
    pub fn close_add_video(&mut self, cx: &mut Context<Self>) {
        if self.add_video_pending.is_some() {
            return;
        }
        let Some(epoch) = self.add_video_presence.begin_close() else {
            return;
        };
        cx.notify();
        if cx.reduce_motion() {
            if self.add_video_presence.finish_close(epoch) {
                self.add_video_error = None;
                cx.notify();
            }
            return;
        }
        cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(180))
                .await;
            let _ = view.update(cx, |view, cx| {
                if view.add_video_presence.finish_close(epoch) {
                    view.add_video_error = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Close the plugin trust dialog with an exit transition when motion is on.
    fn close_plugin_trust(&mut self, cx: &mut Context<Self>) {
        let Some(epoch) = self.plugin_trust_presence.begin_close() else {
            return;
        };
        cx.notify();
        if cx.reduce_motion() {
            if self.plugin_trust_presence.finish_close(epoch) {
                self.pending_plugin_install = None;
                cx.notify();
            }
            return;
        }
        cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(180))
                .await;
            let _ = view.update(cx, |view, cx| {
                if view.plugin_trust_presence.finish_close(epoch) {
                    view.pending_plugin_install = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Close a coordinator-owned media details dialog with an exit transition.
    pub(crate) fn close_media_details_with_motion(&mut self, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.coordinator.close_media_details();
        } else {
            self.coordinator.begin_close_media_details();
        }
        cx.notify();
    }

    /// Whether the Add Video dialog is currently open.
    pub fn add_video_visible(&self) -> bool {
        self.add_video_presence.is_open()
    }

    /// Navigate between screens, guarding unsaved Settings edits with an
    /// explicit discard confirmation instead of silently dropping them.
    pub(crate) fn navigate(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if screen != Screen::Settings
            && self.coordinator.state().screen == Screen::Settings
            && self.settings_form_state(cx).dirty
        {
            self.request_confirmation(
                DestructiveAction::DiscardSettingsChanges { target: screen },
                cx,
            );
            return;
        }
        self.coordinator.navigate(screen);
        cx.notify();
    }

    /// Open Discover with the query field focused. Shared by the `Ctrl K`
    /// shortcut and the top-bar search action.
    pub(crate) fn focus_discover_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.coordinator.state().screen != Screen::Search {
            self.navigate(Screen::Search, cx);
            if self.coordinator.state().screen != Screen::Search {
                // Unsaved Settings changes are awaiting confirmation.
                return;
            }
        }
        self.profile_menu_open = false;
        self.topnav_menu_open = false;
        self.discover_filters_open = false;
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn prompt_open_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from("Open local video")),
        });
        cx.spawn(async move |view, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = view.update(cx, |view, cx| {
                        view.add_video_presence.force_close();
                        view.coordinator.execute(Command::OpenLocalFile { path });
                        cx.notify();
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => {
                let _ = view.update(cx, |view, cx| {
                    view.coordinator.report_error(format!(
                        "File dialog unavailable: {e}. Drag a file onto the window or type its path."
                    ));
                    cx.notify();
                });
            }
            Err(_) => {}
        })
        .detach();
    }

    pub(crate) fn prompt_download_dir(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from("Choose download directory")),
        });
        cx.spawn(async move |view, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = view.update(cx, |view, cx| {
                    view.settings_draft.download_dir = path.clone();
                    view.settings_download_dir.update(cx, |i, cx| {
                        i.set_text(path.to_string_lossy().to_string(), cx)
                    });
                    // Persist only the directory choice, not unrelated unsaved
                    // toggles/inputs from the settings draft.
                    let mut settings = view.coordinator.state().settings.clone();
                    settings.download_dir = path;
                    view.coordinator.execute(Command::SaveSettings { settings });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Store the key typed into a provider field, then clear the field so the
    /// secret does not linger in UI state.
    pub(crate) fn save_provider_key(
        &mut self,
        provider: crate::media::providers::ProviderId,
        cx: &mut Context<Self>,
    ) {
        if !provider.requires_key() {
            return;
        }
        let Some(input) = self.provider_key_inputs.get(&provider).cloned() else {
            return;
        };
        let key = input.read(cx).text().to_string();
        if self.coordinator.set_provider_key(provider, &key) {
            input.update(cx, |input, cx| input.set_text("", cx));
        }
        cx.notify();
    }

    /// Test the typed key when present, else the configured key. Keyless
    /// providers test their public endpoint.
    pub(crate) fn test_provider_key(
        &mut self,
        provider: crate::media::providers::ProviderId,
        cx: &mut Context<Self>,
    ) {
        let key = if provider.requires_key() {
            let typed = self
                .provider_key_inputs
                .get(&provider)
                .map(|input| input.read(cx).text().trim().to_string())
                .unwrap_or_default();
            if typed.is_empty() { None } else { Some(typed) }
        } else {
            None
        };
        self.coordinator.test_provider_key(provider, key);
        cx.notify();
    }

    /// Enable/disable a keyless provider from its Settings row.
    pub(crate) fn toggle_provider(
        &mut self,
        provider: crate::media::providers::ProviderId,
        cx: &mut Context<Self>,
    ) {
        self.coordinator.toggle_provider(provider);
        cx.notify();
    }

    pub(crate) fn remove_provider_key(
        &mut self,
        provider: crate::media::providers::ProviderId,
        cx: &mut Context<Self>,
    ) {
        if !provider.requires_key() {
            return;
        }
        if let Some(input) = self.provider_key_inputs.get(&provider).cloned() {
            input.update(cx, |input, cx| input.set_text("", cx));
        }
        self.coordinator.remove_provider_key(provider);
        cx.notify();
    }

    pub(crate) fn apply_settings_from_inputs(&mut self, cx: &mut Context<Self>) {
        let form = self.settings_form_state(cx);
        if !form.dirty {
            return;
        }
        if let Some(field) = form.validation.first() {
            // Reveal the first invalid field: open its section, drop any
            // filtering query, then focus and scroll to it on the next render.
            self.settings_category = field.category();
            if !self.settings_search_input.read(cx).text().is_empty() {
                self.settings_search_input
                    .update(cx, |input, cx| input.set_text("", cx));
            }
            self.settings_pending_focus = Some(field);
            cx.notify();
            return;
        }
        let settings = form.settings;
        self.write_settings_inputs(&settings, cx);
        self.settings_draft = settings.clone();
        self.settings_pending_focus = None;
        // Saving runs synchronously on the UI thread: it completes before the
        // next frame, reports success or failure through the notification, and
        // leaves the form dirty if persistence fails.
        self.coordinator.execute(Command::SaveSettings { settings });
        cx.notify();
    }

    pub(crate) fn toggle_debug_overlay(&mut self, cx: &mut Context<Self>) {
        #[cfg(debug_assertions)]
        {
            self.debug_overlay = !self.debug_overlay;
            log(
                "ui",
                format!("debug overlay visible={}", self.debug_overlay),
            );
            cx.notify();
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = cx;
        }
    }

    /// Shared visual for the current notification (message + Dismiss).
    fn notification_card(
        notification: &crate::core::state::Notification,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::ui::theme;
        let bg = if notification.is_error {
            rgb(theme::danger_bg())
        } else {
            rgb(theme::selected_bg())
        };
        let border = if notification.is_error {
            rgb(theme::danger_text())
        } else {
            rgb(theme::accent())
        };
        div()
            .id("notification.banner")
            .role(gpui::Role::Status)
            .aria_label(notification.message.clone())
            .accessibility_id("notification.banner")
            .debug_selector(|| "notification.banner".to_string())
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .p_3()
            .rounded(px(theme::RADIUS_LG))
            .bg(bg)
            .border_1()
            .border_color(border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(rgb(theme::text()))
                    .text_sm()
                    .child(notification.message.clone()),
            )
            .child(
                widgets::ghost_button_with_icon("notification.dismiss", "Dismiss", LucideIcon::X)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.coordinator.clear_notification();
                        view.notification_seen = None;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// Compact "return to player" chip shown on non-player screens while a
    /// stream is still loaded (Back pauses it and keeps it open).
    fn render_player_return_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::theme;
        let player = &self.coordinator.state().player;
        let paused = match player.status {
            crate::core::state::PlaybackStatus::Paused => true,
            crate::core::state::PlaybackStatus::Playing => false,
            _ => return None,
        };
        let title = player
            .source_label
            .clone()
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| "Current video".to_string());
        let text = if paused {
            format!("Paused · {title}")
        } else {
            format!("Playing · {title}")
        };
        let bar = div()
            .id("player.return_bar")
            .role(gpui::Role::Button)
            .aria_label("Return to player")
            .accessibility_id("player.return_bar")
            .debug_selector(|| "player.return_bar".to_string())
            .flex()
            .items_center()
            .gap_2()
            .max_w(px(520.0))
            .min_w_0()
            .h(px(46.0))
            .pl(px(8.0))
            .pr(px(16.0))
            .rounded_full()
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(gpui::rgba(theme::accent_alpha(0x80)))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::surface_elevated())))
            .tooltip(crate::ui::widgets::tooltip_text("Return to player"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.0))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(theme::accent()))
                    .child(
                        widgets::icon(if paused {
                            LucideIcon::Pause
                        } else {
                            LucideIcon::Play
                        })
                        .size(px(14.0))
                        .text_color(rgb(theme::ink())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .max_w(px(440.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgb(theme::text()))
                            .truncate()
                            .child(text),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("Return to player"),
                    ),
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.navigate(Screen::Player, cx);
            }));
        Some(
            div()
                .absolute()
                .bottom(px(18.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .px(px(16.0))
                .child(crate::ui::components::focusable(bar))
                .into_any_element(),
        )
    }

    /// Non-player screens reserve a band under the top nav for the current
    /// notification so it never covers the page heading, search field or
    /// primary actions. Width is capped and content shifts down while shown.
    fn render_notification_banner(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let notification = self.coordinator.state().notification.clone()?;
        Some(
            div()
                .id("notification.band")
                .w_full()
                .flex_shrink_0()
                .flex()
                .justify_center()
                .px(px(if compact { 14.0 } else { 20.0 }))
                .pt(px(12.0))
                .child(div().w_full().max_w(px(720.0)).child(
                    crate::ui::animation::transitions::notice_enter(
                        "notification.card.enter",
                        Self::notification_card(&notification, cx),
                    ),
                ))
                .into_any_element(),
        )
    }

    /// The player keeps its full-window video surface, so the notification is
    /// an overlay there; its width is clamped to the viewport.
    fn render_notification_overlay(
        &self,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let notification = self.coordinator.state().notification.clone()?;
        let width = (viewport_width - 32.0).clamp(240.0, 420.0);
        Some(
            div()
                .absolute()
                .top(px(20.0))
                .right(px(16.0))
                .w(px(width))
                .child(crate::ui::animation::transitions::notice_enter(
                    "notification.overlay.enter",
                    Self::notification_card(&notification, cx),
                ))
                .into_any_element(),
        )
    }
}

/// Whether the native video surface should be mapped. While a new video is
/// opening or the stream is buffering the old frame must not stay on screen:
/// unmap the surface so the GPUI canvas can show the current status overlay.
fn video_surface_visible(screen: Screen, status: crate::core::state::PlaybackStatus) -> bool {
    screen == Screen::Player
        && !matches!(
            status,
            crate::core::state::PlaybackStatus::Opening
                | crate::core::state::PlaybackStatus::Buffering
                | crate::core::state::PlaybackStatus::Idle
                | crate::core::state::PlaybackStatus::Failed
        )
}

/// Keep long media/torrent names from stretching the window title.
fn truncate_title_part(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(max_chars.saturating_sub(1)).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Platform window title: the current playback state, live transfer speeds and
/// the app name, e.g. "Playing · Movie | ↓ 1.2 MB/s  ↑ 200.0 KB/s | Swarmio".
fn window_title_for_state(state: &crate::core::state::AppState) -> String {
    const APP_NAME: &str = "Swarmio";
    let mut parts: Vec<String> = Vec::new();
    let player = &state.player;
    if matches!(
        player.status,
        crate::core::state::PlaybackStatus::Opening
            | crate::core::state::PlaybackStatus::Buffering
            | crate::core::state::PlaybackStatus::Playing
            | crate::core::state::PlaybackStatus::Paused
            | crate::core::state::PlaybackStatus::Seeking
    ) && let Some(label) = player
        .source_label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
    {
        let label = truncate_title_part(label, 44);
        parts.push(format!("{} · {label}", player.status.label()));
    }
    let (download_bps, upload_bps) = state.torrents.iter().fold((0u64, 0u64), |(down, up), t| {
        (
            down.saturating_add(t.stats.download_bps),
            up.saturating_add(t.stats.upload_bps),
        )
    });
    if download_bps > 0 || upload_bps > 0 {
        parts.push(format!(
            "↓ {}/s  ↑ {}/s",
            crate::core::state::format_bytes(download_bps),
            crate::core::state::format_bytes(upload_bps)
        ));
    }
    if parts.is_empty() {
        APP_NAME.to_string()
    } else {
        format!("{} | {APP_NAME}", parts.join(" | "))
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let render_started = Instant::now();
        if self.theme_override.is_none() {
            crate::ui::theme::follow_appearance(window.appearance());
        }
        let title = window_title_for_state(self.coordinator.state());
        if self.last_window_title != title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }
        if self.pending_confirmation.is_some() && self.confirm_focus_pending {
            self.confirm_focus_pending = false;
            if self
                .pending_confirmation
                .as_ref()
                .and_then(DestructiveAction::typed_confirmation_word)
                .is_some()
            {
                self.confirm_input
                    .update(cx, |input, cx| input.focus(window, cx));
            } else {
                window.focus(&self.confirm_cancel_focus, cx);
            }
        }
        self.ensure_backend(window);
        let current = self.coordinator.state().screen;
        // Fullscreen belongs to the player: leaving it for any other screen
        // restores the window instead of trapping the rest of the app there.
        if current != Screen::Player && window.is_fullscreen() {
            window.toggle_fullscreen();
            self.is_fullscreen = window.is_fullscreen();
        }
        if self.last_rendered_screen != Some(current) {
            let previous = self.last_rendered_screen;
            self.last_rendered_screen = Some(current);
            let now = Instant::now();
            if current == Screen::Player {
                self.player_menu = None;
                self.player_diagnostics_open = false;
                self.player_controls.set_menu_open(false, now);
                self.player_controls.set_pointer_over_controls(false, now);
                self.player_controls.set_focus_within(false, now);
                self.player_controls.record_activity(now);
                window.focus(&self.focus_handle, cx);
                self.coordinator.player_mut().request_software_redraw();
            } else if previous == Some(Screen::Player) {
                self.player_menu = None;
                self.player_diagnostics_open = false;
                self.player_controls.set_menu_open(false, now);
                self.player_controls.set_pointer_over_controls(false, now);
                self.player_controls.set_focus_within(false, now);
            }
        }
        let show_shell = current != Screen::Player;
        let viewport_width = window.viewport_size().width.as_f32();
        let compact_nav = crate::ui::shell::is_compact(window);
        let sidebar = if show_shell && !compact_nav {
            Some(self.render_sidebar(current, cx))
        } else {
            None
        };
        let context_bar = if show_shell {
            Some(self.render_context_bar(compact_nav, cx))
        } else {
            None
        };
        let compact = viewport_width < 720.0;
        let notification_banner = if current == Screen::Player {
            None
        } else {
            self.render_notification_banner(compact, cx)
        };
        let notification_overlay = if current == Screen::Player {
            self.render_notification_overlay(viewport_width, cx)
        } else {
            None
        };
        let player_return_bar = if current == Screen::Player {
            None
        } else {
            self.render_player_return_bar(cx)
        };
        let content: AnyElement = match current {
            Screen::Home => self.render_home(window, cx),
            Screen::Search => self.render_search(window, cx),
            Screen::SearchPlugins => self.render_search_plugins(window, cx),
            Screen::TorrentDetails => self.render_torrent_details(window, cx),
            Screen::Downloads => self.render_downloads(window, cx),
            Screen::Library => self.render_library(window, cx),
            Screen::History => self.render_history(window, cx),
            Screen::Player => self.render_player(window, cx),
            Screen::Settings => self.render_settings(window, cx),
        };

        #[cfg_attr(not(debug_assertions), allow(unused_mut))]
        let mut root = div()
            .id("app.root")
            .role(gpui::Role::Group)
            .aria_label("Swarmio")
            .accessibility_id("app.root")
            .debug_selector(|| "app.root".to_string())
            .track_focus(&self.focus_handle)
            .key_context(if current == Screen::Player {
                "App Player"
            } else {
                "App"
            })
            .on_mouse_move(cx.listener(|view, _: &gpui::MouseMoveEvent, _window, cx| {
                view.on_pointer_activity(cx)
            }))
            .on_action(cx.listener(|view, _: &TogglePlay, _window, cx| {
                view.handle_command(Command::PlaybackToggle, cx);
            }))
            .on_action(cx.listener(|view, _: &SeekBackward, _window, cx| {
                view.handle_command(Command::PlaybackSeekBy { delta: -10.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &SeekForward, _window, cx| {
                view.handle_command(Command::PlaybackSeekBy { delta: 10.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &VolumeUp, window, cx| {
                if view.coordinator.state().screen == Screen::Player
                    && view.move_player_menu_focus(false, window, cx)
                {
                    return;
                }
                view.handle_command(Command::AdjustVolume { delta: 5.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &VolumeDown, window, cx| {
                if view.coordinator.state().screen == Screen::Player
                    && view.move_player_menu_focus(true, window, cx)
                {
                    return;
                }
                view.handle_command(Command::AdjustVolume { delta: -5.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleMute, _window, cx| {
                view.handle_command(Command::ToggleMute, cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleSubtitles, _window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.toggle_player_subtitles(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &NextEpisode, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.perform_player_action(
                        PlayerAction::PlayAdjacentEpisode { forward: true },
                        window,
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|view, _: &PreviousEpisode, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.perform_player_action(
                        PlayerAction::PlayAdjacentEpisode { forward: false },
                        window,
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|view, _: &ToggleShortcuts, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.player_controls.record_activity(Instant::now());
                    view.open_player_menu(crate::ui::player::PlayerMenu::Shortcuts, window, cx);
                }
            }))
            .on_action(cx.listener(|view, _: &FocusNextControl, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.player_focus_step(true, window, cx);
                } else {
                    window.focus_next(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &FocusPreviousControl, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.player_focus_step(false, window, cx);
                } else {
                    window.focus_prev(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &ToggleFullscreen, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.player_controls.record_activity(Instant::now());
                }
                window.toggle_fullscreen();
                view.is_fullscreen = window.is_fullscreen();
                cx.notify();
            }))
            .on_action(cx.listener(|view, _: &LeaveFullscreen, window, cx| {
                if view.coordinator.state().screen == Screen::Player {
                    view.player_controls.record_activity(Instant::now());
                    if view.close_player_overlays(window, cx) {
                        return;
                    }
                }
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                view.is_fullscreen = window.is_fullscreen();
                cx.notify();
            }))
            .on_action(cx.listener(|view, _: &StopPlayback, _window, cx| {
                view.handle_command(Command::StopPlayback, cx);
            }))
            .on_action(cx.listener(|view, _: &CloseDialog, window, cx| {
                if view.coordinator.state().screen == Screen::Player
                    && view.close_player_overlays(window, cx)
                {
                    return;
                }
                if view.pending_confirmation.is_some() {
                    view.cancel_confirmation(window, cx);
                    return;
                }
                if view.pending_plugin_install.is_some() {
                    view.close_plugin_trust(cx);
                    return;
                }
                if view.profile_menu_open || view.topnav_menu_open {
                    view.profile_menu_open = false;
                    view.topnav_menu_open = false;
                    cx.notify();
                    return;
                }
                if view.discover_filters_open {
                    view.discover_filters_open = false;
                    cx.notify();
                    return;
                }
                if view.coordinator.state().search.details_item.is_some() {
                    view.close_media_details_with_motion(cx);
                    return;
                }
                let search = &mut view.coordinator.state_mut().search;
                if search.details_series_key.take().is_some() || search.details_key.take().is_some()
                {
                    cx.notify();
                    return;
                }
                if view.add_video_presence.is_open() {
                    view.close_add_video(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &ConfirmAddVideo, _window, cx| {
                if view.add_video_presence.is_open() && view.pending_confirmation.is_none() {
                    view.submit_torrent_input(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &ToggleDebugOverlay, _window, cx| {
                view.toggle_debug_overlay(cx);
            }))
            .on_action(cx.listener(|view, _: &FocusDiscoverSearch, window, cx| {
                view.focus_discover_search(window, cx);
            }))
            .on_drag_move::<ExternalPaths>(cx.listener(
                |view, _: &DragMoveEvent<ExternalPaths>, _window, cx| {
                    if !view.drag_overlay {
                        view.drag_overlay = true;
                        cx.notify();
                    }
                },
            ))
            .on_file_drop_exit(cx.listener(|view, _: &FileDropEvent, _window, cx| {
                if view.drag_overlay {
                    view.drag_overlay = false;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|view, paths: &ExternalPaths, _window, cx| {
                view.handle_dropped_paths(paths.paths(), cx);
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(crate::ui::theme::bg()))
            // Soft neutral ambient washes behind the glass surfaces. Both span
            // the whole window and fade fully to transparent.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .bg(gpui::linear_gradient(
                                180.0,
                                gpui::linear_color_stop(
                                    gpui::rgba(crate::ui::theme::ambient_wash()),
                                    0.0,
                                ),
                                gpui::linear_color_stop(gpui::rgba(0x00000000), 0.5),
                            )),
                    )
                    .child(div().absolute().top_0().left_0().size_full().bg(
                        gpui::linear_gradient(
                            0.0,
                            gpui::linear_color_stop(
                                gpui::rgba(crate::ui::theme::ambient_wash()),
                                0.0,
                            ),
                            gpui::linear_color_stop(gpui::rgba(0x00000000), 0.45),
                        ),
                    )),
            )
            .text_color(rgb(crate::ui::theme::text()))
            .font_family(crate::ui::theme::FONT_UI)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when_some(sidebar, |row, rail| row.child(rail))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .when_some(context_bar, |col, bar| col.child(bar))
                            .when_some(notification_banner, |col, banner| col.child(banner))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .when(current != Screen::Player, |el| el.items_center())
                                    .child(
                                        div().flex().flex_col().flex_1().min_h_0().w_full().child(
                                            div()
                                                .flex_1()
                                                .min_h_0()
                                                .w_full()
                                                .child(content)
                                                .with_animation(
                                                    format!("screen.enter.{}", current.as_str()),
                                                    Animation::new(
                                                        std::time::Duration::from_millis(300),
                                                    )
                                                    .with_easing(gpui::ease_out_quint()),
                                                    move |el, delta| {
                                                        el.opacity(delta.clamp(0.0, 1.0))
                                                    },
                                                ),
                                        ),
                                    ),
                            ),
                    ),
            )
            .when_some(notification_overlay, |root, notif| root.child(notif))
            .when_some(player_return_bar, |root, bar| root.child(bar));
        if self.profile_menu_open {
            root = root.child(self.render_profile_menu(cx));
        }
        if self.topnav_menu_open && compact_nav {
            root = root.child(self.render_compact_nav_menu(current, cx));
        }
        if self.add_video_presence.is_open() {
            root = root.child(self.render_add_video_dialog(cx));
        }
        if self.pending_plugin_install.is_some() && self.plugin_trust_presence.is_open() {
            root = root.child(self.render_plugin_trust_dialog(cx));
        }
        if let Some(dialog) = self.render_media_details_overlay(cx) {
            root = root.child(dialog);
        }
        if self.confirm_presence.is_open()
            && let Some(dialog) = self.render_confirmation_dialog(cx)
        {
            root = root.child(dialog);
        }
        if self.drag_overlay {
            root = root.child(self.render_drop_overlay());
        }
        #[cfg(debug_assertions)]
        if self.debug_overlay {
            root = root.child(crate::ui::debug_overlay::render_debug_overlay(
                window,
                current.as_str(),
            ));
        }
        crate::perf::frame(
            current.as_str(),
            self.coordinator.state().player.status.label(),
            render_started.elapsed(),
        );
        crate::perf::maybe_report(window, cx);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PendingAddVideo, find_pending_add_video, parse_plugin_urls, video_surface_visible,
    };
    use crate::core::state::{DownloadStats, PlaybackStatus, Screen, TorrentStatus, TorrentView};

    #[test]
    fn native_surface_hides_while_opening_or_buffering() {
        assert!(!video_surface_visible(
            Screen::Player,
            PlaybackStatus::Opening
        ));
        assert!(!video_surface_visible(
            Screen::Player,
            PlaybackStatus::Buffering
        ));
        assert!(!video_surface_visible(Screen::Player, PlaybackStatus::Idle));
        assert!(!video_surface_visible(
            Screen::Player,
            PlaybackStatus::Failed
        ));
        assert!(video_surface_visible(
            Screen::Player,
            PlaybackStatus::Playing
        ));
        assert!(video_surface_visible(
            Screen::Player,
            PlaybackStatus::Paused
        ));
        assert!(!video_surface_visible(
            Screen::Library,
            PlaybackStatus::Playing
        ));
    }

    #[test]
    fn add_video_pending_tracks_the_resolved_torrent_by_source_reference() {
        let reference = "magnet:?xt=urn:btih:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let pending = PendingAddVideo {
            provisional_id: "req-1".to_string(),
            reference: reference.to_string(),
        };
        let resolved = TorrentView {
            id: "a".repeat(40),
            info_hash: "a".repeat(40),
            name: "Resolved".to_string(),
            source_reference: reference.to_string(),
            source_engine: None,
            download_dir: std::path::PathBuf::from("/tmp"),
            status: TorrentStatus::Paused,
            priority: 0,
            files: Vec::new(),
            selected_file: None,
            stats: DownloadStats::default(),
            error: None,
            added_at: 0,
            updated_at: 0,
        };
        assert!(
            find_pending_add_video(std::slice::from_ref(&resolved), &pending).is_some(),
            "metadata resolution replaces the provisional id with the info hash"
        );
    }

    #[test]
    fn plugin_urls_parse_commas_newlines_and_duplicates() {
        assert_eq!(
            parse_plugin_urls(
                "https://a.example/one.py, https://b.example/two.py\nhttps://c.example/three.py\r\n\n"
            ),
            vec![
                "https://a.example/one.py".to_string(),
                "https://b.example/two.py".to_string(),
                "https://c.example/three.py".to_string(),
            ]
        );
        assert_eq!(
            parse_plugin_urls("https://a.example/one.py,,https://a.example/one.py"),
            vec!["https://a.example/one.py".to_string()]
        );
        assert!(parse_plugin_urls("  ,\n\r\n").is_empty());
    }
}
