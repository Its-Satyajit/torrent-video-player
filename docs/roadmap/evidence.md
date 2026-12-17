# Evidence and validation matrix

This section separates documented capabilities from assumptions that still require engineering proof.

| Claim | Evidence | Status |
|---|---|---|
| librqbit supports torrent sessions | Official crate documentation | Documented |
| librqbit can stream torrent files | `ManagedTorrent::stream` API and project documentation | Documented |
| rqbit supports stream seeking | HTTP streaming and Range support | Documented |
| libmpv supports custom stream protocols | libmpv2 protocol API | Documented |
| libmpv supports custom video rendering | Render API | Documented |
| libmpv software Render API outputs BGRA frames into GPUI on native Wayland | `tests/software_render.rs`; live forced-Wayland playback (animated frames, controls auto-hide, pointer reveal, PipeWire `mpv` sink input, no backend error) | Verified (Linux/Wayland; CPU software path capped at 960 px) |
| Audio stays synchronized with video during playback | 60 s frame-barcode + 2 kHz beep fixture; screenshot/overlay wallclock + PipeWire monitor capture: X11 ~+36 ms, native Wayland software ~−14 ms (resolution ~±20–30 ms) | Verified (Linux/X11 + native Wayland, 2026-12-17) |
| GPUI supports custom GPU drawing | GPUI-CE feature documentation | Documented |
| GPUI and libmpv can share GPU resources reliably | Combined API integration | Unproven |
| rqbit streams can be adapted directly into libmpv callbacks | Combined stream/protocol implementation | Plausible, must prototype |
| GStreamer can accept random-access app-provided data | AppSrc documentation | Documented |
| Incomplete video seeking is reliable in the complete application | Automated integration tests (`tests/streaming.rs`, `tests/torrent_flow.rs`) plus live X11 playback checks | Verified (Linux/X11; full GUI journey manual) |
| Downloads recover correctly after abrupt shutdown | Persistence/recovery tests, lazy storage and resume-restore tests | Verified by automated tests |
| Native media dependencies can be distributed under the intended terms | `docs/LICENSE-AUDIT.md`, GPL-2.0-or-later decision, system libmpv packaging | Decision recorded; revisit before bundling mpv |
| libtorrent WebTorrent feature interoperates with a browser WebTorrent peer | Controlled prototype: 55/55 pieces verified over WebRTC, full SHA-256 and range/stream range hashes matched; seeder→browser only, Linux x86_64; published crate link incomplete | Verified (narrow prototype, 2026-12-17; see ADR 0005) |

## Primary references

1. [librqbit 9.1.0 documentation](https://docs.rs/librqbit/9.1.0/librqbit/)
2. [librqbit ManagedTorrent API](https://docs.rs/librqbit/9.1.0/librqbit/struct.ManagedTorrent.html)
3. [librqbit Session API](https://docs.rs/librqbit/9.1.0/librqbit/struct.Session.html)
4. [rqbit streaming documentation](https://github.com/ikatson/rqbit)
5. [GPUI-CE 0.3.0 documentation](https://docs.rs/gpui-ce/0.3.0/gpui/)
6. [libmpv2 7.0.1 documentation](https://docs.rs/libmpv2/7.0.1/libmpv2/)
7. [libmpv2 custom protocol implementation](https://docs.rs/crate/libmpv2/latest/source/bindings.md)
8. [mpv Render API examples](https://github.com/mpv-player/mpv-examples/tree/master/libmpv)
9. [GStreamer AppSrc documentation](https://gstreamer.freedesktop.org/documentation/rust/stable/latest/docs/gstreamer_app/struct.AppSrc.html)
10. [mpv licensing](https://github.com/mpv-player/mpv/blob/master/Copyright)
11. [frostwire-rlibtorrent crate](https://crates.io/crates/frostwire-rlibtorrent) and [features](https://docs.rs/crate/frostwire-rlibtorrent/latest/features)
12. [frostwire-rlibtorrent repository](https://github.com/frostwire/frostwire-rlibtorrent)
13. [libtorrent WebTorrent PR #4123](https://github.com/arvidn/libtorrent/pull/4123)
14. [WebTorrent README](https://github.com/webtorrent/webtorrent/)
15. [Inter](https://github.com/rsms/inter) and [IBM Plex](https://github.com/IBM/plex) font licences (SIL OFL 1.1)
16. [Lucide icons](https://lucide.dev/icons/) (ISC licence)

---

[← Back to roadmap index](../ROADMAP.md)