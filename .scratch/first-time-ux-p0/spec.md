# First-time UX P0 fixes

Implementation plan for the five P0 issues from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md): F5+F6
(Discover onboarding), F4 (notification placement), F10 (multi-file torrent
dead end), F16 (Add Video validation) and F25 (Player Back).

## Shared rules

- Preserve existing behaviour and architecture (Coordinator owns state and
  commands; AppView renders; no new crates).
- Follow `theme::` tokens and existing components (`components::focusable`,
  `widgets::*`), keeping element ids/ARIA labels stable or additive.
- Every new interactive element gets a stable `id`, `accessibility_id`,
  `debug_selector`, role and aria label, and a hover tooltip if it is
  icon-only.
- No unrelated visual changes; layouts must work at desktop (1280+), the
  compact breakpoint (< 720 px) and a narrow 600x900 window.
- TDD where practical: add/extend the UI test first, then implement, then run
  the full suite and regenerate the screenshot baselines for the screens the
  change intentionally affects (`TVP_UPDATE_SCREENSHOTS=1 cargo test --test
  ui_screenshots -- --ignored`).

---

## 1. Discover onboarding: plugin-free explanation + actionable Python panel
Issues: F5, F6 — ticket `issues/01-discover-onboarding.md`.

**Product constraint:** the app must NOT bundle, preconfigure, recommend or
link to any Nova search plugin or plugin directory (no wiki links, no example
plugin URLs). The user finds and supplies their own plugin.

### Files and components
- `src/ui/search.rs` — Discover empty state copy (`search.empty_plugins`),
  runtime alert (`search.runtime_error`), shared copy constants
  (`PLUGIN_SOURCE_NOTE`, `PYTHON_SETUP_TITLE`, `PYTHON_SETUP_BODY`,
  `PYTHON_DOWNLOAD_URL`) and `open_in_browser`.
- `src/ui/search_plugins.rs` — install panel copy (plugin-free explanation +
  install instructions), empty state copy, runtime error block.
- `src/search/manager.rs` — `SearchPluginManager::recheck_python()`.
- `src/core/commands.rs` — `Command::SearchRecheckRuntime`.
- `src/coordinator.rs` — handle `SearchRecheckRuntime` (re-detect Python, then
  trigger the existing notifying plugin refresh).

### Current behaviour
- Discover with no plugins says "No sources connected" with copy that only
  mentions qBittorrent-compatible `.py` engines; the Plugins page lists an
  install field but no explanation that nothing is bundled or where plugins
  come from.
- With no Python 3.13+, Discover and Plugins show the raw `detect_python()`
  error text with no install guidance and no way to re-check without
  restarting the app.

### Expected behaviour
- No plugin/engine is bundled or preconfigured, and no plugin directory,
  plugin name or example plugin URL appears anywhere in the app.
- Plugins page install panel explains the plugin-free default: plugins are
  small `.py` search engines supplied by the user; the app does not include,
  recommend or link to any; the user finds a plugin they trust themselves and
  installs it from its direct URL or a file (trust dialog still gates every
  install). Empty state repeats the same framing.
- Discover empty state uses the same framing and keeps the single primary
  action "Install search plugins" (navigates to the Plugins page).
- Runtime failure (Python missing or too old) renders the same actionable copy
  on both screens: friendly title "Search needs Python 3.13 or newer", the
  explanation (none bundled; install Python 3.13+ from python.org or your
  package manager, e.g. `sudo apt install python3.13`), a muted technical
  detail line, and buttons **Get Python** (`*.python_help`, opens
  https://www.python.org/downloads/) and **Re-check** (`*.python_recheck`,
  executes `Command::SearchRecheckRuntime`).
- `SearchRecheckRuntime` re-runs `nova::detect_python()` on the coordinator's
  manager, refreshes `search_runtime_status()` and, on success, kicks the
  existing plugin refresh; on failure records the message in
  `state.search.plugin_message`.

### Acceptance criteria
1. Discover's "No sources connected" state shows the plugin-free explanation
   and the existing "Install search plugins" button; no plugin link/example
   controls exist.
2. Plugins page shows the plugin-free explanation in the install panel and
   empty state; `plugins.install_panel`, `plugins.url_input`,
   `plugins.install_url` and `plugins.empty` exist; no install happens until
   the user supplies a URL/file and confirms.
3. `PLUGIN_SOURCE_NOTE` and `PYTHON_SETUP_BODY` contain no URL to plugins
   (asserted in a test) and state that the app does not include any.
4. With no Python runtime, both screens show the friendly guidance, technical
   detail, and `Get Python` + `Re-check` actions; `Re-check` re-runs detection
   and the status line updates when Python becomes available.
5. With Python available, the runtime status line and all existing plugin
   install/update/selection flows are unchanged.

### Regressions and dependencies
- Depends on `crate::ui::search::open_in_browser` (http/https only) for the
  python.org link only.
- Changing the runtime alert copy requires updating tests that look for
  "Search plugins are unavailable" (verify none exist).
- No network requests except an explicit click on `Get Python`; no bundled
  plugin files, no default sources, no plugin URLs in copy.

### Tests
- `tests/search_plugins.rs`: `recheck_python_redetects_the_runtime`.
- `tests/debug_ui.rs`:
  - `discover_and_plugins_stay_plugin_free_and_explain_where_plugins_come_from`:
    asserts the copy has no plugin URLs, no example/help controls exist, no
    plugin is installed, and the install panel/empty state exist.
  - `search_recheck_runtime_command_reports_python_status`: execute
    `Command::SearchRecheckRuntime` and assert the status/message behaviour
    for both available and unavailable Python.
- Keep `tests/search_plugins.rs` and `tests/debug_ui.rs` plugin tests green.

---

## 2. Notification placement
Issues: F4 — ticket `issues/02-notification-placement.md`.

### Files and components
- `src/app.rs` — `render_notification` split into a reserved in-flow banner
  (all non-player screens) and a clamped overlay (player screen only);
  `render()` inserts the banner between the top nav and the content column.

### Current behaviour
- `render_notification` is an absolute overlay, `right(20)`, fixed `w(420)`,
  `top = TOP_NAV_HEIGHT + 12` (or 20 on the player), appended last. It covers
  the Discover search field/button and the compact tagline.

### Expected behaviour
- Non-player screens: when a notification exists it renders in the layout flow
  directly under the top nav, full width with the page's horizontal padding
  and an inner card capped at 720 px (`w_full max_w(720)`), text wraps, Dismiss
  stays at the right. Content starts below it, so nothing is covered at any
  viewport width.
- Player screen: no layout band (it would shrink the video); keep the toast as
  an overlay at top-right but clamp its width to
  `min(420, viewport_width - 32)` with a 16 px right margin.
- Visual style (danger/selected colours, border, radius, padding, Dismiss
  button, `notification.banner` id, aria role) is unchanged.
- 4-second auto-dismiss for informational notifications and persistent errors
  are unchanged.

### Acceptance criteria
1. With a notification on Discover, `notification.banner` bottom is above the
   search input top at 1280x800 and at 600x900 (no overlap).
2. The banner width never exceeds the viewport minus horizontal padding.
3. Long messages (e.g. auto-disable summary) wrap instead of clipping.
4. In the player, the toast still appears top-right and is clamped at narrow
   widths.
5. Existing notification tests and dismissal behaviour still pass.

### Regressions and dependencies
- Screenshot baselines for `05-discover-duplicates` and
  `10-discover-compact` include an install notification and will change
  (intended); regenerate with `TVP_UPDATE_SCREENSHOTS=1`.
- Layout band shifts content down only while a notification is visible; no
  persistent spacing change.

### Tests
- `tests/debug_ui.rs`: new test asserting banner/content non-overlap at
  1280 px and after resizing to 600 px, and viewport clamping.
- Re-run ui_screenshots and inspect the regenerated PNGs.

---

## 3. Multi-file torrent selection dead end
Issues: F10 — ticket `issues/03-torrent-selection-guidance.md`.

### Files and components
- `src/ui/torrent_details.rs` — primary actions block, videos card header, hint
  row, `Deselect all` visibility condition.

### Current behaviour
- A multi-video torrent resolves to `AwaitingSelection` with zero files
  selected. The screen shows the heading "Select videos (N)", "Select all
  videos" and (incorrectly) "Deselect all", but no Play / Download action and
  no explanation. Actions only appear after a manual selection.

### Expected behaviour
- While `status == AwaitingSelection` and no video is selected:
  - the videos card shows a hint line (`details.selection_hint`) explaining
    that choosing videos selects what downloads and that all videos can be
    downloaded at once;
  - the primary actions row shows a primary **Download all videos** button
    (`details.download_all`) that selects every video file and starts the
    download (SelectAllVideos followed by StartDownload);
  - "Deselect all" is hidden.
- Once at least one file is selected, the hint changes to explain that the
  selected videos download together and Play streams a video immediately, the
  existing "Download selected" and Play actions appear as today, and
  "Deselect all" appears.
- Single-video torrents keep their automatic selection/auto-play behaviour and
  show no hint.
- Selection still uses the existing checkbox-free Select/Deselect rows; no
  coordinator behavior changes.

### Acceptance criteria
1. Fresh multi-video torrent: `details.selection_hint` and
   `details.download_all` exist; `details.deselect_all_videos` and
   `details.start` do not.
2. Clicking `details.download_all` selects all video files (primary = first
   video) and moves the torrent to `Queued`/`Downloading`; the UI then shows
   Play and the selected rows.
3. After a manual single-file selection, "Download selected" works exactly as
   before and "Deselect all" is visible.
4. Single-video torrent: no hint/download-all added; existing auto-play flow
   unchanged.
5. Layout works at 600 px width (actions wrap).

### Regressions and dependencies
- Existing `tests/multi_selection.rs` and `tests/debug_ui.rs` selection tests
  must keep passing; no coordinator API changes.
- Screenshot `04-torrent-details` is seeded with files already selected, so it
  should stay visually unchanged (verify).

### Tests
- `tests/debug_ui.rs`: new test building a multi-video torrent fixture,
  asserting the hint and Download-all button appear on arrival, Deselect all
  is hidden, clicking Download all starts the download, then selection
  controls behave as before.
- Existing multi-selection and torrent-flow tests unchanged.

---

## 4. Add Video inline validation
Issues: F16 — ticket `issues/04-add-video-validation.md`.

### Files and components
- `src/app.rs` — new `add_video_error: Option<String>` field on `AppView`;
  `submit_torrent_input`, `open_add_video`, `close_add_video`,
  `paste_add_video_input`, and `render_add_video_dialog` (error row under the
  input).

### Current behaviour
- Non-empty invalid input closes the dialog, clears the input, then
  `parse_torrent_input` fails and reports a toast in the top-right corner.
  Empty input reports a toast but keeps the dialog open.

### Expected behaviour
- `submit_torrent_input` validates with `parse_torrent_input` before clearing
  or closing anything:
  - empty input or parse error → keep the dialog open, keep the text, set
    `add_video_error` and render an inline error row (`add_video.error`,
    role Status, danger colour) under the input row; no toast;
  - valid input → clear the error, clear and close as before, execute
    `AddTorrent` (unchanged validation inside the coordinator remains as a
    safety net).
- Editing the field (typing, pasting) clears the inline error via an observer
  subscription, so the error disappears as soon as the user fixes it.
- Opening, closing or cancelling the dialog clears the error.
- Error copy is plain language: for empty input "Enter a magnet link, .torrent
  path or HTTP(S) URL."; for parse failures prefix with "That doesn't look
  right: " and keep the parser detail (e.g. invalid magnet link reason), so
  details are not lost.
- Enter (`ConfirmAddVideo`) follows the same path. Escape/Close still closes
  and clears the error.

### Acceptance criteria
1. Submitting invalid text keeps `add_video.dialog` and the typed text
   visible, shows `add_video.error` with a readable message, and does not
   create a notification toast.
2. Fixing the text (typing) clears the inline error.
3. Submitting a valid magnet/.torrent path closes the dialog, clears the
   input and proceeds exactly as before.
4. Empty submit shows the inline message instead of a toast.
5. Dialog layout at 1280 px and 600 px: error wraps under the input row,
   within the dialog, no overflow.

### Regressions and dependencies
- `tests/debug_ui.rs` add-video and confirmation tests may assert toast
  messages for empty input; update them to the inline error.
- Coordinator parse errors still fire for direct command callers/tests.

### Tests
- `tests/debug_ui.rs`: new test for invalid input (dialog stays, text kept,
  inline error, no banner) then valid input (dialog closes, torrent proceeds),
  and an empty-input case.
- Run existing add-video tests and `tests/torrent_flow.rs`.

---

## 5. Player Back: return to origin, keep your place
Issues: F25 — ticket `issues/05-player-back.md`.

### Files and components
- `src/core/commands.rs` — new `Command::LeavePlayer`.
- `src/coordinator.rs` — `player_return_screen: Screen` (default `Home`),
  record origin whenever the screen becomes `Player` (including
  `navigate(Screen::Player)`), handle `LeavePlayer`, and re-enter
  playback-download mode when returning to a loaded torrent stream.
- `src/ui/player/mod.rs` — `PlayerAction::Back` executes `LeavePlayer`
  instead of `StopPlayback`.
- `src/app.rs` + `src/ui/shell.rs` — a small "Return to player" chip rendered
  above the content (bottom-centre) on non-player screens while a stream is
  loaded (Paused/Playing), which navigates back to the Player.

### Current behaviour
- The player's Back chevron runs `Command::StopPlayback`: saves position,
  stops mpv, clears the playback identity, leaves playback-download mode and
  sets the screen to Home. "Stop playback" (More menu / `s`) does the same.

### Expected behaviour
- `AppCoordinator::player_return_screen()` records the screen the user was on
  before entering the Player (Home, Library, Downloads, TorrentDetails,
  Search, History); re-entering the Player from the Return-to-player chip
  records the screen it was clicked from.
- `Command::LeavePlayer` (Back):
  - saves the playback position;
  - if the player is `Playing`, pauses it (so nothing plays unseen); if it is
    `Paused`, leaves it paused;
  - keeps the stream loaded and keeps the playback identity;
  - leaves playback-download mode (restoring priorities/limit and resuming
    downloads it paused — the user is no longer watching);
  - navigates to `player_return_screen` instead of Home.
  - if the player is `Ended`, `Failed` or `Idle`, behaves like a stop but
    lands on `player_return_screen` (no stale end card).
- `Command::StopPlayback` keeps its current behaviour (stop + Home) for the
  More → Stop playback menu item and the `s` key.
- Re-entering the Player:
  - the Return-to-player chip (`player.return_bar`, aria "Return to player",
    debug selector) is visible on every non-player screen while the player
    holds a Paused/Playing stream, shows the state (Paused) and title, and
    navigates to the Player on click;
  - when the Player screen is entered for a loaded torrent stream,
    `playback_downloads_started` is re-applied so playback priority resumes;
  - the video surface becomes visible again via the existing
    `update_surface_bounds` path and software redraw request.
- The player's Back tooltip can read "Back (keeps your place)" while the aria
  label stays "Back".

### Acceptance criteria
1. From Downloads (and Library/Home/History/TorrentDetails), pressing Back in
   the Player lands on that same screen, not Home.
2. Back pauses playing playback, keeps the stream loaded (status Paused,
   source/torrent/file preserved), saves the position, and restores
   playback-download mode.
3. "Stop playback" (and `s`) still stops, clears the stream and returns Home.
4. On the origin screen the Return-to-player chip is visible; clicking it
   returns to the Player with the same paused stream, and resuming continues
   from the saved position; leaving again returns to the screen the chip was
   clicked from.
5. Back on an ended/failed playback stops cleanly and returns to origin.
6. Compact 600x900 layout: the chip fits and is clickable; player chrome stays
   unchanged.

### Regressions and dependencies
- Existing player tests (`tests/queue_and_playback.rs`, `tests/local_playback.rs`,
  `tests/streaming.rs`, `tests/debug_ui.rs` player tests) use
  `Command::StopPlayback`; that path stays unchanged.
- Backup/visibility: `update_surface_bounds` hides the video surface when
  `screen != Player` and shows it on return — no new player-backend APIs.
- Screenshot `06-player-episodes` unchanged; no screenshot has a paused stream
  outside the player (no baseline change expected).

### Tests
- `tests/debug_ui.rs`: new headless-player test that plays a local/short
  torrent fixture from a non-player screen, asserts Back returns to that
  screen with the stream paused and loaded, asserts `player.return_bar`
  appears and returns to the Player, then asserts Stop playback goes Home and
  clears the stream.
- Unit test in `src/coordinator.rs` (existing test module) for origin
  recording through `navigate`.
- Run the full test suite and the screenshot gate.
