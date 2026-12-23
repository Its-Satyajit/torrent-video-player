# Installation

## Prerequisites (Linux, current supported platform)

- Rust toolchain with edition 2024 support (`cargo`, `rustc`).
- Native `libmpv` development/runtime library (`libmpv.so` / `libmpv.so.2`).
  - Debian/Ubuntu: `sudo apt install libmpv-dev mpv`
  - Fedora: `sudo dnf install mpv-libs-devel`
  - Arch: `sudo pacman -S mpv`
- Linux display server: **native Wayland first, X11 as the fallback**
  ([ADR 0006](../decisions/0006-windowing-wayland-first.md)).
  - Wayland: libmpv renders frames through its software render API
    (`MPV_RENDER_API_TYPE_SW`, tested with mpv 0.42) and GPUI paints them
    inside the window, which also allows state overlays on the video. The
    software path is CPU-bound and capped at 960 px on the longest side.
  - X11/XWayland: native mpv `wid` embedding into a dedicated child window.
  - `TVP_WINDOWING=wayland|x11` forces a backend (aliases: `TVP_FORCE_WAYLAND=1`,
    `TVP_FORCE_X11=1`); `TVP_VIDEO_EXTENSIONS` overrides the video extension
    list; the `TVP_TMDB_*` / `TVP_OMDB_*` / `TVP_TVMAZE_*` / `TVP_ANILIST_*`
    variables configure the optional metadata providers (off unless enabled in
    Settings). Every variable, with defaults and consumers, is listed in the
    [configuration reference](../engineering/configuration.md); provider
    behaviour is in [`docs/INTEGRATIONS.md`](../product/features/integrations.md)
- Python **3.13+** (CPython) for qBittorrent search plugins. Upstream Nova 3
  declares `requires-python = ">=3.13"`; the app checks `TVP_PYTHON` first,
  then `python3`, `python3.14`, `python3.13` (see the
  [configuration reference](../engineering/configuration.md)). Without a suitable Python the rest of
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
- Python **3.13+** (CPython) for qBittorrent search plugins. The app checks
  `TVP_PYTHON`, then `python`, `python3`, `python3.14`, `python3.13` and the
  `py` launcher (resolved to an absolute path); without one the rest of the
  app works and the Search screen explains what to install.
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
(Windows); see [`docs/engineering/cross-platform.md`](../engineering/cross-platform.md).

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
and never create a socket. See [`docs/DEBUG_BRIDGE.md`](../DEBUG_BRIDGE.md)
for the protocol, command list, UI ID registry, architecture, limitations and
test coverage.
