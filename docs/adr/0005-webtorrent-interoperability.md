# ADR 0005 — WebTorrent interoperability: defer, keep backend boundary

Status: accepted (deferred implementation)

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

No test in this repository has yet established a WebRTC peer connection or
verified piece exchange against a browser WebTorrent peer.

## Options

1. **Keep librqbit for the first release; defer WebTorrent.** Simple, pure-Rust
   build, current streaming/resume path already tested. Does not connect to
   browser WebRTC peers.
2. **Switch to frostwire-rlibtorrent with `webtorrent`.** Potentially gives
   conventional plus WebRTC peers in one libtorrent engine, but the crate is
   days old, requires a native C++/Boost/OpenSSL/CMake toolchain, and runtime
   interoperability is unproven. Switching would also risk the tested librqbit
   streaming/storage adapter.
3. **Run two engines or add a custom WebRTC stack.** Highest complexity and
   duplicate schedulers/storage; rejected for now unless option 2 fails and
   browser-peer support becomes a release requirement.

## Decision

Adopt option 1 for now:

- Keep **librqbit 9.1.0** as the only production torrent engine.
- Do not add `frostwire-rlibtorrent`, change `Cargo.toml`, or claim WebTorrent
  interoperability.
- Preserve the `torrent` module boundary (`TorrentManager` / streaming
  `VideoSource`) so a future backend or bridge can be evaluated without
  touching UI or playback code.
- Gate any future change on a controlled prototype demonstrating a real
  WebRTC peer connection and hash-verified piece exchange against a browser
  WebTorrent peer. Track this in
  `.scratch/webtorrent-feasibility/issues/01-webrtc-prototype.md`.

## Consequences

- Conventional TCP/uTP/DHT/tracker peers work now; browser-only WebTorrent
  peers are not reachable.
- Documentation and UI must not market WebTorrent WebRTC support as available.
- If browser-peer support becomes required, the prototype must also evaluate
  build/packaging cost (C++17, CMake, Boost, OpenSSL, cross-platform binaries)
  and licence compatibility before adopting a new engine.
