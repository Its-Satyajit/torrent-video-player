# GPUI Debug Bridge and UI Inspection

Development-only local IPC, structured UI/state inspection, scripted UI
interactions, screenshots and a visual overlay for the GPUI-CE application.
The bridge is compiled only when `debug_assertions` is enabled; release builds
do not open a socket and contain no bridge command code.

## Architecture

```text
AI agent / developer
        | JSON Lines over a user-only Unix domain socket
        v
debug bridge I/O thread (std::thread + UnixListener)
        | validated BridgeJob + response channel
        v
GPUI foreground task (Context::spawn_in -> AsyncWindowContext::update)
        |-- GPUI AccessKit tree, bounds, focus
        |-- AppCoordinator read-only state snapshot
        |-- GPUI accessibility/pointer/keyboard action dispatch
        |-- X11 window capture (x11rb + image PNG)
        |-- structured app.log reader
        v
JSON response line
```

Source layout:

| Path | Purpose |
|---|---|
| `src/ui/component_registry.rs` | Static metadata registry + dynamic ID patterns |
| `src/ui/debug_overlay.rs` | `Ctrl+Shift+D` overlay (debug builds only) |
| `src/debug/protocol.rs` | JSON request/response types, parsing, validation |
| `src/debug/snapshot.rs` | UI tree snapshot from AccessKit + state snapshot |
| `src/debug/actions.rs` | Click/focus/type/key through GPUI dispatch |
| `src/debug/screenshot.rs` | X11 PNG capture and base64 encoding |
| `src/debug/bridge.rs` | Unix socket server, request routing, logging |
| `tests/debug_ui.rs` | Automated GPUI interaction tests |
| `src/logging.rs` | Structured per-boot log + secret redaction |

### Verified GPUI-CE 0.3.0 capabilities

The implementation uses the APIs present in the installed `gpui-ce 0.3.0`
source rather than inventing a parallel inspection model:

- `Application::with_accessibility_forced()` / `Window::set_a11y_forced(true)`
  build the real accessibility tree every frame for automation.
- `StatefulInteractiveElement::{id, role, aria_label, aria_value, aria_disabled,
  aria_selected, aria_toggled, accessibility_id}` populate AccessKit nodes.
- `Window::a11y_tree()` returns the real `accesskit::TreeUpdate` (nodes,
  focus, roles, labels, values, actions); `Window::a11y_node_bounds(node_id)`
  returns laid-out logical-pixel bounds; `Window::a11y_frame_number()` tracks
  frames.
- `Window::perform_a11y_action(node_id, Action::Click/Focus, ...)` invokes the
  same handlers as assistive technology.
- `Window::dispatch_keystroke` and `Window::dispatch_event` deliver keystrokes
  and pointer events through the normal input path.
- `TestApp` / `TestAppContext` / `VisualTestContext` provide
  `simulate_click`, `simulate_keystroke(s)`, `simulate_input`, `draw`,
  `debug_bounds`, deterministic timers, prompt/clipboard mocks and
  `Window::render_to_image` on the test platform.
- No upstream GPUI accessibility tree dump exists; GPUI-CE's forced
  accessibility tree is the supported inspection path. Only elements that
  have both an `id` and a non-`GenericContainer` `role` appear in it.

## Launching a debug build

```sh
cargo run
TVP_DEBUG_BRIDGE=0 cargo run   # normal interactive profile, no forced a11y tree
```

The dev profile optimizes dependencies at `opt-level = 2` and app code at
`opt-level = 1`, so `cargo run` is usable for UI/playback checks; disabling the
bridge removes the forced accessibility tree for honest frame timings.

In debug builds (`debug_assertions`, default dev/test profiles) the app:

- forces the AccessibilityKit tree to be built each frame;
- starts the debug bridge on a user-only Unix socket:
  - `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock` when a runtime dir exists,
  - otherwise `<data dir>/debug/debug.sock`
    (for example `~/.local/share/torrent-video-player/debug/debug.sock`);
- creates the socket directory with mode `0700` and the socket with `0600`, so
  only the current user can connect.

Environment overrides:

| Variable | Effect |
|---|---|
| `TVP_DEBUG_BRIDGE=0` (also `false`, `off`, `no`) | Disable bridge startup |
| `TVP_DEBUG_SOCKET=/path/to.sock` | Override the socket path |

Release builds (`cargo build --release`) compile the bridge, protocol,
snapshot, action and screenshot modules out. No socket is created even if
`TVP_DEBUG_BRIDGE` or `TVP_DEBUG_SOCKET` is set. Live release verification is
recorded in `.scratch/gpui-debug-bridge/issues/08-docs-and-live-verification.md`.

## IPC protocol

- Transport: Unix domain stream socket, one JSON object per line (`\n`).
- Request: `{"id": <json value, optional>, "command": "<name>", ...fields}`
- Response: `{"id": ..., "ok": true, "result": {...}}` or
  `{"id": ..., "ok": false, "error": {"code": "...", "message": "..."}}`.
- Requests over 64 KiB are rejected. Unknown fields/commands, invalid types,
  oversized text and out-of-range coordinates are rejected before execution.
  No command accepts a filesystem path, shell command or arbitrary code.

### Commands

| Command | Fields | Result |
|---|---|---|
| `get_ui_tree` | — | `{available, screen, window, focused, components, tree, overflow_warnings, frame_number, ...}` |
| `get_ui_state` | — | Read-only app state snapshot (see below) |
| `get_element` | `element_id` | `{screen, element}` for one stable component |
| `get_focus` | — | `{screen, focused: {element_id, role, label, bounds, ...}}` |
| `get_bounds` | `element_id` | `{id, bounds, visible, overflow, window}` |
| `get_logs` | `limit` (1–2000, default 200), `severity`, `component` | `{count, total, entries}` |
| `get_errors` | `limit` (1–2000, default 200) | `{count, total, entries, current}` |
| `get_screenshot` | `name` (optional safe filename), `inline` (bool, default true), `include_ui` (bool, default false) | `{path, format, width, height, bytes, backend, x11_window, screen, window, png_base64?, ui?}` |
| `click` | `element_id` **or** `x`/`y` | `{action, target/method, screen, focused}` |
| `type_text` | `text`; optional `element_id` to focus first | `{action, element_id, characters, screen, focused}` |
| `press_key` | `key` (GPUI keystroke syntax, e.g. `space`, `Tab`, `ctrl-s`, `ctrl-shift-d`) | `{action, key, handled, screen, focused}` |

`click` with `element_id` uses the component's AccessKit `Click` action so the
same handler runs as a pointer click. Coordinate `click` dispatches GPUI
pointer move/down/up events for pointer-only regions (for example the video
area). Prefer stable IDs.

Interaction commands finish by forcing a frame so a follow-up
`get_ui_state`/`get_ui_tree` observes the effect immediately. `type_text`
rejects control characters; typed text is not written to logs; only the
character count is logged.

### Example (Python)

```python
import json, socket

SOCKET = "/run/user/1000/torrent-video-player/debug.sock"

def request(payload):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.connect(SOCKET)
        s.sendall((json.dumps(payload) + "\n").encode())
        data = b""
        while not data.endswith(b"\n"):
            data += s.recv(1 << 20)
    return json.loads(data)

tree = request({"id": 1, "command": "get_ui_tree"})
print(tree["result"]["screen"], [c["id"] for c in tree["result"]["components"]])
request({"id": 2, "command": "click", "element_id": "nav.settings"})
state = request({"id": 3, "command": "get_ui_state"})
assert state["result"]["screen"]["id"] == "settings"
```

### Error codes

`invalid_json`, `invalid_request`, `unknown_command`, `request_too_large`,
`element_not_found`, `element_disabled`, `element_not_actionable`,
`element_not_focusable`, `out_of_bounds`, `tree_unavailable`, `invalid_key`,
`screenshot_failed`, `unsupported`, `timeout`, `bridge_unavailable`,
`internal_error`.

## Stable UI IDs and metadata registry

IDs use dot-separated hierarchy `screen.region.element`. Static IDs are
registered in `src/ui/component_registry.rs` with component type, screen,
description and shortcut metadata. Dynamic list items use patterns:

| Pattern | Component |
|---|---|
| `home.torrent.{id}.{details,pause,resume}` | Home active download rows |
| `home.completed.{id}.{details,play}` | Home completed rows |
| `home.history.{id}.continue` | Home recent rows |
| `details.file.{index}.{row,select,play}` | Torrent details file rows |
| `downloads.torrent.{id}.{details,play,pause,resume,priority,remove,delete}` | Downloads rows |
| `library.torrent.{id}.{card,details,play,pause,resume,remove}` | Library torrent cards |
| `library.local.{id}.{card,play}` | Library local cards |
| `history.entry.{id}.continue` | History rows |
| `search.category.{category}`, `search.engine.{engine}` | Discover category tabs and source filters |
| `search.result.{index}` + `.play` `.library` `.desc` | Discover result cards and actions |
| `search.error.{engine}` | Per-engine search error |
| `plugins.{engine}.row` `.select` `.test` `.test_result` `.test.{category}` `.toggle` `.update` `.remove` `.reset_score` `.reliability` `.category.{category}` `.updated` `.installed` `.source` | Search plugin list rows |
| `search.content.{category}`, `search.sort.{sort}`, `search.min_seeders.{n}`, `search.size.{filter}` | Discover advanced filter options |
| `search.skeleton.{index}` | Discover loading skeleton cards |
| `history.entry.{id}.remove` | Remove one playback history entry |
| `history.entry.{id}.continue` | Continue playback from a history entry |
| `add_video.paste` | Paste clipboard text into the Add Video input |
| `downloads.density.{compact,comfortable}` | Downloads row density chips |
| `search.result.{index}.check` `.details` `.state` | Deferred check, media details, inspection state |
| `library.item.{index}.card` `.play` `.details`, `library.series.{index}.card` `.details` | Media library cards |
| `media_details.category.{category}`, `.subtitle.{index}.prefer`, `.subtitle.{index}.attach`, `.art.{index}.use` | Media item correction controls |
| `series_details.episode.{index}.play` `.details` | Series episode rows |
| `player.subfile.{index}` | External subtitle file chips |
| `settings.subtitle_lang.{code}` | Preferred subtitle language chips |

Key static IDs include `app.root`, `dropped.overlay`, `topnav`, `topnav.{search,profile,profile_menu,menu,menu_panel}`,
`nav.{home,search,library,downloads,settings}`, `home.shelf.{recent,library}`,
`search.{screen,heading,subtitle,categories,filters_toggle,filters_panel,filters_reset,filters_close,video_only,manage_plugins,query_input,submit,cancel,engine.all,empty_plugins,empty_manage_plugins,no_sources,empty_initial,checking,no_results,results_grid,skeleton_grid,runtime_error,inspect_progress,inspect_more}`,
`library.{section.media,section.series,section.other}`,
`add_video.{dialog,intro,input,paste,submit,close,open_video_file,open_torrent_file}`, `home.{open_video_file,empty_open_video,empty_open_torrent}`,
`history.{clear,browse_library,open_library}`,
`downloads.{density.comfortable,density.compact}`,
`player.torrent_progress`,
`media_details.{dialog,play,delete,close,poster.reset,art.refresh}`, `series_details.dialog`, `search_details.{dialog,play,library,check,close}`,
`player.controls` (control panel bounds/height), `player.{sub_delay_minus,sub_delay_label,sub_delay_plus,sub_size_down,sub_size_label,sub_size_up,media_info}`,
`settings.{section.content,adult_toggle,auto_subtitles_toggle,subtitle_lang.none,external_metadata_toggle,video_extensions_input}`,
`plugins.{screen,back,open_search,refresh,check_updates,trust_warning,url_input,install_url,install_file,empty,message,progress,selection_bar,select_all,clear_selection,selection_count,bulk.enable,bulk.disable,bulk.remove,list,sort.name,sort.updated,sort.reliability}`,
`plugin_trust.{dialog,urls,cancel,confirm}`, `confirm.{overlay,dialog,title,message,input,cancel,accept}`,
`notification.{banner,dismiss}`, `{home,details,downloads,library,history,player,settings}.screen`,
`home.{torrent_input,add_torrent,local_path_input,open_file_dialog,open_local_path,choose_dir,go_downloads,go_library}`,
`details.{home,start,pause,resume,play,retry,remove_keep,remove_delete,select_all_videos,deselect_all_videos}`,
`library.{section.torrents,section.local,filter.all,filter.torrents,filter.local,sort.recent,sort.name,sort.size}`,
`player.{seek_bar,status,back_10,play_pause,forward_10,stop,mute,volume_down,volume_up,fullscreen}`,
`settings.{section.general,section.downloads,section.network,section.playback,section.about}`,
`settings.{download_dir_input,choose_dir,max_concurrent_input,dl_limit_input,ul_limit_input,resume_toggle,restore_pos_toggle,autoplay_toggle,plugin_auto_update_toggle,plugin_auto_disable_toggle,save}`.

Components expose their ID as `accessibility_id` and their role/label/state via
`role`, `aria_label`, `aria_value`, `aria_selected`, `aria_toggled` and
`aria_disabled`. The snapshot reports `registered: false` for any stable ID not
in the registry and `stable_id: false` for unannotated tree nodes.

### UI tree snapshot shape

Each node in `tree` (and each registered item in `components`) includes:

- `accesskit_id`, `id` (stable ID when annotated), `stable_id`, `registered`
- `component_type`, `role`, `label`, `value`, `description`, `placeholder`
- `enabled`, `disabled`, `focused`, `selected`, `toggled`, `numeric_value`
- `bounds {x,y,width,height}` in window logical pixels, `overflow`
- `actions` (`Click`, `Focus`, ...) and `metadata {screen, description, shortcut}`
- `children` in `tree`; `parent_id` and `child_ids` on `components`

Window dimensions, scale factor, fullscreen state, screen bounds, current
screen name, focused element and overflow warnings are at the top level. The
snapshot is built from the last real GPUI frame, so it reflects layout rather
than a hand-maintained widget tree.

## Application state snapshot

`get_ui_state` returns read-only JSON with:

- `screen {id, label}`, `window`, `focused`
- `torrents` with id, info hash, name, status, priority, download dir, redacted
  source reference, selected file(s), file list, stats/progress/rates/peers,
  engine state and redacted error
- `downloads` counts by lifecycle state
- `player` status (`Playing`, `Buffering`, `Seeking`, `Paused`, ...), playing/
  buffering/seeking flags, position, duration, volume, muted, redacted source
  label/error, torrent/file/local identity, backend/software-renderer flags
- `library` torrent and local entries
- `search` with query/category/engine, `running`, `cancelled`, `elapsed_ms`,
  `last_query`, `handoff_pending`, `plugin_message`, `plugin_progress`, the last results (engine,
  name, magnet flag, size, seeds, leech, desc/pub-date presence), per-engine
  `reports` (error, counts, timing), installed `plugins` (name, url, version,
  author, source_url, categories, enabled, last_error) and the detected
  `runtime` (for example `"Python 3.14.10"`), plus the Discover organization:
  `content_category`, `sort`, `show_all`, `inspect_total`, `inspect_done`,
  `inspections` (per-result phase, infohash, category, video count, subtitle
  languages) and `discover` (organized entries with classification, poster
  availability and counters)
- `media` with `item_count`, `items` (title, series, category, format,
  confidence, source, user correction, year/resolution/season/episode, video
  file, subtitles with language/attachment/local state, preferred subtitle,
  poster flags, artwork records with role/validation/selection) and `library`
  groups (movies, series with seasons/episode counts, other)
- player snapshot includes `subtitle_delay`, `subtitle_font_size`,
  `subtitle_tracks` (with `external`) and `available_subtitles`
- `history` entries with redacted paths/titles and positions
- `dialogs` current notification, backend error, pending auto-open and startup
  restore flags
- `settings` and `settings_draft` (download dir, queue limit, speed limits,
  resume/restore/autoplay toggles, volume)
- `debug_overlay_visible`

Secrets are redacted through `core::errors::redact_sensitive`: magnet URIs
become `magnet:<redacted>`, URL userinfo/query/fragment are stripped, and
typed text-input values in the UI snapshot are redacted the same way.

## Structured logs and errors

`<data dir>/app.log` is truncated on each boot and written as one flushed line
per entry:

```text
[2026-12-17T16:57:53.717Z] [INFO] [debug] [cid=-] debug bridge listening socket=...
[2026-12-17T17:02:11.004Z] [INFO] [command] [cid=cmd-12] StartDownload { torrent_id: "..." }
[2026-12-17T17:02:11.005Z] [INFO] [action] [cid=ui-4] click element_id=details.start
```

Fields: UTC millisecond timestamp, severity (`INFO`/`WARN`/`ERROR`), component
(`boot`, `ui`, `command`, `action`, `event`, `torrent`, `player`, `debug`,
`error`, `panic`, ...), optional correlation ID and redacted single-line
message. Commands run under `cmd-N` scopes, event/state processing under
`evt-N`, and bridge/overlay UI actions under `ui-N`. `get_logs` can filter by
`severity` and `component`; `get_errors` returns ERROR entries plus the current
notification error, backend/player errors and failed torrents.

## Screenshots

`get_screenshot` captures the actual application window on Linux X11/XWayland
with `XGetImage` (via `x11rb`), converts the X11 pixel format to RGBA and saves
a PNG to `<data dir>/debug/screenshots/<name>.png` (name defaults to
`screenshot-<unix-ms>.png`). It returns dimensions, path, byte size, backend,
optional base64 bytes (`inline`) and optional UI snapshot (`include_ui`).

Limitations:

- Native Wayland windows return `unsupported`; launch the app with `DISPLAY`
  set (X11/XWayland, the app's preferred backend) for live window screenshots.
- Linux `Window::render_to_image` is only implemented by the GPUI test
  platform; headless screenshot tests use `HeadlessAppContext`/`TestApp`
  instead.
- Screenshot filenames are validated (`[A-Za-z0-9._-]`, no path separators) and
  always written inside the fixed debug screenshot directory.

## Visual overlay (`Ctrl+Shift+D`)

In debug builds, `Ctrl+Shift+D` toggles an overlay that displays:

- window dimensions, screen name, component and overflow counts;
- a border for every laid-out stable component with its ID, label, role and
  `WxH` dimensions;
- a yellow highlight for the focused component;
- red borders and a bottom warning list for components extending outside the
  window.

The overlay is pointer-transparent (does not block clicks or typing) and
hidden from the accessibility tree (`aria_hidden`), so it never appears in
`get_ui_tree`.

## Running the GPUI interaction tests

GPUI's `test-support` feature is enabled only as a dev-dependency. Tests use
the real GPUI test platform (`TestAppContext`, `VisualTestContext`,
`Window::set_a11y_forced`) rather than mocks of the UI:

```sh
cargo test --test debug_ui
```

`tests/debug_ui.rs` covers:

- structured UI tree: stable IDs, roles, labels, bounds, parent-child links,
  focus and navigation clicks;
- text input focus/value, caret/selection editing, Backspace/Delete,
  navigation, shift-selection and clipboard paste, settings toggle
  `aria_toggled` state;
- `Ctrl+Shift+D` overlay toggling, a11y-tree exclusion and click-through;
- click by stable ID and coordinate click (notification dismiss);
- real torrent metadata resolution → file select → Start → Pause → Resume
  transitions through UI buttons and Downloads screen;
- local playback in a headless mpv backend → player controls/seek bar
  `ProgressIndicator`, `space` shortcut pause, Play/Pause click resume.

Other tests: `cargo test` (search plugin compatibility suites included), protocol unit tests, logging
truncation/redaction/scoping tests, component registry tests and overlay
overflow detection.

## Known limitations

- **Windows named pipes are not implemented** in this Linux-targeted pass.
  The transport is isolated in `src/debug/bridge.rs`; a Windows build would
  need a named-pipe listener plus the same request/response channel and
  compile gating. The `debug_assertions` gate already disables it in release.
- Only annotated GPUI elements with a role and ID are inspectable; raw layout
  containers and unannotated text do not appear as stable components.
- Native OS file picker dialogs are outside the GPUI tree and cannot be driven
  by bridge interactions; use text input commands instead.
- The overlay/snapshot can report scrolled content below the viewport as
  `overflow`; it is a layout warning, not an error.
- Clicking via `element_id` activates the control's accessibility action; it
  does not simulate mouse hover/motion visuals.
- Bridge sockets are only accessible to the current user via directory/socket
  permissions; there is no encryption or remote transport.
- `app.log` is a single per-boot file (no rotation/history).
- `get_screenshot` shells out to `XGetImage`, so it only works for X11-style
  windows (and some compositors refuse it entirely). Native Wayland windows,
  and XWayland windows on compositors without readback support, return a
  structured `unsupported`/`screenshot_failed` error; use `get_ui_tree`,
  `get_ui_state` and the desktop's own screenshot tool there.
- The Add Video dialog is a modal with its own `Dialog` key context: `escape`
  closes it and `enter` submits whatever is in the link field. The player's
  `escape` (leave fullscreen) only applies on the Player screen.
- Player state overlays drawn on the video (opening/buffering/seeking/finished)
  exist only on the Wayland software-render path and are intentionally not
  annotated for accessibility, because `player.status` already exposes the
  state; on X11 the mpv child window covers that area.

[← Back to README](../README.md)
