# Torrent Video Player

Native desktop player for BitTorrent video: add a magnet link or `.torrent`,
inspect files, select one or more videos to download, and watch them inside the
app before the download finishes — including seeking into pieces that have not
arrived yet. Playback runs in-process via libmpv; no external player is
launched.

Stack: Rust · [GPUI-CE](https://docs.rs/gpui-ce/0.3.0/gpui/) · [librqbit](https://docs.rs/librqbit/9.1.0/librqbit/) · libmpv.
The roadmap index and slice acceptance criteria live in [`docs/ROADMAP.md`](docs/ROADMAP.md) (one file per slice under `docs/roadmap/slices/`). Design tokens and UI notes live in [`docs/UI_DESIGN.md`](docs/UI_DESIGN.md).

## Prerequisites (Linux, current supported platform)

- Rust toolchain with edition 2024 support (`cargo`, `rustc`).
- Native `libmpv` development/runtime library (`libmpv.so` / `libmpv.so.2`).
  - Debian/Ubuntu: `sudo apt install libmpv-dev mpv`
  - Fedora: `sudo dnf install mpv-libs-devel`
  - Arch: `sudo pacman -S mpv`
- Linux display server: X11/XWayland is preferred when `DISPLAY` is set
  (native mpv `wid` embedding). Native Wayland is also supported: libmpv
  renders frames through its software render API (`MPV_RENDER_API_TYPE_SW`,
  tested with mpv 0.42) and GPUI paints them inside the window; the software
  path is CPU-bound and capped at 960 px on the longest side.
  `TVP_FORCE_WAYLAND=1` forces the native Wayland path.
- `ffmpeg` is only needed to generate media fixtures for tests, not at runtime.

## Build and run

```sh
cargo build --release --locked
./target/release/torrent-video-player
```

Open a local file directly:

```sh
./target/release/torrent-video-player --open /path/to/video.mp4
```

Debug logging: `RUST_LOG=debug cargo run`.

## Tests

```sh
cargo test
```

Tests generate small MP4/MKV/WebM fixtures with `ffmpeg` and seed torrents on
loopback. Codec-specific tests (HEVC, AV1) skip with a message when the local
`ffmpeg` lacks the encoder.

## Using the app

- **Home**: paste a magnet link, `.torrent` path, or HTTP(S) `.torrent` URL, or
  open a local video path.
- **Torrent details**: inspect the file tree, select one or more files with
  Select/Deselect, choose the primary video and play any selected video, choose
  a download directory, start or pause.
- **Downloads**: progress, speeds, peers, pause/resume/remove, retry,
  Prioritize/Normal priority for the download queue, and video thumbnails.
- **Library**: wrapping media-card grid for torrents and local files with
  thumbnails, status badges, progress and actions.
- **History**: recent playback with saved positions and Continue actions.
- **Player**: Space play/pause, Left/Right seek, Up/Down volume, `f` fullscreen,
  Escape leave fullscreen, `s` stop. Controls auto-hide after 3 s while playing
  and stay visible when paused or not playing; move the pointer over the video
  or window, or press a playback key, to show them. On startup the most recent
  playback is restored (position and autoplay follow Settings).
- **Settings**: download directory, max concurrent downloads, upload/download
  rate limits, resume/restore/autoplay toggles.

## Data locations

- Metadata database: `~/.local/share/torrent-video-player/library.sqlite3`
- Torrent resume state: `~/.local/share/torrent-video-player/torrent-state/`
- Thumbnails: `~/.local/share/torrent-video-player/thumbnails/`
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
./scripts/package-linux.sh
```

## Architecture

Modular monolith: `src/core` (commands/events/state), `src/torrent`
(librqbit), `src/streaming` (mpv custom protocol + `VideoSource`),
`src/playback` (player controller), `src/persistence` (SQLite), `src/library`,
`src/ui`, coordinated by `src/coordinator.rs`. Feature specs and tickets live
in `.scratch/`; see [`docs/agents/issue-tracker.md`](docs/agents/issue-tracker.md).
