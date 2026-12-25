<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/icons/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/icons/logo-light.svg">
    <img src="assets/icons/logo-light.svg" alt="Torrent Video Player" width="420">
  </picture>
</p>

# Torrent Video Player

Torrent Video Player is a desktop player for BitTorrent video. Add a magnet link
or a `.torrent` file, choose the videos to download, and play them in the same
app before the download finishes. Seeking into pieces that have not arrived yet
works too. Playback runs in-process with libmpv, so the app does not launch an
external player.

The app uses Rust, [GPUI-CE](https://docs.rs/gpui-ce/0.3.0/gpui/),
[librqbit](https://docs.rs/librqbit/9.1.0/librqbit/) and libmpv.

The full documentation index is in [`docs/README.md`](docs/README.md). Design
notes and audits are in [`docs/UI_DESIGN.md`](docs/UI_DESIGN.md),
[`docs/UX_REDESIGN.md`](docs/UX_REDESIGN.md) and
[`docs/UX_FIRST_TIME_AUDIT.md`](docs/UX_FIRST_TIME_AUDIT.md). The roadmap lives at
[`docs/ROADMAP.md`](docs/ROADMAP.md), search plugin details at
[`docs/product/features/search-plugins.md`](docs/product/features/search-plugins.md),
and media handling at [`docs/product/features/media.md`](docs/product/features/media.md).

## Install and run

The Linux and Windows installer scripts download the latest GitHub release,
verify `SHA256SUMS`, and install a per-user copy. They do not need sudo or
administrator rights. Run the same command again to update. The installer
replaces the app files and keeps your library, settings and downloads.

Linux supports x86_64 and aarch64:

```sh
curl -fsSL -o /tmp/install-linux.sh \
  https://github.com/Its-Satyajit/torrent-video-player/releases/latest/download/install-linux.sh
bash /tmp/install-linux.sh
```

Windows supports x86_64. Close the app before you run the installer for an
update:

```powershell
$installer = "$env:TEMP\install-windows.ps1"
Invoke-WebRequest -UseBasicParsing `
  -Uri "https://github.com/Its-Satyajit/torrent-video-player/releases/latest/download/install-windows.ps1" `
  -OutFile $installer
powershell -ExecutionPolicy Bypass -File $installer
```

Release assets also include the archives for manual installation:
`torrent-video-player-<version>-linux-x86_64.tar.gz` and
`torrent-video-player-<version>-windows-x86_64.zip`, plus both installer scripts
and `SHA256SUMS`.

### Windows notes

Windows builds support x86_64 Windows 10 and Windows 11. The portable ZIP
contains `torrent-video-player.exe` and `libmpv-2.dll`. Keep both files in the
same folder. The app loads `libmpv-2.dll` from the executable's directory.

If you use the installer script, it extracts the package to
`%LOCALAPPDATA%\Programs\TorrentVideoPlayer` and creates a **Torrent Video Player**
shortcut in the Start Menu. It does not require administrator rights. Close the
app before running the installer again to update.

Windows releases are not code signed yet, so SmartScreen may warn on first
launch. Choose **More info** and **Run anyway** if you trust the release. The
Windows package includes the mpv runtime and codecs. Python 3.13 or later is
needed only for qBittorrent search plugins.

For prerequisites, building from source and the first launch, see
[`docs/getting-started/installation.md`](docs/getting-started/installation.md).
For the first-run experience, see
[`docs/getting-started/first-run.md`](docs/getting-started/first-run.md).

## Tests

Test strategy, commands and screenshot or accessibility recipes are in
[`docs/engineering/testing.md`](docs/engineering/testing.md). The debug bridge
and its interaction tests are in
[`docs/engineering/debug-bridge.md`](docs/engineering/debug-bridge.md).

```sh
cargo test
cargo fmt --check && cargo clippy --tests
```

## Using the app

### Add Video

The top navigation bar and Home both have **Add Video**. Paste a magnet link, a
`.torrent` path or an HTTP(S) `.torrent` URL, then press Enter or **Add**. You
can also use **Open video file…**, **Open .torrent file…**, or drop a file
anywhere on the window. Escape closes the dialog. `Ctrl/Cmd+V` pastes into a
field. Text fields support caret editing, selection, Backspace, Delete and
navigation.

### Home

Home shows Continue Watching for the most recent video, plus Recently watched,
Downloading and Your Library shelves. With no items, it shows a guided empty
state.

### Torrent details

For a multi-video torrent, the details screen lists the video files with a Play
action for each file and a **Select all videos** action. Non-video files and
technical data such as info hash, file sizes and peer stats are under
**Technical details**. A single-video torrent skips this screen, selects the
video and starts it automatically.

### Downloads

Downloads shows progress and provides pause, resume, play, retry and remove
actions. The **Comfortable** and **Compact** chips switch the row density.
Queue priority runs from 0 to 9 and controls the order queued downloads start.
Delete-files and raw stats are under each row's **More** disclosure.

While a video plays, the session speed cap is lifted, the video gets the highest
queue priority, unrelated downloads pause, and only the next episode downloads
in the background. Leaving the player restores the low-priority limit and
resumes paused downloads. See
[`docs/DOWNLOAD_PRIORITY.md`](docs/DOWNLOAD_PRIORITY.md).

### Library

Library groups media into Movies & Videos, TV Shows & Anime and Other videos.
Series are grouped by season with episode rows. Each item has portrait poster
artwork, detected subtitles and a Details dialog for category correction, poster
selection or reset, subtitle attachment, and preferred subtitle selection. The
raw torrent and local-file sections below keep their source filter and sort
chips.

### History

History lists recently watched items with saved positions. Open it from Home
with **See all**. Each entry has **Remove**, and the list has **Clear history**.

### Player

Space plays or pauses, and replays at the end. Left and Right seek. Up and Down
change volume. `f` enters or leaves fullscreen, Escape leaves fullscreen, and `s`
stops playback. The player also has speed, audio-track and subtitle pickers,
volume and mute controls, and an **Info** panel with peers, pieces and rates.

Embedded subtitle tracks and external subtitle files appear separately.
External subtitles are fetched from the torrent only when selected. VobSub
`.idx` and `.sub` companions are supported. Subtitle delay changes in 0.5 second
steps, and font size is adjustable. The Info panel shows the media poster and
classification when available.

When streaming a torrent, a **Torrent N%** chip beside the playback status shows
download progress. Player controls hide after 3 seconds while playing and stay
visible when paused or stopped. Move the pointer over the video or window, or
press a playback key, to show them. The app always opens on Home. A video resumes
at its saved position when you open it again, with the position and autoplay
settings controlling the behavior.

### Discover

Discover searches qBittorrent-compatible search plugins. The header has a
search field, a `Ctrl K` shortcut hint and a Search button. Category tabs include
All, Anime, Movies, TV Shows and Music. Switching tabs reruns the current query
for that Nova category. Non-video categories such as books, games, pictures and
software are not shown.

A collapsed **Filters** drawer contains torrent sources, content types, minimum
seeders, file size, sort and **Video torrents only**. Enabled sources run in a
bounded pool. Results stream in as each engine finishes, so fast sources appear
first and a slow or failing plugin does not block the page. Failures are logged
and listed in one muted note.

The grid shows 20 results per page. Scroll to the bottom or use **Show more
results (N left)** to load the next page. Only revealed results are queued for
metadata inspection.

Sources use a persisted reliability score based on outcome, speed and result
count. The weakest engine is retried first on every fifth search. Slow engines
receive a shorter timeout. Each row on the **Plugins** page shows the score,
Trusted or Learning badge, search count, ok, failed and timed-out counts, average
and last latency, and last-run results. The row also has **Reset score**, the
last-updated and installed dates, and the update source.

The plugin install field accepts multiple URLs separated by commas or new lines.
Repeated URLs are ignored, and URLs already installed from the same source are
skipped. A confirmation dialog lists large URL sets in a scrollable panel. Bulk
installs show live progress and report failures per URL. Installed plugins appear
in a sortable list.

Plugins installed from a URL can be updated from their saved source. Use
**Update** on a row or **Check for updates** for all plugins. Selection survives
query and filter changes. **Select all results** adds the current results, and
bulk **Enable**, **Disable** and **Remove selected** actions apply to every
selected plugin, including plugins hidden by the current query.

Automatic plugin updates run on startup and every 24 hours while **Auto-update
plugins** is on under Settings, Search. The setting is on by default. With
**Auto-disable unreliable plugins** enabled, a finished and non-cancelled search
disables an enabled plugin after at least 5 samples with less than 30% success
across its supported categories. A supported category with at least 3 samples
and at least 30% success protects the plugin. The app reports disabled plugins,
and you can re-enable them on the Plugins page. Each plugin row also has a
**Test** action. It queries predefined terms for the plugin's video categories
only. Games, software, books and pictures are ignored. The result shows a count
per category or an error without changing reliability scores.

Results appear as a responsive 16:9 card grid with cached poster artwork or a
placeholder. Cards show the cleaned title, year, quality or resolution, size,
seeders, leechers, source, and supported actions such as **Stream**, **Add**,
**Details**, **Description** and **Check contents**. Skeleton cards appear while
Search runs. Empty states cover missing sources, no query, no results, hidden
adult results and video-content checks.

Each result is checked against its torrent file list. Magnet links resolve
metadata only through the existing engine. Torrent links pass through the plugin
download handler and are reused for handoff. States include Queued, Checking,
Not checked, Video detected, No video and Unavailable, with confidence notes.
Duplicates merge by infohash while keeping every provider link. **Manage plugins**
is also available in the Discover header.

The shell uses Geist and Geist Mono fonts and the embedded gpui-icons Lucide set
defined in `gpuicn.toml`. See
[`docs/product/features/search-plugins.md`](docs/product/features/search-plugins.md)
and [`docs/product/features/media.md`](docs/product/features/media.md).

### Settings

Settings groups controls under Playback, Downloads, Network, Search, Content &
Subtitles, Services, Data and About.

Playback and Downloads include the download directory, maximum concurrent
downloads, rate limits, and resume, restore and autoplay toggles. Search contains
the default search category, the plugin management shortcut, Auto-update plugins
and Auto-disable unreliable plugins. Content & Subtitles contains Show adult
content, Auto-select subtitles, preferred subtitle language and the video
extension list.

Services holds optional metadata and streaming availability settings. TMDB and
OMDb keys are stored locally in `providers.json` with mode 0600. TVmaze and
AniList are keyless and opt-in. JustWatch availability data comes through TMDB.
Keys are not included in backups, logs or snapshots. See
[`docs/INTEGRATIONS.md`](docs/product/features/integrations.md).

Data contains **Back up library…** and **Restore from backup…** for one-file
`.tvpbackup` snapshots of the library, plugins, posters and torrent state. See
[`docs/BACKUP.md`](docs/BACKUP.md). About shows the version and licence, plus
**Updates**. The app checks GitHub Releases on startup and every 24 hours,
downloads the matching package, and installs it on the next launch. Unsaved
changes appear next to **Save changes**.

## Public tracker list

When you add a magnet, torrent URL or `.torrent` file, the app appends the public
tracker list from
[`ngosang/trackerslist`](https://github.com/ngosang/trackerslist)
(`trackers_best_ip.txt`) to the torrent's existing trackers. The app fetches the
file from these mirrors in parallel and uses the first valid response:

- `https://raw.githubusercontent.com/ngosang/trackerslist/master/trackers_best_ip.txt`
- `https://ngosang.github.io/trackerslist/trackers_best_ip.txt`
- `https://cdn.jsdelivr.net/gh/ngosang/trackerslist@master/trackers_best_ip.txt`

The app fetches the list once per run on the first torrent add or restore. It
caches the list at `torrent-state/trackers_best_ip.txt` and reuses it on later
adds and offline starts. Existing trackers are kept and duplicates are ignored.
If every mirror fails and no cache exists, the add still proceeds without extra
trackers. Local and test torrent sessions never fetch the list. The
metadata-only inspection used by Discover applies the same list so magnet
previews resolve faster.

## Data locations

On Linux, app data lives under `~/.local/share/torrent-video-player`. On Windows,
app data lives under `%APPDATA%\torrent-video-player`. The default download
folder is `~/Downloads/TorrentVideoPlayer` on Linux and
`%USERPROFILE%\Downloads\TorrentVideoPlayer` on Windows.

- Metadata database: `~/.local/share/torrent-video-player/library.sqlite3` on Linux, `%APPDATA%\torrent-video-player\library.sqlite3` on Windows
- Search plugins: `~/.local/share/torrent-video-player/search/`
  - `nova3/` contains the vendored Nova runtime and `engines/`
  - `plugin-home/` is the `$HOME` that plugin processes see
  - `work/` contains per-run scratch directories
  - `torrents/` contains torrents downloaded through plugin handlers
- Torrent resume state: `~/.local/share/torrent-video-player/torrent-state/`
- Thumbnails: `~/.local/share/torrent-video-player/thumbnails/`
- Cached artwork: `~/.local/share/torrent-video-player/artwork/`
- Retrieved subtitle files: `~/.local/share/torrent-video-player/subtitles/`
- Media inspections and library items: SQLite tables `media_inspections` and
  `media_items`
- Lifecycle log: `~/.local/share/torrent-video-player/app.log`, replaced on each
  boot
- Debug bridge socket in debug builds:
  `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock` or
  `~/.local/share/torrent-video-player/debug/debug.sock`
- Debug screenshots in debug builds:
  `~/.local/share/torrent-video-player/debug/screenshots/`
- Default downloads: `~/Downloads/TorrentVideoPlayer` on Linux or
  `%USERPROFILE%\Downloads\TorrentVideoPlayer` on Windows, from
  `dirs::download_dir()` and configurable in Settings

## Licence

Torrent Video Player is free software under the GNU General Public License,
version 2 or any later version (`GPL-2.0-or-later`). See [`LICENSE`](LICENSE).

## Packaging and licensing

See [`docs/PACKAGING.md`](docs/engineering/cross-platform.md),
[`docs/LICENSE-AUDIT.md`](docs/engineering/license-audit.md) and `docs/decisions/`.
Build a release archive with:

```sh
./scripts/package-linux.sh
```

The Windows package script is `scripts/package-windows.ps1`, verified on
2026-12-23. It builds the zip and provisions libmpv itself. The macOS script is
`scripts/package-macos.sh` and remains an unrun draft. See the portability status
in [`docs/engineering/cross-platform.md`](docs/engineering/cross-platform.md).

## Architecture

The app is a modular monolith coordinated by `src/coordinator.rs`. Module
boundaries, service split and data flow are in
[`docs/engineering/architecture.md`](docs/engineering/architecture.md). The media
layer is in
[`docs/engineering/media-architecture.md`](docs/engineering/media-architecture.md).
Feature specs and tickets live in the local, uncommitted `.scratch/` directory.
See [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md). Internal note
paths mentioned in docs are not part of this repository.
