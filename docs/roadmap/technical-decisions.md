# Technical decisions and evidence

Research checked: **16 December 2026**.

| Component | Candidate | Verified information |
|---|---|---|
| UI | GPUI-CE 0.3.0 | Native GPU-rendered UI and background task support |
| Torrent | librqbit 9.1.0 | Session management, file selection, streaming |
| Media | libmpv2 7.0.1 | Playback, custom rendering and stream protocols |
| Async | Tokio | Used by librqbit |
| Persistence | SQLite | Application metadata and history |
| Serialization | Serde | Configuration and data models |
| Logging | tracing | Application diagnostics |
| Alternative media engine | GStreamer 0.25.x | Random-access application-provided streams |

## 2.1 Why librqbit?

Evidence: [librqbit documentation](https://docs.rs/librqbit/9.1.0/librqbit/)

Its documented functionality includes:

- `Session` for managing torrent downloads.
- `AddTorrent` for adding torrents.
- `ManagedTorrent` for inspecting individual torrents.
- `ManagedTorrent::stream(file_id)` for opening a selected torrent file as a stream.
- File selection and download control through session APIs.

The project also documents streaming with piece prioritization and seeking.

**Conclusion:** There is little reason to implement a custom BitTorrent engine or your own piece scheduler for the first release.

Evidence strength: **Documented capability.**

## 2.2 Why libmpv?

Evidence: [libmpv2 documentation](https://docs.rs/libmpv2/7.0.1/libmpv2/)

It provides a Rust interface to the libmpv media engine.

Relevant capabilities:

- Play and pause.
- Seek.
- Playback properties and events.
- Audio and video decoding.
- Custom stream protocols.
- Custom rendering.

One particularly useful capability is its custom stream protocol.

The stream callbacks can provide:

```text
open()
read()
seek()
get_size()
close()
```

This makes direct integration with a torrent file stream worth testing.

Evidence strength: **Documented APIs; integration remains unproven.**

## 2.3 Why GPUI-CE?

Evidence: [GPUI-CE documentation](https://docs.rs/gpui-ce/0.3.0/gpui/)

GPUI provides:

- Native desktop UI.
- GPU-accelerated rendering.
- Entity-based application state.
- Background tasks.
- Keyboard shortcuts.
- Lists and scrolling.
- Custom GPU drawing capabilities.

An important limitation: the `custom-gpu` feature is optional, and the renderer also needs the appropriate device-sharing support.

This is why video rendering must be tested early rather than assumed to work.

Evidence strength: **Documented UI functionality; libmpv compatibility requires proof.**

## 2.4 Alternative: GStreamer

Evidence: [GStreamer AppSrc Rust documentation](https://gstreamer.freedesktop.org/documentation/rust/stable/latest/docs/gstreamer_app/struct.AppSrc.html)

GStreamer has an `appsrc` element that accepts data provided by the application.

It supports `seekable` and `random-access` stream modes, with a `seek-data` callback.

Random-access mode requires the total stream size to be configured.

This makes it a viable alternative if libmpv becomes unsuitable.

Do not develop both media backends at the same time.

## 2.5 Important licensing decision

The `libmpv2` Rust crate has an LGPL-2.1 licence, but this does not automatically determine the licensing of the native mpv build. Project decision (2026-12-17): release under GPL-2.0-or-later and link the system GPL mpv build; see `docs/LICENSE-AUDIT.md`.

mpv is GPLv2+ by default. It provides an LGPL build configuration using `-Dgpl=false`, with certain features disabled. Other linked libraries also need to be checked.

Evidence: [mpv licensing information](https://github.com/mpv-player/mpv/blob/master/Copyright).

Make a distribution/licensing decision before bundling the media engine in a public release.

---

[← Back to roadmap index](../ROADMAP.md)