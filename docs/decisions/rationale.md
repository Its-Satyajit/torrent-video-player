# Technical decisions and rationale

Why the stack looks the way it does: the evaluated candidates, the measured
alternatives and the licensing reasoning. Each decision itself is recorded in
an ADR ([index](README.md)); this document keeps the research behind them.

Research checked: **16 December 2026**; WebTorrent prototype, WebTorrent and font/asset additions re-checked **17 December 2026**.

| Component | Candidate | Verified information |
|---|---|---|
| UI | GPUI-CE 0.3.0 | Native GPU-rendered UI and background task support |
| Torrent | librqbit 9.1.0 | Session management, file selection, streaming |
| Media | libmpv-sys 3.1.0 | Raw FFI to system libmpv; playback, custom protocol callbacks, X11 `wid` embedding and native Wayland software-frame rendering (`MPV_RENDER_API_TYPE_SW` into GPUI `RenderImage`; libmpv2 7.0.1 was evaluated but is not a dependency) |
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

Evidence: [libmpv2 documentation](https://docs.rs/libmpv2/7.0.1/libmpv2/) and [libmpv-sys 3.1.0](https://docs.rs/libmpv-sys/3.1.0/libmpv_sys/).

The project evaluates libmpv's Rust crates but ships against the raw
`libmpv-sys 3.1.0` bindings wrapped in an isolated `playback::backend` module.
libmpv provides play/pause, seek, properties/events, audio/video decoding,
custom stream protocols, and native surface embedding.

The custom stream protocol callbacks (`open`, `read`, `seek`, `get_size`,
`close`) are used by `src/streaming/` through a custom `tvs://` scheme over a
`VideoSource` adapter. This is implemented and covered by streaming/torrent
tests (see ADR 0003). On X11 (preferred whenever `DISPLAY` is set) video embeds
via `wid`; on native Wayland libmpv's software render API outputs BGRA frames
into a GPUI `RenderImage` (tested with mpv 0.42, capped at 960 px longest
side). See ADR 0002 amendments.

Evidence strength: **Implemented and tested on Linux/X11.**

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

## 2.5 WebTorrent interoperability

Checked 2026-12-17, including a controlled prototype:

- `librqbit 9.1.0` handles conventional TCP/uTP peers, DHT and HTTP/UDP
  trackers but has no WebRTC peer transport.
- `frostwire-rlibtorrent 0.1.0` (published 2026-12-04) exposes a `webtorrent`
  feature forwarding to `rlibtorrent-sys/webtorrent`, wraps libtorrent RC_2_1
  via C ABI, and requires C++17, CMake, Boost headers and OpenSSL. Its docs
  expose `has_webtorrent_support()` and `PeerClassSocket::Rtc`.
- WebTorrent browser peers use WebRTC data channels over WebSocket trackers and
  cannot connect to TCP/UDP-only clients.
- Controlled prototype (see [ADR 0005](0005-webtorrent-interoperability.md)):
  libtorrent with feature `webtorrent` created and seeded a 1,793,092-byte
  H.264/AAC video (55 pieces) over a loopback WebSocket tracker; a headless
  Chromium WebTorrent 3.0.21 peer joined from the magnet only. Browser wire was
  `webrtc`, libtorrent logged `RTC data channel open` and peer connect/disconnect
  as `(RTC)`, all 55 pieces passed hash verification, the full SHA-256 matched,
  and start/middle/end range and stream reads matched. Scope: seeding direction
  only, Linux x86_64, post-download reads, loopback STUN stub (no NAT test).
- Build caveats: the crates.io sys package does not bundle libdatachannel, and
  its published 0.1.0/0.2.x `build.rs` omits link directives for
  libdatachannel/libjuice/usrsctp (the prototype linked them manually).
  Packaging would need C++17/CMake/Boost/OpenSSL plus vendored submodules and a
  licence review (libdatachannel/libjuice are MPL-2.0).

Decision: keep librqbit 9.1.0 as the single production engine and keep
WebTorrent production support deferred. The prototype cleared the runtime-proof
gate for one direction, but the published crate is not a drop-in dependency
and native packaging cost/risk remains high. See
[ADR 0005](0005-webtorrent-interoperability.md).

## 2.6 Important licensing decision

The `libmpv2` Rust crate has an LGPL-2.1 licence, but this does not automatically determine the licensing of the native mpv build. Project decision (2026-12-17): release under GPL-2.0-or-later and link the system GPL mpv build; see `docs/LICENSE-AUDIT.md`.

mpv is GPLv2+ by default. It provides an LGPL build configuration using `-Dgpl=false`, with certain features disabled. Other linked libraries also need to be checked.

Evidence: [mpv licensing information](https://github.com/mpv-player/mpv/blob/master/Copyright).

Make a distribution/licensing decision before bundling the media engine in a public release.

---

[← Back to roadmap index](../ROADMAP.md)