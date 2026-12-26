//! Metadata registry for stable UI component IDs.
//!
//! IDs are hierarchical dot-separated paths (`screen.region.element`) and are
//! the contract used by the debug bridge, the debug overlay and automated UI
//! tests. Only components annotated with an ID and an accessibility role
//! appear in the GPUI accessibility tree; arbitrary raw GPUI elements remain
//! uninspectable by design.

use serde::Serialize;

/// A documented UI component.
#[derive(Clone, Debug, Serialize)]
pub struct ComponentMetadata {
    pub id: String,
    pub component_type: String,
    pub screen: &'static str,
    pub description: String,
    pub shortcut: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub struct ComponentSpec {
    pub id: &'static str,
    pub component_type: &'static str,
    pub screen: &'static str,
    pub description: &'static str,
    pub shortcut: Option<&'static str>,
}

/// Every fixed component ID exposed by the UI. Dynamic list-item IDs are
/// documented by pattern in [`lookup`] and in `docs/DEBUG_BRIDGE.md`.
pub const STATIC_COMPONENTS: &[ComponentSpec] = &[
    ComponentSpec {
        id: "app.root",
        component_type: "container",
        screen: "*",
        description: "Application root and keyboard focus holder",
        shortcut: None,
    },
    ComponentSpec {
        id: "dropped.overlay",
        component_type: "overlay",
        screen: "*",
        description: "Drag-and-drop overlay shown while files are dragged over the window",
        shortcut: None,
    },
    ComponentSpec {
        id: "shell.sidebar",
        component_type: "navigation",
        screen: "*",
        description: "Persistent left navigation rail (232 px expanded, 64 px collapsed)",
        shortcut: None,
    },
    ComponentSpec {
        id: "shell.sidebar_toggle",
        component_type: "button",
        screen: "*",
        description: "Collapse or expand the left navigation rail",
        shortcut: None,
    },
    ComponentSpec {
        id: "shell.identity",
        component_type: "container",
        screen: "*",
        description: "Application identity block at the top of the sidebar",
        shortcut: None,
    },
    ComponentSpec {
        id: "shell.context_bar",
        component_type: "container",
        screen: "*",
        description: "52 px workspace context bar holding the global actions",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.menu_scrim",
        component_type: "overlay",
        screen: "*",
        description: "Scrim behind the compact navigation drawer",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.search",
        component_type: "button",
        screen: "*",
        description: "Open Discover search from the context bar",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.theme",
        component_type: "button",
        screen: "*",
        description: "Toggle between the light and dark themes",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.profile",
        component_type: "button",
        screen: "*",
        description: "Open the local profile menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.profile_menu",
        component_type: "menu",
        screen: "*",
        description: "Local profile menu with local account info and app version",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.menu",
        component_type: "button",
        screen: "*",
        description: "Toggle the compact navigation menu on narrow windows",
        shortcut: None,
    },
    ComponentSpec {
        id: "topnav.menu_panel",
        component_type: "menu",
        screen: "*",
        description: "Compact navigation menu panel",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.home",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Home",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.library",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Library",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.downloads",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Downloads",
        shortcut: None,
    },
    ComponentSpec {
        id: "shell.add_video",
        component_type: "button",
        screen: "*",
        description: "Primary Add Video action in the top navigation bar (shows + Add on compact widths)",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.dialog",
        component_type: "dialog",
        screen: "*",
        description: "Add Video dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.intro",
        component_type: "label",
        screen: "*",
        description: "Add Video dialog introduction leading with local video",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.input",
        component_type: "text_input",
        screen: "*",
        description: "Magnet, .torrent path or URL input",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.paste",
        component_type: "button",
        screen: "home",
        description: "Paste the clipboard text into the Add Video input",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.submit",
        component_type: "button",
        screen: "*",
        description: "Submit the Add Video input",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.close",
        component_type: "button",
        screen: "*",
        description: "Close the Add Video dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.open_video_file",
        component_type: "button",
        screen: "*",
        description: "Primary open-local-video action in the Add Video dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.open_torrent_file",
        component_type: "button",
        screen: "*",
        description: "Open a .torrent file from the Add Video dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "add_video.download_dir",
        component_type: "label",
        screen: "*",
        description: "Shows where torrent downloads will be saved",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.history",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to History",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.settings",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "notification.banner",
        component_type: "notification",
        screen: "*",
        description: "Current notice or error banner",
        shortcut: None,
    },
    ComponentSpec {
        id: "notification.dismiss",
        component_type: "button",
        screen: "*",
        description: "Dismiss the current notification",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.screen",
        component_type: "screen",
        screen: "home",
        description: "Home screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.add_video",
        component_type: "button",
        screen: "home",
        description: "Open the Add Video dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.empty",
        component_type: "empty_state",
        screen: "home",
        description: "Guided empty state for new users",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.open_video_file",
        component_type: "button",
        screen: "home",
        description: "Open a local video file from the Home header",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.empty_open_video",
        component_type: "button",
        screen: "home",
        description: "Open a local video file from the empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.empty_open_torrent",
        component_type: "button",
        screen: "home",
        description: "Open a .torrent file from the empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.continue_hero",
        component_type: "hero",
        screen: "home",
        description: "Continue watching hero for the most recent playback",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.hero.resume",
        component_type: "button",
        screen: "home",
        description: "Resume the most recent video",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.hero.badge",
        component_type: "label",
        screen: "home",
        description: "Continue watching eyebrow label",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.hero.title",
        component_type: "heading",
        screen: "home",
        description: "Cleaned title of the most recent playback",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.hero.file",
        component_type: "label",
        screen: "home",
        description: "Secondary file name of the most recent playback",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.hero.last_played",
        component_type: "label",
        screen: "home",
        description: "Position and human-readable last played date",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.section.downloading",
        component_type: "section",
        screen: "home",
        description: "Downloading / preparing section",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.section.recent",
        component_type: "section",
        screen: "home",
        description: "Recently watched section",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.section.library",
        component_type: "section",
        screen: "home",
        description: "In your library section",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.shelf.recent",
        component_type: "container",
        screen: "home",
        description: "Horizontally scrollable Recently watched carousel",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.shelf.library",
        component_type: "container",
        screen: "home",
        description: "Horizontally scrollable In your library carousel",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.history_see_all",
        component_type: "button",
        screen: "home",
        description: "Open the full History screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.go_downloads",
        component_type: "button",
        screen: "home",
        description: "Open Downloads screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.go_library",
        component_type: "button",
        screen: "home",
        description: "Open Library screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.screen",
        component_type: "screen",
        screen: "torrent_details",
        description: "Torrent details screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.home",
        component_type: "button",
        screen: "torrent_details",
        description: "Go to Home when no torrent is selected",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.back",
        component_type: "button",
        screen: "torrent_details",
        description: "Back to Downloads from torrent details",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.summary",
        component_type: "label",
        screen: "torrent_details",
        description: "Plain-language torrent file and selection summary",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.resolving",
        component_type: "group",
        screen: "torrent_details",
        description: "Resolving metadata card",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.resolving_note",
        component_type: "status",
        screen: "torrent_details",
        description: "Explanation of what happens after metadata resolves",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.cancel_resolve",
        component_type: "button",
        screen: "torrent_details",
        description: "Cancel metadata resolution and remove the pending torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.start",
        component_type: "button",
        screen: "torrent_details",
        description: "Download only the ticked files",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.pause",
        component_type: "button",
        screen: "torrent_details",
        description: "Pause active torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.resume",
        component_type: "button",
        screen: "torrent_details",
        description: "Resume paused or failed torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.play",
        component_type: "button",
        screen: "torrent_details",
        description: "Play now: stream the video marked as the header Play target",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.retry",
        component_type: "button",
        screen: "torrent_details",
        description: "Retry failed torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.remove_keep",
        component_type: "button",
        screen: "torrent_details",
        description: "Remove torrent and keep files",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.remove_delete",
        component_type: "button",
        screen: "torrent_details",
        description: "Remove torrent and delete files",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.section.videos",
        component_type: "section",
        screen: "torrent_details",
        description: "Video file selection section",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.selection_hint",
        component_type: "status",
        screen: "torrent_details",
        description: "Explains how to tick files and start downloading or playing",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.toggle_other_files",
        component_type: "button",
        screen: "torrent_details",
        description: "Show or hide non-video files",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.toggle_technical",
        component_type: "button",
        screen: "torrent_details",
        description: "Show or hide technical details",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.select_all_videos",
        component_type: "button",
        screen: "torrent_details",
        description: "Select every video file in the torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "details.deselect_all_videos",
        component_type: "button",
        screen: "torrent_details",
        description: "Deselect every file in the torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.empty",
        component_type: "empty_state",
        screen: "downloads",
        description: "Guided empty state for Downloads",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.empty_add_video",
        component_type: "button",
        screen: "downloads",
        description: "Add Video from the Downloads empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.density.comfortable",
        component_type: "chip",
        screen: "downloads",
        description: "Show comfortable download rows with thumbnails and details",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.density.compact",
        component_type: "chip",
        screen: "downloads",
        description: "Show compact download rows without thumbnails",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.screen",
        component_type: "screen",
        screen: "downloads",
        description: "Downloads screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.screen",
        component_type: "screen",
        screen: "library",
        description: "Library screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.torrents",
        component_type: "section",
        screen: "library",
        description: "Other torrents without media and the raw torrents disclosure",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.local",
        component_type: "section",
        screen: "library",
        description: "Local files library section",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.raw_torrents",
        component_type: "container",
        screen: "library",
        description: "Collapsible raw torrent rows for torrents already shown as media",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.raw_torrents.toggle",
        component_type: "button",
        screen: "library",
        description: "Show or hide raw torrent rows represented by media cards",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.filter.all",
        component_type: "filter_chip",
        screen: "library",
        description: "Show all media categories",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.source.all",
        component_type: "filter_chip",
        screen: "library",
        description: "Show media, torrents and local files",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.source.torrents",
        component_type: "filter_chip",
        screen: "library",
        description: "Show only torrent-backed library content",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.source.local",
        component_type: "filter_chip",
        screen: "library",
        description: "Show only the local files section",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.sort.recent",
        component_type: "filter_chip",
        screen: "library",
        description: "Sort library cards by recently added",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.sort.name",
        component_type: "filter_chip",
        screen: "library",
        description: "Sort library cards by name",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.sort.size",
        component_type: "filter_chip",
        screen: "library",
        description: "Sort library cards by size, largest first",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.screen",
        component_type: "screen",
        screen: "history",
        description: "History screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.heading",
        component_type: "heading",
        screen: "history",
        description: "History page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.list_heading",
        component_type: "heading",
        screen: "history",
        description: "Watch history list heading",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.browse_library",
        component_type: "button",
        screen: "history",
        description: "Browse Library when history is empty",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.clear",
        component_type: "button",
        screen: "history",
        description: "Clear all playback history entries",
        shortcut: None,
    },
    ComponentSpec {
        id: "history.open_library",
        component_type: "button",
        screen: "history",
        description: "Open Library screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.screen",
        component_type: "screen",
        screen: "player",
        description: "Cinematic player screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.video_canvas",
        component_type: "group",
        screen: "player",
        description: "Video canvas with aspect-preserving playback frames",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.top_overlay",
        component_type: "group",
        screen: "player",
        description: "Translucent top overlay with back control, title and more menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.title",
        component_type: "group",
        screen: "player",
        description: "Media title and episode/year/quality metadata",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.back",
        component_type: "button",
        screen: "player",
        description: "Leave the player and stop playback",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.more",
        component_type: "button",
        screen: "player",
        description: "Open the player more-options menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.shortcuts",
        component_type: "button",
        screen: "player",
        description: "Open the keyboard shortcuts cheat sheet",
        shortcut: Some("?"),
    },
    ComponentSpec {
        id: "player.bottom_overlay",
        component_type: "group",
        screen: "player",
        description: "Bottom playback overlay with seek, transport and menus",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.seek_bar",
        component_type: "slider",
        screen: "player",
        description: "Interactive playback position slider",
        shortcut: Some("left/right"),
    },
    ComponentSpec {
        id: "player.time",
        component_type: "status",
        screen: "player",
        description: "Current playback time and total duration",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.status",
        component_type: "status",
        screen: "player",
        description: "Accessible playback status (available when overlays hide)",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.torrent_progress",
        component_type: "status",
        screen: "player",
        description: "Subtle torrent streaming progress in the top overlay",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.torrent_network",
        component_type: "status",
        screen: "player",
        description: "Peer connections and transfer speeds while streaming",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.back_10",
        component_type: "button",
        screen: "player",
        description: "Seek backward 10 seconds",
        shortcut: Some("left"),
    },
    ComponentSpec {
        id: "player.play_pause",
        component_type: "button",
        screen: "player",
        description: "Prominent play/pause or replay control",
        shortcut: Some("space"),
    },
    ComponentSpec {
        id: "player.forward_10",
        component_type: "button",
        screen: "player",
        description: "Seek forward 10 seconds",
        shortcut: Some("right"),
    },
    ComponentSpec {
        id: "player.stop",
        component_type: "button",
        screen: "player",
        description: "Stop playback from the more menu",
        shortcut: Some("s"),
    },
    ComponentSpec {
        id: "player.mute",
        component_type: "button",
        screen: "player",
        description: "Toggle mute",
        shortcut: Some("m"),
    },
    ComponentSpec {
        id: "player.volume_slider",
        component_type: "slider",
        screen: "player",
        description: "Interactive volume slider (keyboard up/down adjusts volume)",
        shortcut: Some("up/down"),
    },
    ComponentSpec {
        id: "player.fullscreen",
        component_type: "button",
        screen: "player",
        description: "Enter or exit fullscreen",
        shortcut: Some("f"),
    },
    ComponentSpec {
        id: "player.speed",
        component_type: "button",
        screen: "player",
        description: "Open the playback speed menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.subtitles",
        component_type: "button",
        screen: "player",
        description: "Open the subtitles menu",
        shortcut: Some("c"),
    },
    ComponentSpec {
        id: "player.audio",
        component_type: "button",
        screen: "player",
        description: "Open the audio track menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.settings",
        component_type: "button",
        screen: "player",
        description: "Open the playback settings menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.menu",
        component_type: "menu",
        screen: "player",
        description: "Active player popover menu (subtitles, audio, speed, settings or more)",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.subtitle.off",
        component_type: "button",
        screen: "player",
        description: "Disable subtitles",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.more.settings",
        component_type: "button",
        screen: "player",
        description: "Open playback settings from the more menu",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.more.diagnostics",
        component_type: "button",
        screen: "player",
        description: "Toggle the optional diagnostics panel",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.more.shortcuts",
        component_type: "menuitem",
        screen: "player",
        description: "Open the keyboard shortcuts cheat sheet from the more menu",
        shortcut: Some("?"),
    },
    ComponentSpec {
        id: "player.shortcuts.close",
        component_type: "menuitem",
        screen: "player",
        description: "Close the keyboard shortcuts cheat sheet",
        shortcut: Some("escape"),
    },
    ComponentSpec {
        id: "player.menu.close",
        component_type: "button",
        screen: "player",
        description: "Close the open player menu",
        shortcut: Some("escape"),
    },
    ComponentSpec {
        id: "player.diagnostics",
        component_type: "group",
        screen: "player",
        description: "Optional technical diagnostics panel",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.diagnostics.close",
        component_type: "button",
        screen: "player",
        description: "Close the diagnostics panel",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.diagnostics.media",
        component_type: "group",
        screen: "player",
        description: "Technical media classification summary in diagnostics",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.media_info",
        component_type: "group",
        screen: "player",
        description: "Poster, title and metadata shown in settings video information",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_delay_minus",
        component_type: "button",
        screen: "player",
        description: "Decrease subtitle delay",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_delay_label",
        component_type: "status",
        screen: "player",
        description: "Subtitle delay value",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_delay_plus",
        component_type: "button",
        screen: "player",
        description: "Increase subtitle delay",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_size_down",
        component_type: "button",
        screen: "player",
        description: "Decrease subtitle font size",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_size_label",
        component_type: "status",
        screen: "player",
        description: "Subtitle font size value",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.sub_size_up",
        component_type: "button",
        screen: "player",
        description: "Increase subtitle font size",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.diagnostics.body",
        component_type: "container",
        screen: "player",
        description: "Scrollable diagnostics content",
        shortcut: None,
    },
    ComponentSpec {
        id: "player.state_overlay",
        component_type: "status",
        screen: "player",
        description: "Opening, buffering, seeking, finished or error state on the canvas",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.screen",
        component_type: "screen",
        screen: "settings",
        description: "Settings screen root",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.downloads",
        component_type: "section",
        screen: "settings",
        description: "Downloads settings section (download folder, concurrency, resume on start)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.network",
        component_type: "section",
        screen: "settings",
        description: "Network settings section (speed limits)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.appearance",
        component_type: "section",
        screen: "settings",
        description: "Appearance settings section (System, Dark or Light theme)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.playback",
        component_type: "section",
        screen: "settings",
        description: "Playback settings section (restore position, autoplay)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.data",
        component_type: "section",
        screen: "settings",
        description: "Backup & Restore section (back up, restore or clear the library)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.backup.create",
        component_type: "button",
        screen: "settings",
        description: "Back up library and plugins to a .swarmiobackup file",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.backup.restore",
        component_type: "button",
        screen: "settings",
        description: "Restore the library and plugins from a .swarmiobackup file",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.clear_library",
        component_type: "button",
        screen: "settings",
        description: "Clear all media items, history and torrents from Home and Library",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.about",
        component_type: "section",
        screen: "settings",
        description: "About section (version and licence)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.download_dir_input",
        component_type: "text_input",
        screen: "settings",
        description: "Download directory input",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.choose_dir",
        component_type: "button",
        screen: "settings",
        description: "Choose download directory",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.max_concurrent_input",
        component_type: "text_input",
        screen: "settings",
        description: "Maximum concurrent downloads input",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.dl_limit_input",
        component_type: "text_input",
        screen: "settings",
        description: "Download speed limit input",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.ul_limit_input",
        component_type: "text_input",
        screen: "settings",
        description: "Upload speed limit input",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.auto_downloads_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Automatic playback download priority toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.low_limit_input",
        component_type: "text_input",
        screen: "settings",
        description: "Low-priority download limit input",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.resume_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Resume downloads on start toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.theme.system",
        component_type: "button",
        screen: "settings",
        description: "Follow the desktop appearance",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.theme.dark",
        component_type: "button",
        screen: "settings",
        description: "Use the dark theme",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.theme.light",
        component_type: "button",
        screen: "settings",
        description: "Use the light theme",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.restore_pos_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Restore playback position toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.autoplay_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Autoplay on open toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.search",
        component_type: "group",
        screen: "settings",
        description: "Search settings group",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.plugin_auto_update_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Automatic search plugin updates toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.plugin_auto_disable_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Automatic disabling of unreliable search plugins toggle",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.manage_plugins",
        component_type: "button",
        screen: "settings",
        description: "Open the search plugin manager",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.save",
        component_type: "button",
        screen: "settings",
        description: "Save settings (disabled when nothing changed)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.unsaved_indicator",
        component_type: "status",
        screen: "settings",
        description: "Unsaved Settings changes indicator",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.search",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Search",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.screen",
        component_type: "container",
        screen: "search",
        description: "Discover screen: search, categories and media result grid",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.heading",
        component_type: "text",
        screen: "search",
        description: "Discover page heading",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.subtitle",
        component_type: "text",
        screen: "search",
        description: "Discover page subtitle",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.categories",
        component_type: "navigation",
        screen: "search",
        description: "Horizontal Discover category navigation",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.filters_toggle",
        component_type: "button",
        screen: "search",
        description: "Open or collapse the Discover advanced filter drawer",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.filters_panel",
        component_type: "container",
        screen: "search",
        description: "Collapsible Discover advanced filter drawer",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.filters_reset",
        component_type: "button",
        screen: "search",
        description: "Reset Discover advanced filters to their defaults",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.filters_close",
        component_type: "button",
        screen: "search",
        description: "Close the Discover advanced filter drawer",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.video_only",
        component_type: "toggle",
        screen: "search",
        description: "Show only confirmed and checking video torrents",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.video_only_note",
        component_type: "label",
        screen: "search",
        description: "Explains what the Video torrents only toggle hides",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.empty_initial",
        component_type: "empty_state",
        screen: "search",
        description: "Discover guidance before the first search",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.checking",
        component_type: "empty_state",
        screen: "search",
        description: "Discover inspecting result video contents",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.no_sources",
        component_type: "empty_state",
        screen: "search",
        description: "All installed search plugins are disabled",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.results_grid",
        component_type: "container",
        screen: "search",
        description: "Virtualized Discover result list",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.skeleton_grid",
        component_type: "container",
        screen: "search",
        description: "Loading skeleton rows while a search runs",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.status_bar",
        component_type: "container",
        screen: "search",
        description: "Compact Discover summary, failed sources and action hint row",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.source_filter_input",
        component_type: "text_input",
        screen: "search",
        description: "Filter installed search sources when many plugins are enabled",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.source_filter_count",
        component_type: "status",
        screen: "search",
        description: "Count of sources matching the source filter",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.engine.list",
        component_type: "container",
        screen: "search",
        description: "Bounded scrollable list of matching search sources",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.engine.no_match",
        component_type: "status",
        screen: "search",
        description: "No search sources match the source filter",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.runtime_error",
        component_type: "status",
        screen: "search",
        description: "Search runtime unavailable error",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.manage_plugins",
        component_type: "button",
        screen: "search",
        description: "Open the search plugin manager",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.query_input",
        component_type: "input",
        screen: "search",
        description: "Search query input",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.submit",
        component_type: "button",
        screen: "search",
        description: "Run the search across enabled plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.cancel",
        component_type: "button",
        screen: "search",
        description: "Cancel the running search",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.engine.all",
        component_type: "chip",
        screen: "search",
        description: "Search every enabled plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.empty_plugins",
        component_type: "empty_state",
        screen: "search",
        description: "No search plugins installed yet",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.empty_manage_plugins",
        component_type: "button",
        screen: "search",
        description: "Open plugin management from the empty search screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.no_results",
        component_type: "empty_state",
        screen: "search",
        description: "Search returned no results",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.screen",
        component_type: "container",
        screen: "search_plugins",
        description: "Search plugin management screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.back",
        component_type: "button",
        screen: "search_plugins",
        description: "Back to the search screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.open_search",
        component_type: "button",
        screen: "search_plugins",
        description: "Open the search screen",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.refresh",
        component_type: "button",
        screen: "search_plugins",
        description: "Re-check installed plugins with the search runtime",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.check_updates",
        component_type: "button",
        screen: "search_plugins",
        description: "Check URL-installed search plugins for updates and install changes",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.trust_warning",
        component_type: "status",
        screen: "search_plugins",
        description: "Third-party code warning for search plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.url_input",
        component_type: "input",
        screen: "search_plugins",
        description: "Direct plugin source URL input",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.install_url",
        component_type: "button",
        screen: "search_plugins",
        description: "Install plugins from comma or newline separated URLs (asks for trust confirmation)",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.install_file",
        component_type: "button",
        screen: "search_plugins",
        description: "Pick a local plugin .py file to install",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.empty",
        component_type: "empty_state",
        screen: "search_plugins",
        description: "No plugins installed",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.message",
        component_type: "status",
        screen: "search_plugins",
        description: "Result of the last plugin management action",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.progress",
        component_type: "status",
        screen: "search_plugins",
        description: "Live progress while one or more plugins are installing",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugin_trust.dialog",
        component_type: "dialog",
        screen: "*",
        description: "Trust confirmation before installing a search plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugin_trust.urls",
        component_type: "container",
        screen: "*",
        description: "Scrollable list of plugin URLs or files awaiting trust confirmation",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugin_trust.cancel",
        component_type: "button",
        screen: "*",
        description: "Cancel the plugin install",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugin_trust.close_x",
        component_type: "button",
        screen: "*",
        description: "Close the plugin install dialog from its header",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugin_trust.confirm",
        component_type: "button",
        screen: "*",
        description: "Confirm trust and install the plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.overlay",
        component_type: "overlay",
        screen: "*",
        description: "Modal overlay for destructive action confirmation",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.dialog",
        component_type: "dialog",
        screen: "*",
        description: "Confirmation dialog before a destructive or hard-to-reverse action",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.title",
        component_type: "heading",
        screen: "*",
        description: "Title naming the destructive action awaiting confirmation",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.message",
        component_type: "group",
        screen: "*",
        description: "Consequences of the destructive action awaiting confirmation",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.input",
        component_type: "text_input",
        screen: "*",
        description: "Confirmation word required for permanent high-impact actions",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.cancel",
        component_type: "button",
        screen: "*",
        description: "Cancel the destructive action and close the confirmation dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.close_x",
        component_type: "button",
        screen: "*",
        description: "Close the confirmation dialog from its header",
        shortcut: None,
    },
    ComponentSpec {
        id: "confirm.accept",
        component_type: "button",
        screen: "*",
        description: "Confirm and perform the destructive action",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.source_count",
        component_type: "status",
        screen: "search",
        description: "Enabled Discover source count in plain language",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.inspect_progress",
        component_type: "status",
        screen: "search",
        description: "Plain-language Discover search and video inspection summary",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.results_hint",
        component_type: "status",
        screen: "search",
        description: "Explains the difference between Play now and Add to library",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.show_more",
        component_type: "button",
        screen: "search",
        description: "Compact action in the status strip to reveal the next page of Discover results",
        shortcut: None,
    },
    ComponentSpec {
        id: "search.not_checked",
        component_type: "empty_state",
        screen: "search",
        description: "Discover results still waiting to be checked",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.media",
        component_type: "container",
        screen: "library",
        description: "Media library organized by movie and series",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.series",
        component_type: "container",
        screen: "library",
        description: "TV shows and anime grouped by season",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.other",
        component_type: "container",
        screen: "library",
        description: "Other videos",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.dialog",
        component_type: "dialog",
        screen: "library",
        description: "Media item details dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.play",
        component_type: "button",
        screen: "library",
        description: "Play the media item",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.delete",
        component_type: "button",
        screen: "library",
        description: "Remove the media item from the library",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.close",
        component_type: "button",
        screen: "library",
        description: "Close the media details dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.close_x",
        component_type: "button",
        screen: "library",
        description: "Close the media details dialog from its header",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.poster.reset",
        component_type: "button",
        screen: "library",
        description: "Reset poster to automatic selection",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.art.refresh",
        component_type: "button",
        screen: "library",
        description: "Retry fetching artwork for the media item",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.poster.url_input",
        component_type: "text_input",
        screen: "library",
        description: "Poster image URL to download and use for the media item",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.poster.use_url",
        component_type: "button",
        screen: "library",
        description: "Download the poster URL and use it as the item poster",
        shortcut: None,
    },
    ComponentSpec {
        id: "series_details.dialog",
        component_type: "dialog",
        screen: "library",
        description: "Series seasons and episodes dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "series_details.close_x",
        component_type: "button",
        screen: "library",
        description: "Close the series episodes dialog from its header",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.dialog",
        component_type: "dialog",
        screen: "search",
        description: "Search result inspection details dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.play",
        component_type: "button",
        screen: "search",
        description: "Play or stream the confirmed torrent",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.library",
        component_type: "button",
        screen: "search",
        description: "Add the confirmed torrent to the library",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.check",
        component_type: "button",
        screen: "search",
        description: "Check a deferred result's contents",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.close",
        component_type: "button",
        screen: "search",
        description: "Close the result details dialog",
        shortcut: None,
    },
    ComponentSpec {
        id: "search_details.close_x",
        component_type: "button",
        screen: "discover",
        description: "Close the result details dialog from its header",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.content",
        component_type: "container",
        screen: "settings",
        description: "Content and subtitle settings section",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.adult_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Show adult content in Discover",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.auto_subtitles_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Auto-select subtitles",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.subtitle_lang.none",
        component_type: "chip",
        screen: "settings",
        description: "No preferred subtitle language",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.section.services",
        component_type: "section",
        screen: "settings",
        description: "Services section (metadata providers, streaming availability, cache)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.status",
        component_type: "status",
        screen: "settings",
        description: "TMDB key status",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.usage",
        component_type: "status",
        screen: "settings",
        description: "TMDB requests used today",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.last_test",
        component_type: "status",
        screen: "settings",
        description: "Result of the last TMDB key test",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.key_input",
        component_type: "text_input",
        screen: "settings",
        description: "New TMDB API key (masked, never pre-filled)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.save",
        component_type: "button",
        screen: "settings",
        description: "Save TMDB API key",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.test",
        component_type: "button",
        screen: "settings",
        description: "Test TMDB API key",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tmdb.remove",
        component_type: "button",
        screen: "settings",
        description: "Remove TMDB API key and its cache",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.status",
        component_type: "status",
        screen: "settings",
        description: "OMDb key status",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.usage",
        component_type: "status",
        screen: "settings",
        description: "OMDb requests used today",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.last_test",
        component_type: "status",
        screen: "settings",
        description: "Result of the last OMDb key test",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.key_input",
        component_type: "text_input",
        screen: "settings",
        description: "New OMDb API key (masked, never pre-filled)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.save",
        component_type: "button",
        screen: "settings",
        description: "Save OMDb API key",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.test",
        component_type: "button",
        screen: "settings",
        description: "Test OMDb API key",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.omdb.remove",
        component_type: "button",
        screen: "settings",
        description: "Remove OMDb API key and its cache",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tvmaze.status",
        component_type: "status",
        screen: "settings",
        description: "TVmaze provider status",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tvmaze.usage",
        component_type: "status",
        screen: "settings",
        description: "TVmaze requests used today",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tvmaze.last_test",
        component_type: "status",
        screen: "settings",
        description: "Result of the last TVmaze connection test",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tvmaze.toggle",
        component_type: "button",
        screen: "settings",
        description: "Enable or disable TVmaze metadata fallback",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.tvmaze.test",
        component_type: "button",
        screen: "settings",
        description: "Test TVmaze connection",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.anilist.status",
        component_type: "status",
        screen: "settings",
        description: "AniList provider status",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.anilist.usage",
        component_type: "status",
        screen: "settings",
        description: "AniList requests used today",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.anilist.last_test",
        component_type: "status",
        screen: "settings",
        description: "Result of the last AniList connection test",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.anilist.toggle",
        component_type: "button",
        screen: "settings",
        description: "Enable or disable AniList anime metadata fallback",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider.anilist.test",
        component_type: "button",
        screen: "settings",
        description: "Test AniList connection",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.availability_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Show streaming availability links (JustWatch via TMDB)",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.availability_region_input",
        component_type: "text_input",
        screen: "settings",
        description: "Two-letter region for streaming availability",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.provenance",
        component_type: "status",
        screen: "media_details",
        description: "Metadata match provenance and confidence",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.availability",
        component_type: "group",
        screen: "media_details",
        description: "Streaming availability offers and attribution",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.availability.offers",
        component_type: "status",
        screen: "media_details",
        description: "Grouped streaming offers for the selected region",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.availability.attribution",
        component_type: "status",
        screen: "media_details",
        description: "JustWatch and TMDB availability attribution",
        shortcut: None,
    },
    ComponentSpec {
        id: "media_details.availability.link",
        component_type: "button",
        screen: "media_details",
        description: "Open the TMDB watch page for availability",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider_cache",
        component_type: "group",
        screen: "settings",
        description: "Cached provider responses row",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider_cache.count",
        component_type: "status",
        screen: "settings",
        description: "Number of cached provider responses",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.provider_cache.clear",
        component_type: "button",
        screen: "settings",
        description: "Clear all cached provider responses",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.external_metadata_toggle",
        component_type: "toggle",
        screen: "settings",
        description: "Enable optional external metadata",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.video_extensions_input",
        component_type: "text_input",
        screen: "settings",
        description: "Configured video file extensions",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.heading",
        component_type: "heading",
        screen: "home",
        description: "Home page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.subtitle",
        component_type: "text",
        screen: "home",
        description: "Home page introduction",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.featured_hero",
        component_type: "container",
        screen: "home",
        description: "Featured real library item hero",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.featured.play",
        component_type: "button",
        screen: "home",
        description: "Play the featured library item",
        shortcut: None,
    },
    ComponentSpec {
        id: "home.featured.details",
        component_type: "button",
        screen: "home",
        description: "Open featured item details",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.heading",
        component_type: "heading",
        screen: "library",
        description: "Library page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.search_input",
        component_type: "input",
        screen: "library",
        description: "Search the library collection",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.view.grid",
        component_type: "button",
        screen: "library",
        description: "Show library as poster grid",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.view.list",
        component_type: "button",
        screen: "library",
        description: "Show library as list",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.filter.movies",
        component_type: "button",
        screen: "library",
        description: "Filter library to movies",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.filter.tvshows",
        component_type: "button",
        screen: "library",
        description: "Filter library to TV shows",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.filter.anime",
        component_type: "button",
        screen: "library",
        description: "Filter library to anime",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.filter.other",
        component_type: "button",
        screen: "library",
        description: "Filter library to other media",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.empty_add_video",
        component_type: "button",
        screen: "library",
        description: "Add Video from the library empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.empty_discover",
        component_type: "button",
        screen: "library",
        description: "Browse Discover from the library empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "library.section.movies",
        component_type: "container",
        screen: "library",
        description: "Movie group in the library",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.heading",
        component_type: "heading",
        screen: "downloads",
        description: "Downloads page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.add_video",
        component_type: "button",
        screen: "downloads",
        description: "Add Video from Downloads",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.slots",
        component_type: "status",
        screen: "downloads",
        description: "Download concurrency slots in use",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.all",
        component_type: "button",
        screen: "downloads",
        description: "Show all downloads",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.downloading",
        component_type: "button",
        screen: "downloads",
        description: "Show downloading transfers",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.queued",
        component_type: "button",
        screen: "downloads",
        description: "Show queued transfers",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.completed",
        component_type: "button",
        screen: "downloads",
        description: "Show completed transfers",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.paused",
        component_type: "button",
        screen: "downloads",
        description: "Show paused transfers",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter.failed",
        component_type: "button",
        screen: "downloads",
        description: "Show failed transfers",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.filter_reset",
        component_type: "button",
        screen: "downloads",
        description: "Show all downloads from a filtered empty state",
        shortcut: None,
    },
    ComponentSpec {
        id: "downloads.empty_filter",
        component_type: "container",
        screen: "downloads",
        description: "Empty state for a status filter with no matches",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.heading",
        component_type: "heading",
        screen: "plugins",
        description: "Plugins page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.setup_steps",
        component_type: "container",
        screen: "plugins",
        description: "Three-step setup hint shown when no plugin is installed",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.setup_step.1",
        component_type: "label",
        screen: "plugins",
        description: "Setup step 1: find a plugin you trust",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.setup_step.2",
        component_type: "label",
        screen: "plugins",
        description: "Setup step 2: install it from a URL or file",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.setup_step.3",
        component_type: "label",
        screen: "plugins",
        description: "Setup step 3: enable it and search in Discover",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.search_input",
        component_type: "input",
        screen: "plugins",
        description: "Search installed plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.filter.all",
        component_type: "button",
        screen: "plugins",
        description: "Show all plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.filter.enabled",
        component_type: "button",
        screen: "plugins",
        description: "Show enabled plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.filter.disabled",
        component_type: "button",
        screen: "plugins",
        description: "Show disabled plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.filter_reset",
        component_type: "button",
        screen: "plugins",
        description: "Clear plugin search and filters",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.sort.name",
        component_type: "button",
        screen: "plugins",
        description: "Sort installed plugins by name",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.sort.updated",
        component_type: "button",
        screen: "plugins",
        description: "Sort installed plugins by most recently updated",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.sort.reliability",
        component_type: "button",
        screen: "plugins",
        description: "Sort installed plugins by search reliability score",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.selection_bar",
        component_type: "container",
        screen: "plugins",
        description: "Bulk selection controls for installed plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.select_all",
        component_type: "button",
        screen: "plugins",
        description: "Select all plugin results displayed by the current search and filter",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.clear_selection",
        component_type: "button",
        screen: "plugins",
        description: "Clear every selected plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.selection_count",
        component_type: "label",
        screen: "plugins",
        description: "Number of plugins selected for bulk actions",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.bulk.enable",
        component_type: "button",
        screen: "plugins",
        description: "Enable every selected plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.bulk.disable",
        component_type: "button",
        screen: "plugins",
        description: "Disable every selected plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.bulk.remove",
        component_type: "button",
        screen: "plugins",
        description: "Remove every selected plugin",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.list",
        component_type: "container",
        screen: "plugins",
        description: "Installed plugins list",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.install_panel",
        component_type: "container",
        screen: "plugins",
        description: "Install a search plugin panel",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.runtime_error",
        component_type: "status",
        screen: "plugins",
        description: "Search runtime unavailable notice",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.no_matches",
        component_type: "container",
        screen: "plugins",
        description: "No plugins match the current filters",
        shortcut: None,
    },
    ComponentSpec {
        id: "plugins.empty_discover",
        component_type: "button",
        screen: "plugins",
        description: "Browse Discover from an empty Plugins page",
        shortcut: None,
    },
    ComponentSpec {
        id: "nav.plugins",
        component_type: "nav_item",
        screen: "*",
        description: "Navigate to Plugins",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.heading",
        component_type: "heading",
        screen: "settings",
        description: "Settings page title",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.search_input",
        component_type: "input",
        screen: "settings",
        description: "Search settings by name and description",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.all",
        component_type: "button",
        screen: "settings",
        description: "Show all settings categories",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.appearance",
        component_type: "button",
        screen: "settings",
        description: "Show appearance settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.playback",
        component_type: "button",
        screen: "settings",
        description: "Show playback settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.downloads",
        component_type: "button",
        screen: "settings",
        description: "Show download settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.network",
        component_type: "button",
        screen: "settings",
        description: "Show network settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.search",
        component_type: "button",
        screen: "settings",
        description: "Show search settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.content",
        component_type: "button",
        screen: "settings",
        description: "Show content and subtitle settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.services",
        component_type: "tab",
        screen: "settings",
        description: "Show services settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.data",
        component_type: "button",
        screen: "settings",
        description: "Show backup and restore settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.category.about",
        component_type: "button",
        screen: "settings",
        description: "Show about settings",
        shortcut: None,
    },
    ComponentSpec {
        id: "settings.no_matches",
        component_type: "container",
        screen: "settings",
        description: "No settings match the current search",
        shortcut: None,
    },
];

fn dynamic(
    id: &str,
    component_type: &str,
    screen: &'static str,
    description: &str,
) -> Option<ComponentMetadata> {
    Some(ComponentMetadata {
        id: id.to_string(),
        component_type: component_type.to_string(),
        screen,
        description: description.to_string(),
        shortcut: None,
    })
}

fn suffix_after<'a>(id: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    id.strip_prefix(prefix)?.strip_suffix(suffix)
}

fn split_prefix_between<'a>(id: &'a str, prefix: &str, middle: &str) -> Option<(&'a str, &'a str)> {
    id.strip_prefix(prefix)?.split_once(middle)
}

/// Look up metadata for a stable component ID, including dynamic list rows.
pub fn lookup(id: &str) -> Option<ComponentMetadata> {
    if let Some(spec) = STATIC_COMPONENTS.iter().find(|spec| spec.id == id) {
        return Some(ComponentMetadata {
            id: spec.id.to_string(),
            component_type: spec.component_type.to_string(),
            screen: spec.screen,
            description: spec.description.to_string(),
            shortcut: spec.shortcut,
        });
    }
    let id = id.to_string();
    if suffix_after(&id, "home.torrent.", ".details").is_some() {
        dynamic(&id, "button", "home", "Open torrent details")
    } else if suffix_after(&id, "home.torrent.", ".pause").is_some() {
        dynamic(&id, "button", "home", "Pause torrent")
    } else if suffix_after(&id, "home.torrent.", ".resume").is_some() {
        dynamic(&id, "button", "home", "Resume torrent")
    } else if suffix_after(&id, "home.torrent.", ".play").is_some() {
        dynamic(&id, "button", "home", "Play torrent")
    } else if suffix_after(&id, "home.history.", ".continue").is_some() {
        dynamic(&id, "button", "home", "Resume recent playback")
    } else if suffix_after(&id, "home.history.", ".card").is_some() {
        dynamic(&id, "card", "home", "Recently watched card")
    } else if suffix_after(&id, "home.history.", ".file").is_some() {
        dynamic(&id, "label", "home", "History card secondary file name")
    } else if suffix_after(&id, "home.history.", ".last_played").is_some() {
        dynamic(
            &id,
            "label",
            "home",
            "History card position and human-readable last played date",
        )
    } else if suffix_after(&id, "home.library.", ".card").is_some() {
        dynamic(&id, "card", "home", "Library preview card")
    } else if suffix_after(&id, "home.library.", ".details").is_some() {
        dynamic(&id, "button", "home", "Open torrent details")
    } else if suffix_after(&id, "home.library.", ".play").is_some() {
        dynamic(&id, "button", "home", "Play completed torrent")
    } else if suffix_after(&id, "home.local.", ".card").is_some() {
        dynamic(&id, "card", "home", "Local file preview card")
    } else if suffix_after(&id, "home.local.", ".play").is_some() {
        dynamic(&id, "button", "home", "Play local file")
    } else if let Some(rest) = suffix_after(&id, "details.file.", ".select") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "checkbox",
            "torrent_details",
            "Tick or untick this file for download",
        )
    } else if let Some(rest) = suffix_after(&id, "details.file.", ".play") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "torrent_details",
            "Play this video immediately",
        )
    } else if let Some(rest) = suffix_after(&id, "details.file.", ".primary") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "status",
            "torrent_details",
            "Marks the video opened by the header Play now button",
        )
    } else if let Some(rest) = suffix_after(&id, "details.file.", ".row") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "list_item", "torrent_details", "Torrent file row")
    } else if suffix_after(&id, "details.folder.", ".toggle").is_some() {
        dynamic(
            &id,
            "button",
            "torrent_details",
            "Collapse or expand torrent folder",
        )
    } else if suffix_after(&id, "details.folder.", ".select").is_some() {
        dynamic(
            &id,
            "checkbox",
            "torrent_details",
            "Tick or untick all files in this folder",
        )
    } else if suffix_after(&id, "details.folder.", ".row").is_some() {
        dynamic(&id, "list_item", "torrent_details", "Torrent folder row")
    } else if suffix_after(&id, "downloads.torrent.", ".details").is_some() {
        dynamic(&id, "button", "downloads", "Open torrent details")
    } else if suffix_after(&id, "downloads.torrent.", ".play").is_some() {
        dynamic(&id, "button", "downloads", "Play torrent")
    } else if suffix_after(&id, "downloads.torrent.", ".pause").is_some() {
        dynamic(&id, "button", "downloads", "Pause torrent")
    } else if suffix_after(&id, "downloads.torrent.", ".resume").is_some() {
        dynamic(&id, "button", "downloads", "Resume torrent")
    } else if suffix_after(&id, "downloads.torrent.", ".priority").is_some() {
        dynamic(&id, "button", "downloads", "Raise torrent queue priority")
    } else if suffix_after(&id, "downloads.torrent.", ".priority_down").is_some() {
        dynamic(&id, "button", "downloads", "Lower torrent queue priority")
    } else if suffix_after(&id, "downloads.torrent.", ".priority_value").is_some() {
        dynamic(&id, "status", "downloads", "Torrent queue priority")
    } else if suffix_after(&id, "downloads.torrent.", ".auto").is_some() {
        dynamic(
            &id,
            "chip",
            "downloads",
            "Priority set automatically during playback",
        )
    } else if suffix_after(&id, "downloads.torrent.", ".remove").is_some() {
        dynamic(&id, "button", "downloads", "Remove torrent keeping files")
    } else if suffix_after(&id, "downloads.torrent.", ".advanced").is_some() {
        dynamic(&id, "button", "downloads", "Show or hide torrent options")
    } else if suffix_after(&id, "downloads.torrent.", ".technical").is_some() {
        dynamic(
            &id,
            "button",
            "downloads",
            "Show or hide raw technical torrent stats",
        )
    } else if suffix_after(&id, "downloads.torrent.", ".technical_stats").is_some() {
        dynamic(
            &id,
            "group",
            "downloads",
            "Raw torrent engine stats (state, downloaded, peers, priority)",
        )
    } else if suffix_after(&id, "downloads.torrent.", ".delete").is_some() {
        dynamic(
            &id,
            "button",
            "downloads",
            "Remove torrent and delete files",
        )
    } else if suffix_after(&id, "player.audio.", "").is_some_and(|rest| rest.parse::<i64>().is_ok())
    {
        dynamic(&id, "button", "player", "Select audio track")
    } else if suffix_after(&id, "player.settings.audio.", "")
        .is_some_and(|rest| rest.parse::<i64>().is_ok())
    {
        dynamic(&id, "button", "player", "Select audio track in settings")
    } else if suffix_after(&id, "player.subtitle.", "")
        .is_some_and(|rest| rest.parse::<i64>().is_ok())
    {
        dynamic(&id, "button", "player", "Select subtitle track")
    } else if suffix_after(&id, "player.speed.option.", "")
        .is_some_and(|rest| rest.parse::<usize>().is_ok())
    {
        dynamic(&id, "button", "player", "Select playback speed")
    } else if suffix_after(&id, "player.settings.speed.", "")
        .is_some_and(|rest| rest.parse::<usize>().is_ok())
    {
        dynamic(&id, "button", "player", "Select playback speed in settings")
    } else if suffix_after(&id, "library.torrent.", ".card").is_some() {
        dynamic(&id, "card", "library", "Torrent library card")
    } else if suffix_after(&id, "library.torrent.", ".details").is_some() {
        dynamic(&id, "button", "library", "Open torrent details")
    } else if suffix_after(&id, "library.torrent.", ".play").is_some() {
        dynamic(&id, "button", "library", "Play torrent")
    } else if suffix_after(&id, "library.torrent.", ".pause").is_some() {
        dynamic(&id, "button", "library", "Pause torrent")
    } else if suffix_after(&id, "library.torrent.", ".resume").is_some() {
        dynamic(&id, "button", "library", "Resume torrent")
    } else if suffix_after(&id, "library.torrent.", ".remove").is_some() {
        dynamic(&id, "button", "library", "Remove torrent")
    } else if suffix_after(&id, "library.local.", ".card").is_some() {
        dynamic(&id, "card", "library", "Local file library card")
    } else if suffix_after(&id, "library.local.", ".play").is_some() {
        dynamic(&id, "button", "library", "Play local file")
    } else if suffix_after(&id, "history.entry.", ".title").is_some() {
        dynamic(&id, "label", "history", "Cleaned playback history title")
    } else if suffix_after(&id, "history.entry.", ".file").is_some() {
        dynamic(
            &id,
            "label",
            "history",
            "Playback history secondary file name",
        )
    } else if suffix_after(&id, "history.entry.", ".last_played").is_some() {
        dynamic(
            &id,
            "label",
            "history",
            "Playback history position and human-readable last played date",
        )
    } else if suffix_after(&id, "history.entry.", ".continue").is_some() {
        dynamic(&id, "button", "history", "Continue playback history entry")
    } else if suffix_after(&id, "history.entry.", ".remove").is_some() {
        dynamic(&id, "button", "history", "Remove playback history entry")
    } else if let Some(rest) = suffix_after(&id, "settings.error.", "") {
        if matches!(
            rest,
            "download_dir"
                | "max_concurrent"
                | "download_limit"
                | "low_priority_limit"
                | "upload_limit"
                | "availability_region"
        ) {
            dynamic(&id, "status", "settings", "Settings field validation error")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "settings.field.", "") {
        if matches!(
            rest,
            "download_dir"
                | "max_concurrent"
                | "download_limit"
                | "low_priority_limit"
                | "upload_limit"
                | "availability_region"
        ) {
            dynamic(&id, "group", "settings", "Settings field row")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "settings.search_category.", "") {
        if crate::search::is_discover_category(rest) {
            dynamic(&id, "chip", "settings", "Default search category")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "search.category.", "") {
        if crate::search::is_discover_category(rest) {
            dynamic(&id, "button", "search", "Discover category tab")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "search.engine.", "") {
        if rest == "all" || crate::search::plugin::validate_engine_name(rest).is_ok() {
            dynamic(&id, "button", "search", "Discover source filter")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "search.min_seeders.", "") {
        rest.parse::<i64>().ok()?;
        dynamic(&id, "button", "search", "Discover minimum seeders filter")
    } else if let Some(rest) = suffix_after(&id, "search.size.", "") {
        crate::core::state::DiscoverSizeFilter::parse(rest)?;
        dynamic(&id, "button", "search", "Discover file size filter")
    } else if let Some(rest) = suffix_after(&id, "search.skeleton.", "") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "skeleton", "search", "Discover loading skeleton row")
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".play") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "search",
            "Play now: start watching this result",
        )
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".library") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "search",
            "Add to library: download this result without playing",
        )
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".desc") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "search", "Open the result source page")
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".source") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "group", "search", "Result source provider and badges")
    } else if let Some(rest) = suffix_after(&id, "search.result.", "")
        && !rest.contains('.')
        && rest.parse::<usize>().is_ok()
    {
        dynamic(&id, "card", "search", "Discover result card")
    } else if let Some(rest) = suffix_after(&id, "search.error.", "") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(&id, "status", "search", "Search engine error")
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".state") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "status",
            "search_plugins",
            "Plugin state (enabled, disabled or load error)",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".updated") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(&id, "label", "search_plugins", "Plugin last-updated date")
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".installed") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(&id, "label", "search_plugins", "Plugin installed date")
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".source") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "label",
            "search_plugins",
            "Plugin update source URL or local-file status",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".folder") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "button",
            "search_plugins",
            "Open the plugin folder in the file manager",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".update") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "button",
            "search_plugins",
            "Update the plugin from its source URL",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".toggle") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "toggle",
            "search_plugins",
            "Enable or disable the plugin",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".remove") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(&id, "button", "search_plugins", "Remove the plugin")
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".reset_score") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "button",
            "search_plugins",
            "Reset the plugin reliability score",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".select") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "checkbox",
            "search_plugins",
            "Select the plugin for bulk actions",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".test_result") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "status",
            "search_plugins",
            "Result of the plugin self-test",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".test") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "button",
            "search_plugins",
            "Test the plugin with predefined video searches",
        )
    } else if let Some((engine, category)) = split_prefix_between(&id, "plugins.", ".test.") {
        crate::search::plugin::validate_engine_name(engine).ok()?;
        if !crate::search::is_known_category(category) {
            return None;
        }
        dynamic(
            &id,
            "label",
            "search_plugins",
            "Result of one plugin self-test category",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".reliability") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "label",
            "search_plugins",
            "Plugin reliability summary (score and trust state)",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".reliability_toggle") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "button",
            "search_plugins",
            "Show or hide the plugin reliability breakdown",
        )
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".reliability_details") {
        crate::search::plugin::validate_engine_name(rest).ok()?;
        dynamic(
            &id,
            "group",
            "search_plugins",
            "Plugin reliability breakdown (outcomes, latency, last results)",
        )
    } else if let Some((engine, category)) = split_prefix_between(&id, "plugins.", ".category.") {
        crate::search::plugin::validate_engine_name(engine).ok()?;
        if !crate::search::is_known_category(category) {
            return None;
        }
        dynamic(&id, "chip", "search_plugins", "Plugin category")
    } else if let Some(rest) = suffix_after(&id, "search.content.", "") {
        if rest == "all" || crate::media::VideoCategory::parse(rest).is_some() {
            dynamic(&id, "button", "search", "Discover content type filter")
        } else {
            None
        }
    } else if let Some(rest) = suffix_after(&id, "search.sort.", "") {
        crate::core::state::SearchSort::parse(rest)?;
        dynamic(&id, "button", "search", "Discover sort order")
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".check") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "search",
            "Check this result's video contents",
        )
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "search",
            "View result details and detected files",
        )
    } else if let Some(rest) = suffix_after(&id, "search.result.", ".state") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "status", "search", "Result inspection state")
    } else if let Some(rest) = suffix_after(&id, "media_details.category.", "") {
        crate::media::VideoCategory::parse(rest)?;
        dynamic(&id, "chip", "library", "Correct the media item category")
    } else if let Some(rest) = suffix_after(&id, "media_details.subtitle.", ".prefer") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "library",
            "Use this subtitle for the media item",
        )
    } else if let Some(rest) = suffix_after(&id, "media_details.subtitle.", ".attach") {
        rest.parse::<usize>().ok()?;
        dynamic(
            &id,
            "button",
            "library",
            "Attach or detach the subtitle file",
        )
    } else if let Some(rest) = suffix_after(&id, "media_details.art.", ".use") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Use this artwork as poster")
    } else if let Some(rest) = suffix_after(&id, "series_details.episode.", ".play") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Play the episode")
    } else if let Some(rest) = suffix_after(&id, "series_details.episode.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Open episode details")
    } else if let Some(rest) = suffix_after(&id, "player.subfile.", "") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "player", "Use this external subtitle file")
    } else if suffix_after(&id, "player.shortcut.", "").is_some_and(|rest| !rest.is_empty()) {
        dynamic(&id, "label", "player", "Keyboard shortcut row")
    } else if let Some(rest) = suffix_after(&id, "library.item.", ".row") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "row", "library", "Media library item row")
    } else if let Some(rest) = suffix_after(&id, "library.series.", ".row") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "row", "library", "Series row")
    } else if let Some(rest) = suffix_after(&id, "library.torrent.", ".row") {
        if rest.is_empty() {
            return None;
        }
        dynamic(&id, "row", "library", "Torrent library row")
    } else if let Some(rest) = suffix_after(&id, "library.local.", ".row") {
        if rest.is_empty() {
            return None;
        }
        dynamic(&id, "row", "library", "Local library row")
    } else if let Some(rest) = suffix_after(&id, "home.media.", ".card") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "card", "home", "Recently added media card")
    } else if let Some(rest) = suffix_after(&id, "home.media.", ".play") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "home", "Play a recently added media item")
    } else if let Some(rest) = suffix_after(&id, "home.media.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "home", "Open recently added media details")
    } else if let Some(rest) = suffix_after(&id, "home.series.", ".card") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "card", "home", "Recently added series card")
    } else if let Some(rest) = suffix_after(&id, "home.series.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "home", "Open recently added series episodes")
    } else if let Some(rest) = suffix_after(&id, "plugins.", ".row") {
        if rest.is_empty() || rest.contains('.') {
            return None;
        }
        dynamic(&id, "row", "plugins", "Installed plugin row")
    } else if let Some(rest) = suffix_after(&id, "library.item.", ".card") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "card", "library", "Media library item card")
    } else if let Some(rest) = suffix_after(&id, "library.item.", ".play") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Play the media item")
    } else if let Some(rest) = suffix_after(&id, "library.item.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Open the media item details")
    } else if let Some(rest) = suffix_after(&id, "library.series.", ".card") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "card", "library", "Series card")
    } else if let Some(rest) = suffix_after(&id, "library.series.", ".details") {
        rest.parse::<usize>().ok()?;
        dynamic(&id, "button", "library", "Open series episodes")
    } else if let Some(rest) = suffix_after(&id, "settings.subtitle_lang.", "") {
        if rest != "none" && crate::media::subtitles::language_code_from_token(rest).is_none() {
            return None;
        }
        dynamic(&id, "chip", "settings", "Preferred subtitle language")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn static_registry_has_unique_ids_and_dynamic_patterns_resolve() {
        let mut ids = HashSet::new();
        for spec in STATIC_COMPONENTS {
            assert!(ids.insert(spec.id), "duplicate component id {}", spec.id);
            assert!(!spec.component_type.is_empty());
            assert!(!spec.description.is_empty());
        }
        assert!(lookup("add_video.submit").is_some());
        assert!(lookup("shell.add_video").is_some());
        assert_eq!(
            lookup("details.file.3.select")
                .expect("dynamic select")
                .component_type,
            "checkbox"
        );
        assert!(lookup("details.file.notanumber.select").is_none());
        assert_eq!(
            lookup("details.file.0.primary")
                .expect("primary badge")
                .component_type,
            "status"
        );
        assert_eq!(
            lookup("details.folder.video.Show/Season 1.select")
                .expect("folder select")
                .component_type,
            "checkbox"
        );
        assert_eq!(
            lookup("plugins.minimal.folder")
                .expect("plugin folder")
                .component_type,
            "button"
        );
        assert_eq!(
            lookup("plugins.minimal.update")
                .expect("plugin update")
                .component_type,
            "button"
        );
        assert_eq!(
            lookup("plugins.minimal.updated")
                .expect("plugin updated date")
                .component_type,
            "label"
        );
        assert_eq!(
            lookup("plugins.minimal.installed")
                .expect("plugin installed date")
                .component_type,
            "label"
        );
        assert_eq!(
            lookup("plugins.minimal.source")
                .expect("plugin update source")
                .component_type,
            "label"
        );
        assert_eq!(
            lookup("plugins.minimal.select")
                .expect("plugin select checkbox")
                .component_type,
            "checkbox"
        );
        assert_eq!(
            lookup("plugins.minimal.test")
                .expect("plugin test button")
                .component_type,
            "button"
        );
        assert_eq!(
            lookup("plugins.minimal.test_result")
                .expect("plugin test result")
                .component_type,
            "status"
        );
        assert_eq!(
            lookup("plugins.minimal.test.movies")
                .expect("plugin test category row")
                .component_type,
            "label"
        );
        assert!(lookup("plugins.not-valid.update").is_none());
        assert_eq!(
            lookup("details.folder.other.Show/Season 1.row")
                .expect("folder row")
                .component_type,
            "list_item"
        );
        assert!(lookup("unknown.component").is_none());
        for id in [
            "nav.home",
            "shell.sidebar",
            "shell.identity",
            "shell.context_bar",
            "topnav.profile_menu",
            "topnav.menu_panel",
            "player.seek_bar",
            "player.torrent_progress",
            "player.torrent_network",
            "settings.resume_toggle",
            "settings.auto_downloads_toggle",
            "settings.plugin_auto_update_toggle",
            "settings.plugin_auto_disable_toggle",
            "plugins.check_updates",
            "settings.low_limit_input",
            "add_video.paste",
            "add_video.download_dir",
            "history.clear",
            "settings.clear_library",
            "downloads.density.compact",
        ] {
            assert!(lookup(id).is_some(), "missing {id}");
        }
    }
}
