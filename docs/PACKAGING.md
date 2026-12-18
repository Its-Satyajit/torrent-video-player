# Packaging (Linux)

The supported development platform is Linux. Windows and macOS packaging are
future work.

## Runtime dependencies

| Dependency | Purpose | Notes |
|---|---|---|
| `libmpv.so.2` (mpv) | Media decoding, playback, audio, video rendering | Linked at runtime via `libmpv-sys`; installed system-wide, not bundled. Native Wayland needs libmpv's software render API (`MPV_RENDER_API_TYPE_SW`; tested with mpv 0.42). |
| Native Wayland or X11/XWayland display | GPUI window + video output | Native Wayland is preferred when `WAYLAND_DISPLAY` is set: libmpv renders software frames into GPUI images (CPU-bound, capped at 960 px longest side). X11/XWayland falls back to mpv `wid` embedding. Force one with `TVP_WINDOWING=wayland|x11` (ADR 0006). |
| Audio server (PipeWire/PulseAudio/ALSA) | Audio output | Provided through mpv. |
| glibc / GPU drivers | OpenGL/Vulkan for GPUI | Provided by the distribution. |

`ffmpeg` is a test-only dependency for generating fixtures.

Native Wayland video playback is supported through libmpv's software render
API while X11/XWayland remains the preferred Linux path when available. A
GPU-accelerated Wayland path via libmpv's OpenGL Render API remains future
work.

The app does not bundle codecs or libmpv. Codec support is whatever the
installed mpv build supports; the app reports unsupported/corrupt media as a
playback error instead of crashing.

## Build

```sh
cargo build --release --locked
```

## Package

```sh
./scripts/package-linux.sh
```

Produces `dist/torrent-video-player-<version>-linux-<arch>.tar.gz` containing:

- `bin/torrent-video-player`
- `share/applications/torrent-video-player.desktop`
- `share/licenses/` with the Geist OFL text, Lucide ISC licence and Feather MIT notice
- `README.md`, `LICENSE`, `docs/PACKAGING.md`, `docs/LICENSE-AUDIT.md`

`Cargo.lock` is committed so the locked release build is reproducible from a
fresh clone. `dist/` is generated output and is gitignored. The script does not contact the network beyond Cargo's locked
build and does not vendor libmpv.

## Install (user-local)

```sh
tar -xzf dist/torrent-video-player-*-linux-*.tar.gz -C /tmp/tvp
install -Dm755 /tmp/tvp/bin/torrent-video-player ~/.local/bin/torrent-video-player
install -Dm644 /tmp/tvp/share/applications/torrent-video-player.desktop \
  ~/.local/share/applications/torrent-video-player.desktop
```

System-wide: install the same files under `/usr/local/bin` and
`/usr/local/share/applications`.

## Configuration and data

| Item | Path |
|---|---|
| SQLite metadata (`library.sqlite3`) | `$XDG_DATA_HOME/torrent-video-player/` (default `~/.local/share/torrent-video-player/`) |
| Lifecycle log (`app.log`) | `<data dir>/app.log` (truncated every boot; structured timestamp/severity/component/correlation ID) |
| Debug bridge (debug builds only) | `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock` or `<data dir>/debug/debug.sock`; compiled out of release |
| Debug screenshots (debug builds only) | `<data dir>/debug/screenshots/` |
| Torrent resume state | `<data dir>/torrent-state/` |
| Video thumbnails | `<data dir>/thumbnails/` |
| Downloads | `~/Downloads/TorrentVideoPlayer` by default, configurable in Settings |

Migrations run automatically when the database is opened. A corrupt or
unavailable database does not crash startup; the app runs without persistence
and reports the failure.

## Upgrade behaviour

Replace the binary (and desktop file). Existing database, resume state and
downloads are left in place. New migrations apply on next launch. An abrupt
termination mid-download is recovered from SQLite + librqbit resume state on
restart; partial files are re-verified by the torrent engine, not trusted by
size alone.

## Version scope

- Linux only for this release; single binary per architecture.
- Native dependency packaging is documented and checked by the script (it
  warns if `libmpv` is not resolvable).
- Licence decision for mpv distribution is tracked in
  [`LICENSE-AUDIT.md`](LICENSE-AUDIT.md).
