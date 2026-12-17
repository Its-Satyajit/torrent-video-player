# ADR 0005 — WebTorrent interoperability: defer, keep backend boundary

Status: accepted (deferred implementation; controlled prototype completed 2026-12-17)

Date: 2026-12-17

## Context

The product vision asks for WebTorrent-compatible browser peers (WebRTC data
channels) in addition to conventional BitTorrent TCP/uTP peers. The current
production torrent backend is **librqbit 9.1.0** (pure Rust, Apache-2.0). It
handles magnets, `.torrent` files, selective download, streaming, resume, and
DHT/tracker discovery. WebTorrent peers use a different transport: WebRTC Data
Channels and WebSocket trackers, with browser peers unable to connect to
TCP/UDP peers directly.

The master design brief requires evaluating `frostwire-rlibtorrent` and
verifying actual runtime interoperability rather than assuming a feature flag
is sufficient.

## Evidence checked (2026-12-17)

| Fact | Source |
|---|---|
| Browser WebTorrent uses WebRTC and cannot talk to TCP/UDP peers directly; a WebRTC-capable client is required | [webtorrent/webtorrent](https://github.com/webtorrent/webtorrent/) |
| libtorrent gained WebTorrent support via libdatachannel/libjuice and needs a WebSocket tracker | [libtorrent PR #4123](https://github.com/arvidn/libtorrent/pull/4123) |
| `frostwire-rlibtorrent` 0.1.0 was published 2026-12-04; exposes `webtorrent` feature forwarding to `rlibtorrent-sys/webtorrent` | [crates.io](https://crates.io/crates/frostwire-rlibtorrent), [features page](https://docs.rs/crate/frostwire-rlibtorrent/latest/features) |
| It wraps real libtorrent (pinned RC_2_1, commit `2fdc87690`) via C ABI; requires a C++17 compiler, CMake, Boost headers and OpenSSL | [repository README](https://github.com/frostwire/frostwire-rlibtorrent) |
| API exposes `has_webtorrent_support()` and `PeerClassSocket::Rtc` (WebRTC) | [docs.rs function](https://docs.frostwire.com/rlibtorrent/latest/rlibtorrent/fn.has_webtorrent_support.html), [PeerClassSocket](https://docs.frostwire.com/rlibtorrent/latest/rlibtorrent/session/enum.PeerClassSocket.html) |
| A separate project reports a from-scratch WebRTC stack working against real WebTorrent peers, but explicitly notes it is not yet wired into its librqbit download path and is behind an off-by-default feature | [lodev09/neotorrent](https://github.com/lodev09/neotorrent) |

A controlled prototype on 2026-12-17 established a WebRTC peer connection and
hash-verified piece exchange with a browser WebTorrent peer in one direction
(libtorrent seeding → browser leeching). See
[Controlled prototype result](#controlled-prototype-result-2026-12-17) below.

## Controlled prototype result (2026-12-17)

A throwaway prototype lived outside the repository and outside the app's
dependency graph (`/tmp/tvp_webtorrent_proto`; no `Cargo.toml` or source change
in this repo). It used `frostwire-rlibtorrent` 0.1.0 with feature `webtorrent`
against libtorrent `2fdc87690` plus `deps/libdatachannel` `a02b7519` and its
recursive submodules (plog, libjuice, usrsctp, nlohmann/json, libsrtp).

**Environment and fixture**

- Build host: Linux x86_64, GCC 16.2.1, OpenSSL 4.1.1 libraries. The host
  lacked CMake and Boost headers; the prototype used downloaded CMake 4.5.1 and
  Boost 1.92 headers.
- Browser peer: Chromium 159.0.8154.6 (Playwright headless) running WebTorrent
  3.0.21 from the npm package's browser bundle.
- Tracker: `bittorrent-tracker` 11.2.3 WebSocket-only server on loopback.
- Fixture: H.264/AAC `movie.mp4`, 1,793,092 bytes, SHA-256
  `5e0bd5938340d89acbcc2776e8de1efc31735bd8d856de664d249eb2996227fd`,
  torrent v1 with 32 KiB pieces (55 pieces), info hash
  `8e950a1b48d3c6162687246e040e43fcc53be2e3`.
- libtorrent session disabled incoming/outgoing TCP and uTP, DHT, LSD, UPnP and
  NAT-PMP; it created the torrent with a `ws://` tracker and seeded the file.
  The browser joined from the magnet URI only (no `.torrent` file) via the
  WebSocket tracker.

**Observed evidence**

- **Real WebRTC connection:** the browser logged its peer wire with
  `type: "webrtc"`; libtorrent logged `RTC signaling generated offer`, then
  `RTC signaling processing remote answer`, `RTC data channel open`,
  `peer_connect_alert: ... outgoing connection to peer (RTC)` and on close
  `peer_disconnected_alert: ... disconnecting (RTC) ... upload to upload
  connection`. The tracker log shows WebSocket announces carrying WebRTC offers
  and an answer.
- **Metadata resolution:** the browser resolved `name`, `length`, piece length
  and 55 pieces from the magnet-only join over the WebRTC peer.
- **Piece transfer and hash validation:** libtorrent's seeder reported
  `total_payload_upload=1793092` (exactly the file length,
  `all_time_upload=1793092`). The browser received 55/55 verified pieces
  (`verified` event count 55, bitfield 55/55) and its full-file SHA-256 matched
  the source exactly, with no browser warnings or errors.
- **Range and stream reads:** after completion the browser read 4096-byte
  start, middle and end ranges both via `file.arrayBuffer({start, end})` and
  via `file.stream({start, end})`; all six reads matched the source range
  SHA-256 values. These were post-download reads, not a mid-download
  interactive seek/playback test.
- **Scope limits:** Linux x86_64 only; one browser implementation; seeding
  direction only (browser seed → libtorrent leech was not tested); the session
  used an unreachable loopback STUN stub, so public-internet/NAT traversal was
  not exercised. In this run metadata resolved at ~23.3 s and the transfer
  completed at ~23.5 s; connection setup was not tuned.

**Build and packaging findings**

- The crates.io `frostwire-rlibtorrent-sys` 0.1.0 package does **not** bundle
  libdatachannel. Without `RLT_LIBTORRENT_DIR` pointing at a libtorrent
  checkout with recursive `deps/libdatachannel`, the build panics with an
  explicit missing-`libdatachannel` error.
- With the WebTorrent feature enabled, the published sys crate 0.1.0 fails at
  link time: its `build.rs` emits link directives only for `rlt`,
  `torrent-rasterbar`, `try_signal` and OpenSSL, not `libdatachannel`,
  `libjuice` or `usrsctp`. The first build failed with unresolved symbols such
  as `rtc::PeerConnection::gatheringState()`, `rtc::IceServer::IceServer(...)`
  and `rtc::PeerConnection::PeerConnection(...)`. Published sys crates 0.2.0
  and 0.2.1 were inspected and have the same omission. The prototype worked
  around this with its own `build.rs` linking `libdatachannel-static`,
  `libjuice-static` and `libusrsctp` from the dependency build tree; a
  production adoption needs an upstream fix or maintained patch, not a fragile
  build-directory path.
- Native toolchain required: C++17 compiler, CMake ≥ 3.16, Boost headers,
  OpenSSL development files, and vendored libtorrent + libdatachannel sources
  (including their nested submodules). The debug build took ~4 minutes on 12
  cores; the CMake build tree was ~128 MB and the libtorrent checkout with
  submodules ~179 MB.
- Cross-platform impact: Windows/macOS would need their own native toolchains
  and dependency provisioning (upstream documents MSVC/vcpkg and Homebrew).
  The current Linux packaging script builds a Rust binary against system
  libmpv; adopting this engine would add a self-contained native build or
  vendored source bundle plus a broader platform test matrix.
- Prospective licences (not adopted): `frostwire-rlibtorrent` MIT, libtorrent
  BSD-3-Clause, libdatachannel and libjuice MPL-2.0, usrsctp BSD-3-Clause,
  plog and nlohmann/json MIT, libsrtp BSD-3-Clause, Boost BSL-1.0, OpenSSL
  Apache-2.0/OpenSSL. MPL-2.0 file-level copyleft source/notice obligations
  would need a licence-audit pass before distributing a build.

## Options

1. **Keep librqbit for the first release; defer WebTorrent.** Simple, pure-Rust
   build, current streaming/resume path already tested. Does not connect to
   browser WebRTC peers.
2. **Switch to frostwire-rlibtorrent with `webtorrent`.** The prototype shows
   the WebRTC peer path can interoperate with a browser WebTorrent peer, but
   adoption today would require a native C++/CMake/Boost/OpenSSL toolchain,
   vendoring libdatachannel and its submodules, and fixing the published crate's
   missing WebTorrent link directives. Reverse-direction, mid-download
   streaming and NAT traversal remain untested, and switching would risk the
   tested librqbit streaming/storage adapter.
3. **Run two engines or add a custom WebRTC stack.** Highest complexity and
   duplicate schedulers/storage; rejected for now unless option 2 is required
   and made production-ready.

## Decision

Adopt option 1 for now:

- Keep **librqbit 9.1.0** as the only production torrent engine.
- Do not add `frostwire-rlibtorrent`, change `Cargo.toml`, or claim WebTorrent
  interoperability.
- Preserve the `torrent` module boundary (`TorrentManager` / streaming
  `VideoSource`) so a future backend or bridge can be evaluated without
  touching UI or playback code.
- The prototype gate in
  `.scratch/webtorrent-feasibility/issues/01-webrtc-prototype.md` is resolved
  for the seeding direction. Adoption remains deferred because the published
  crate is not a drop-in dependency (missing WebTorrent link directives,
  unbundled libdatachannel), the native build/packaging cost is high, and
  browser-peer leeching, mid-download streaming and cross-platform builds are
  untested.
- If browser-peer support becomes a release requirement, first fix/upstream
  WebTorrent linking and packaging, test the reverse direction and streaming
  seeks, then re-evaluate migration versus a hybrid bridge.

## Consequences

- Conventional TCP/uTP/DHT/tracker peers work now; browser-only WebTorrent
  peers are not reachable in the app. The prototype proves a narrow
  libtorrent-seeder → browser-leecher WebRTC path is technically possible.
- Documentation and UI must not market WebTorrent WebRTC support as available.
- If browser-peer support becomes required, the remaining work is the
  upstream link fix/vendored native build (C++17, CMake, Boost, OpenSSL,
  libdatachannel submodules), cross-platform packaging, reverse-direction and
  streaming validation, and a licence audit including MPL-2.0 obligations.
