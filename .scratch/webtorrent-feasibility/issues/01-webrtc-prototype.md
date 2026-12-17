# 01 — Prototype real WebRTC piece exchange with frostwire-rlibtorrent

Status: resolved

## Goal

Determine whether frostwire-rlibtorrent's `webtorrent` feature actually
exchanges verified pieces with a browser WebTorrent peer in a controlled test.

## Implementation

- Build a throwaway prototype outside the app dependencies.
- Create a local torrent with a WebSocket tracker and a known video file.
- Join from a browser WebTorrent client over real WebRTC (not TCP/uTP).
- Verify metadata resolution, piece transfer, hash validation, and seek/stream
  reads.
- Record build requirements (C++17, CMake, Boost, OpenSSL) and cross-platform
  packaging impact.
- Decide whether to keep librqbit, migrate, or maintain a hybrid bridge.

## Acceptance criteria

- Evidence (logs/capture) shows at least one WebRTC peer connection and verified
  piece exchange, or the blocker is documented with exact failure evidence.
- No production dependency is changed by this spike.

## Tests

- Manual controlled local prototype; results captured in the ADR.

## Comments

- 2026-12-17 — Completed a throwaway prototype outside the repo's dependency
  graph (`/tmp/tvp_webtorrent_proto`, no `Cargo.toml` change). Built
  `frostwire-rlibtorrent` 0.1.0 with feature `webtorrent` against libtorrent
  `2fdc87690` plus `deps/libdatachannel` `a02b7519` and nested submodules,
  with GCC 16.2.1, downloaded CMake 4.5.1 and Boost 1.92 headers, and system
  OpenSSL 4.1.1 libraries.
- Fixture: H.264/AAC `movie.mp4` (1,793,092 bytes, SHA-256
  `5e0bd5938340d89acbcc2776e8de1efc31735bd8d856de664d249eb2996227fd`,
  32 KiB pieces, 55 pieces), v1 torrent with info hash
  `8e950a1b48d3c6162687246e040e43fcc53be2e3`. libtorrent seeded it with
  incoming/outgoing TCP and uTP, DHT, LSD, UPnP and NAT-PMP disabled. A
  headless Chromium 159 browser running WebTorrent 3.0.21 joined from the
  magnet alone via a loopback WebSocket-only `bittorrent-tracker` 11.2.3.
- Evidence: browser wire `type: "webrtc"`; libtorrent `RTC data channel open`,
  `peer_connect_alert ... (RTC)`, `peer_disconnected_alert ... (RTC)`;
  seeder `total_payload_upload=1793092`; browser 55/55 verified pieces,
  full-file SHA-256 matched, no warnings/errors; start/middle/end 4096-byte
  `file.arrayBuffer({start,end})` and `file.stream({start,end})` reads all
  matched expected hashes. Post-download reads only; seeding direction only;
  Linux x86_64 only; NAT/public STUN untested.
- Build/packaging findings: crates.io sys crate omits libdatachannel and its
  published 0.1.0/0.2.x `build.rs` does not emit link directives for
  `libdatachannel`, `libjuice` or `usrsctp`, so `--features webtorrent` fails
  at link with undefined `rtc::*` symbols. The prototype linked those static
  archives manually in its own `build.rs`. Native toolchain and submodule
  vendoring add substantial packaging cost; MPL-2.0 obligations on
  libdatachannel/libjuice need licence review before adoption.
- Decision: ticket accepted and resolved; keep librqbit 9.1.0 as the single
  production engine and keep WebTorrent production support deferred (ADR 0005
  updated with full results and packaging impact). No production dependency
  changed.
