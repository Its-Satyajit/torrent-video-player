# Torrent Video Player

Native desktop player for BitTorrent video: add a magnet link or `.torrent`,
inspect files, select one or more videos to download, and watch them inside the
app before the download finishes — including seeking into pieces that have not
arrived yet. Playback runs in-process via libmpv; no external player is
launched.

Stack: Rust · [GPUI-CE](https://docs.rs/gpui-ce/0.3.0/gpui/) · [librqbit](https://docs.rs/librqbit/9.1.0/librqbit/) · libmpv.
The roadmap index and slice acceptance criteria live in [`docs/ROADMAP.md`](docs/ROADMAP.md) (one file per slice under `docs/roadmap/slices/`). Design tokens and UI notes live in [`docs/UI_DESIGN.md`](docs/UI_DESIGN.md). The premium streaming UX redesign (audit, design system, implemented screens) is documented in [`docs/UX_REDESIGN.md`](docs/UX_REDESIGN.md); the first-time user usability audit and its prioritized plan live in [`docs/UX_FIRST_TIME_AUDIT.md`](docs/UX_FIRST_TIME_AUDIT.md). qBittorrent Nova 3 search plugin support is documented in [`docs/SEARCH_PLUGINS.md`](docs/SEARCH_PLUGINS.md); video-only Discover, classification, subtitles and artwork are documented in [`docs/MEDIA.md`](docs/MEDIA.md).

## Prerequisites (Linux)

- Rust toolchain with edition 2024 support (`cargo`, `rustc`).
- Native `libmpv` development/runtime library (`libmpv.so` / `libmpv.so.2`).
  - Debian/Ubuntu: `sudo apt install libmpv-dev mpv`
  - Fedora: `sudo dnf install mpv-libs-devel`
  - Arch: `sudo pacman -S mpv`
- Linux display server: **native Wayland first, X11 as the fallback**
  ([ADR 0006](docs/adr/0006-windowing-wayland-first.md)).
  - Wayland: libmpv renders frames through its software render API
    (`MPV_RENDER_API_TYPE_SW`, tested with mpv 0.42) and GPUI paints them
    inside the window, which also allows state overlays on the video. The
    software path is CPU-bound and capped at 960 px on the longest side.
  - X11/XWayland: native mpv `wid` embedding into a dedicated child window.
  - `TVP_WINDOWING=wayland|x11` (or `TVP_FORCE_WAYLAND=1` / `TVP_FORCE_X11=1`) forces one backend.
  - `TVP_VIDEO_EXTENSIONS=mkv,mp4,...` overrides the video extension list
    (the persisted Settings value takes precedence when set)
  - `TVP_TMDB_API_KEY`, `TVP_OMDB_API_KEY`, `TVP_TMDB_BASE_URL`,
    `TVP_TMDB_IMAGE_BASE`, `TVP_OMDB_BASE_URL`, `TVP_TVMAZE_BASE_URL` and
    `TVP_ANILIST_BASE_URL` configure the optional external metadata providers
    and streaming availability (off unless enabled in Settings; see
    [`docs/INTEGRATIONS.md`](docs/INTEGRATIONS.md))
- Python **3.13+** (CPython) for qBittorrent search plugins. Upstream Nova 3
  declares `requires-python = ">=3.13"`; the app detects `TVP_PYTHON`, then
  `python3`, `python3.14`, `python3.13`. Without a suitable Python the rest of
  the app works and the Search screen explains what to install.
- `ffmpeg` is only needed to generate media fixtures for tests, not at runtime.

## Prerequisites (Windows)

Windows 10/11 x86_64 is a supported release target alongside Linux.

- Rust toolchain with the MSVC target (Visual Studio Build Tools with the C++
  workload — they also provide the `dumpbin`/`lib` tools used to build
  `mpv.lib`).
- libmpv, provisioned once per clone (downloads the Windows mpv-dev archive
  from shinchiro's mpv builds into `target/mpv/`, extracts `libmpv-2.dll` and
  generates the MSVC import library `mpv.lib`):

  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/fetch-mpv-windows.ps1
  ```

  `build.rs` links `target/mpv/mpv.lib` (or `MPV_LIBS`) and copies
  `libmpv-2.dll` next to the built exe so `cargo run` and `cargo test` work.
- Python **3.13+** (CPython) for qBittorrent search plugins. The app detects
  `TVP_PYTHON`, then `python`, `python3`, `python3.14`, `python3.13` and the
  `py` launcher (resolved to an absolute path); without one the rest of the app
  works and the Search screen explains what to install.
- `ffmpeg` is only needed to generate media fixtures for tests.

## Build and run

```sh
cargo build --release --locked
./target/release/torrent-video-player
```

On Windows:

```powershell
cargo build --release --locked
.\target\release\torrent-video-player.exe
```

Package a release archive with `./scripts/package-linux.sh` (Linux) or
`powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1`
(Windows); see [`docs/PACKAGING.md`](docs/PACKAGING.md).

For UI work, the dev profile is also usable for frame-time checks (app code
`opt-level = 1`, dependencies `opt-level = 2`):

```sh
TVP_DEBUG_BRIDGE=0 cargo run
```

Open a local file directly:

```sh
./target/release/torrent-video-player --open /path/to/video.mp4
```

Lifecycle log: every launch writes `<data dir>/app.log`
(`~/.local/share/torrent-video-player/app.log` by default on Linux,
`%APPDATA%\torrent-video-player\app.log` on Windows), truncating the
previous file. Entries are structured with UTC timestamp (milliseconds),
severity, component and correlation ID (`cmd-N`, `evt-N`, `ui-N`), recording
boot/platform info, commands, backend events, torrent/download/playback
transitions, restores, bridge/UI actions, errors and shutdown with magnet/URL
secrets redacted. `RUST_LOG=debug cargo run` additionally streams tracing
output to stderr.

### Debug bridge and UI inspection (development builds only)

Debug builds (`cargo build` / `cargo run`, where `debug_assertions` is on)
use optimized dependencies and lightly optimized app code (`Cargo.toml` dev
profile) so `cargo run` is fast enough to judge the UI. For an honest
interactive performance profile without the forced accessibility tree, run
`TVP_DEBUG_BRIDGE=0 cargo run`. Debug builds also expose a local JSON Lines
debug bridge over a user-only Unix socket
(`$XDG_RUNTIME_DIR/torrent-video-player/debug.sock`, or
`<data dir>/debug/debug.sock`), force GPUI's accessibility tree, and add a
`Ctrl+Shift+D` component-bounds overlay. An AI agent or developer can query
`get_ui_tree`, `get_ui_state`, `get_logs`, `get_errors`, `get_screenshot`, then
drive `click`, `type_text` and `press_key` by stable component IDs and verify
the result with a follow-up snapshot. Set `TVP_DEBUG_BRIDGE=0` to disable it or
`TVP_DEBUG_SOCKET` to override the path. Release builds compile the bridge out
and never create a socket. See [`docs/DEBUG_BRIDGE.md`](docs/DEBUG_BRIDGE.md)
for the protocol, command list, UI ID registry, architecture, limitations and
test coverage.

## Tests

```sh
cargo test
cargo test --test debug_ui        # GPUI interaction tests (debug bridge/overlay)
cargo test --test search_plugins  # qBittorrent Nova plugin compatibility
cargo test --test search_handoff  # search result -> torrent engine -> playback
cargo test --test media_pipeline   # video-only Discover, classification, subtitles, artwork
cargo test --test external_metadata # optional external metadata flow against a mock TMDB server
cargo test --test providers          # TVmaze, AniList, availability, caching/quota, redaction (mock servers)
TVP_VOBSUB_SAMPLE_IDX=/path/to/sample.idx cargo test --test media_pipeline real_vobsub -- --ignored
cargo test --test ui_screenshots -- --ignored --nocapture  # render real UI pixels to target/ui-screens/
```

Community plugin smoke test (needs network and downloaded plugin `.py` files):

```sh
TVP_REAL_PLUGIN_DIR=/path/to/plugins TVP_REAL_PLUGIN_QUERY=ubuntu \
  cargo test --test search_plugins real_community_plugins -- --ignored --nocapture
```

Tests generate small MP4/MKV/WebM fixtures with `ffmpeg` and seed torrents on
loopback. Codec-specific tests (HEVC, AV1) skip with a message when the local
`ffmpeg` lacks the encoder. `tests/debug_ui.rs` uses GPUI's `test-support`
dev-dependency to drive the real layout/accessibility tree and input dispatch.

`tests/debug_ui.rs` proves structure, not looks. For the pixels,
`tests/ui_screenshots.rs` renders the real windows offscreen through GPUI's
headless WGPU renderer and writes PNGs to `target/ui-screens/` (home, library,
downloads, torrent details, Discover duplicates, player episodes, episode menu,
end card, plus library and Discover at 600x900 for the compact layouts). The
player shots need `ffmpeg`.

Each shot is compared with a stored baseline, so a visual change fails the run
with the changed share of pixels and the box that moved, plus a magenta mask in
`target/ui-screens/diff/`. The first run seeds the baseline; `TVP_UPDATE_SCREENSHOTS=1`
accepts new pixels, and `TVP_UI_BASELINE_DIR=<dir>` keeps baselines somewhere
that survives `cargo clean` (or in version control). Up to 0.2% of pixels may
differ, ignoring per-channel steps of 8/255, because anti-aliasing is not stable
across machines. A pure accent-colour change trips it at ~0.7%.

A GitHub Actions workflow exists with the same checks plus the screenshot gate,
but it is **disabled** until there is a release or the repository goes public
(`docs/CI.md` says why and when to re-enable it). Run the commands above locally
in the meantime.

## Using the app

- **Add Video** (always in the top navigation bar and on Home): paste clipboard text with
  **Paste** or type a magnet link, a `.torrent` path or HTTP(S) `.torrent` URL
  and press Enter or **Add**, or use
  **Open video file…** / **Open .torrent file…**, or drop a file anywhere on the
  window. Escape closes the dialog. Press `Ctrl/Cmd+V` to paste into fields;
  text fields support caret editing, selection, Backspace/Delete and navigation.
- **Home**: Continue Watching hero for the most recent video, plus Recently
  watched, Downloading and Your Library shelves. With nothing added yet it
  shows a guided empty state.
- **Torrent details**: for multi-video torrents, a simplified list of the video
  files with Play per file and **Select all videos**; non-video files and
  technical data (info hash, file sizes, peer stats) sit behind **Technical
  details**. Single-video torrents skip this screen: the video is selected and
  played automatically.
- **Downloads**: progress, pause/resume, play as soon as enough data is
  available, retry after failure, and remove, with **Comfortable / Compact**
  density chips. Queue priority (0–9, the order queued downloads start in),
  delete-files and raw stats live behind the row's **More** disclosure.
- **Playback downloads**: while a video plays the session speed cap is lifted,
  the video gets the highest queue priority, unrelated downloads pause and only
  the following episode downloads in the background; leaving the player restores
  the low-priority limit and resumes what it paused. See
  [`docs/DOWNLOAD_PRIORITY.md`](docs/DOWNLOAD_PRIORITY.md).
- **Library**: media items organized as Movies & Videos, TV Shows & Anime
  (grouped by season with episode rows) and Other videos, with portrait poster
  artwork, subtitles detected per item and Details for correcting the category,
  choosing or resetting the poster, attaching/detaching subtitles and setting a
  preferred subtitle. Below that, the raw torrent and local-file sections keep
  their filter (all/torrents/local) and sort (recent/name/size) chips.
- **History**: full "Recently watched" list with saved positions, reached from
  Home (**See all**), with per-entry **Remove** and **Clear history**.
- **Player**: Space play/pause (replay at the end), Left/Right seek, Up/Down
  volume, `f` fullscreen, Escape leave fullscreen, `s` stop. Speed, audio-track
  and subtitle pickers, volume level, mute, and a technical **Info** panel with
  peers, pieces and rates. Embedded subtitle tracks and external subtitle files
  are listed separately; external files are fetched from the torrent only when
  selected (with VobSub `.idx/.sub` companions), and subtitle delay (±0.5 s)
  and font size are adjustable. The Info panel also shows the media poster and
  classification when available. While streaming a torrent, a **Torrent N%**
  download-progress chip is shown next to the playback status so torrent
  transfer and player buffering are distinguishable. Controls auto-hide after
  3 s while playing and stay visible when paused or not playing; move the
  pointer over the video or window,
  or press a playback key, to show them. The app always opens on **Home**:
  nothing resumes by itself, and a video resumes at its saved position when you
  open it again (the position setting and autoplay decide the details).
- **Discover (Search)**: a cinematic streaming discovery view over
  qBittorrent-compatible search plugins. Header **Discover** /
  *Find something worth watching.*, a large search field with embedded Lucide
  search icon, `Ctrl K` shortcut hint and accent Search button, compact
  underline category tabs (All, Anime, Movies, TV Shows, Music — switching
  tabs re-runs the current query for that Nova category; non-video categories
  such as books, games, pictures and software are not offered),
  and a collapsed **Filters** drawer with torrent sources, content types,
  minimum seeders, file size, sort and **Video torrents only**. Sources are
  searched in a bounded pool and each engine's results stream in as it
  finishes, so fast sources show first and a slow or failing plugin never
  holds the page back (failures are logged and named in one muted note). The
  grid renders 20 results per page: scrolling to the bottom or **Show more
  results (N left)** reveals the next page, and only the revealed results are
  queued for metadata inspection, so a 1000-result search stays responsive
  and never floods the torrent inspector. Sources are queued by a persisted
  per-category reliability score (outcome, relative speed and yield), the
  weakest engine is retried first every fifth search, and historically slow
  engines get a shorter timeout. Each plugin row on the **Plugins** list shows
  that score (score bar, Trusted/Learning badge, searches, ok/failed/timed-out
  counts, average and last latency, last-run results) with **Reset score**,
  plus the last-updated and installed dates and the labelled update source
  (URL or local-file status).
  The install field accepts multiple plugin URLs separated by commas or new
  lines (pasted lists work) under one trust confirmation; repeated URLs are
  deduplicated and URLs already installed from the same source are skipped as
  already installed. The confirmation dialog keeps large URL lists in a
  scrollable panel, bulk installs report live done/total progress while they
  run, and legacy plugins that import `helpers.headers` still load. Installed
  plugins are shown as a sortable list and the
  plugins installed from a URL can be updated from their saved source URL with
  **Update** on each row or **Check for updates** for all of them; plugins can
  also be selected across searches (selection survives query/filter changes,
  **Select all results** adds the current results, and bulk **Enable / Disable
  / Remove selected** actions apply to every selected plugin even when hidden
  by the current query); automatic
  updates run on startup and every 24 hours while the **Auto-update plugins**
  setting is on (Settings → Search, on by default). With **Auto-disable
  unreliable plugins** on (Settings → Search, on by default), a finished,
  non-cancelled search disables enabled plugins after 5+ samples with under
  30% success across the categories they support, while a healthy supported
  category (3+ samples, 30%+) protects the plugin; the app reports which
  plugins were disabled and they can be re-enabled on the Plugins page. Each
  plugin row also has a **Test** action that queries predefined terms for its
  video categories only (`movies`, `tv`, `anime`, `music`; games, software,
  books and pictures are ignored) and shows the per-category result count or
  error without affecting reliability scores.
  See [`docs/SEARCH_PLUGINS.md`](docs/SEARCH_PLUGINS.md). Results appear
  as a responsive 16:9 card grid with cached poster artwork or a graceful
  placeholder, cleaned title, year, quality/resolution, size, seeders and
  leechers, source, and **Stream**, **Add**, **Details**, **Description** and
  **Check contents** actions where supported. Skeleton cards load while
  searching, and intentional empty states cover no sources, no search yet, no
  results, adult-hidden results and video-content checking. Every result is
  still checked against its actual torrent file list (magnets resolved
  metadata-only through the existing engine; torrent links fetched through the
  plugin download handler and reused for handoff) with clear *Queued /
  Checking / Not checked / Video detected / No video / Unavailable* states and
  confidence notes. Duplicates merge by infohash while keeping every provider
  link. **Manage plugins** remains accessible from the Discover header. See
  [`docs/SEARCH_PLUGINS.md`](docs/SEARCH_PLUGINS.md) and
  [`docs/MEDIA.md`](docs/MEDIA.md). The shell uses the **Geist** / **Geist Mono**
  fonts and the embedded **gpui-icons** Lucide icon set (`gpuicn.toml`).
- **Settings**: Playback, Downloads, Network, Search, Content & Subtitles,
  Services, Data and About groups — download directory, max concurrent
  downloads, rate limits, resume/restore/autoplay toggles, default search
  category, plugin management shortcut, Auto-update plugins (on by default),
  Auto-disable unreliable plugins (on by default),
  Show adult content (off by default),
  Auto-select subtitles, Preferred subtitle language, the video extension
  list, optional external metadata and streaming availability in **Services**
  (TMDB/OMDb keys stored locally in `providers.json` 0600; keyless opt-in
  TVmaze and AniList; JustWatch-via-TMDB availability links; no keys are
  included in backups, logs or snapshots), and **Data → Back up library… /
  Restore from backup…** for one-file `.tvpbackup` snapshots of the library,
  plugins, posters and torrent state (see [`docs/BACKUP.md`](docs/BACKUP.md)
  and [`docs/INTEGRATIONS.md`](docs/INTEGRATIONS.md)). Unsaved edits are called
  out next to **Save changes**.

## Public tracker list

When a magnet, torrent URL or `.torrent` file is added, the app automatically
appends the curated public tracker list from
[`ngosang/trackerslist`](https://github.com/ngosang/trackerslist)
(`trackers_best_ip.txt`) to the torrent's existing trackers. The same file is
fetched from these mirrors, raced in parallel with the first valid response
used:

- `https://raw.githubusercontent.com/ngosang/trackerslist/master/trackers_best_ip.txt`
- `https://ngosang.github.io/trackerslist/trackers_best_ip.txt`
- `https://cdn.jsdelivr.net/gh/ngosang/trackerslist@master/trackers_best_ip.txt`

The list is fetched once per run on the first torrent add (or restore), cached
in `torrent-state/trackers_best_ip.txt`, and reused on later adds and offline
starts. Existing torrent trackers are preserved and duplicates are ignored.
If all mirrors are unreachable and there is no cache, adding the torrent still
proceeds without extra trackers. Local/test torrent sessions never fetch the
list. The metadata-only inspection used by Discover applies the same list so
magnet previews resolve faster.

## Data locations

- Metadata database: `~/.local/share/torrent-video-player/library.sqlite3`
- Search plugins: `~/.local/share/torrent-video-player/search/` (`nova3/` =
  vendored Nova runtime + `engines/`, `plugin-home/` = the `$HOME` plugin
  processes see, `work/` = per-run scratch directories, `torrents/` =
  torrents downloaded through plugin handlers)
- Torrent resume state: `~/.local/share/torrent-video-player/torrent-state/`
- Thumbnails: `~/.local/share/torrent-video-player/thumbnails/`
- Cached artwork: `~/.local/share/torrent-video-player/artwork/` (validated
  poster renderings + preserved original images)
- Retrieved subtitle files: `~/.local/share/torrent-video-player/subtitles/`
- Metadata inspections and media-library items (classification, subtitle and
  artwork associations) live in SQLite tables `media_inspections` and
  `media_items`
- Lifecycle log: `~/.local/share/torrent-video-player/app.log` (replaced on each boot)
- Debug bridge socket (debug builds): `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock`
  or `~/.local/share/torrent-video-player/debug/debug.sock`
- Debug screenshots (debug builds): `~/.local/share/torrent-video-player/debug/screenshots/`
- Default downloads: `~/Downloads/TorrentVideoPlayer`
  (`dirs::download_dir()`), overridable in Settings.

## Licence

Torrent Video Player is free software licensed under the GNU General Public
License, version 2 or (at your option) any later version
(`GPL-2.0-or-later`). See [`LICENSE`](LICENSE).

## Packaging and licensing

See [`docs/PACKAGING.md`](docs/PACKAGING.md),
[`docs/LICENSE-AUDIT.md`](docs/LICENSE-AUDIT.md) and `docs/adr/`. Build a
release archive with:

```sh
./scripts/package-linux.sh     # verified
```

macOS (`scripts/package-macos.sh`) and Windows
(`scripts/package-windows.ps1`) drafts exist but have never been run; see the
portability status in `docs/PACKAGING.md`.

## Architecture

Modular monolith: `src/core` (commands/events/state), `src/torrent`
(librqbit), `src/streaming` (mpv custom protocol + `VideoSource`),
`src/playback` (player controller), `src/persistence` (SQLite), `src/library`,
`src/search` (qBittorrent Nova 3 plugin manager, result parser, isolated
Python worker runner; vendored runtime in `assets/nova3/`), `src/media` (asset
rules, classification, subtitles, artwork validation, media items, optional
external metadata), `src/ui` (including
component registry and debug overlay), `src/debug` (development-only
snapshot/bridge/actions/screenshot), coordinated by `src/coordinator.rs`. Feature specs and tickets live in `.scratch/`; see
[`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).
