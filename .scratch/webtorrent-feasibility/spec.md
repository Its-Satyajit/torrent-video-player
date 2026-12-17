# WebTorrent interoperability feasibility — specification

## Problem

The product vision asks for WebTorrent-compatible WebRTC peers in addition to
conventional TCP/uTP peers. The current torrent backend (librqbit 9.1.0) has no
WebRTC transport. `frostwire-rlibtorrent` 0.1.0 exposes a `webtorrent` Cargo
feature and libtorrent's WebRTC peer class, but a feature flag is not runtime
proof and the crate bundles native libtorrent (C++/Boost/OpenSSL/CMake).

## Goal

Keep the torrent backend boundary explicit and record an evidence-backed
decision, then run a time-boxed prototype before promising browser-peer
interoperability.

## Decision recorded

See `docs/adr/0005-webtorrent-interoperability.md`: defer production WebTorrent
support; do not maintain two engines; keep the backend abstraction; require a
real WebRTC peer piece-exchange demonstration before adding any dependency or
switching engines.

## Resolved work

Ticket 01 is resolved: the controlled prototype established a real WebRTC
peer connection and hash-verified piece exchange from libtorrent to a browser
WebTorrent peer, and documented the build/link and packaging blockers. Results
are recorded in `docs/adr/0005-webtorrent-interoperability.md`; the decision
remains to keep librqbit and defer production WebTorrent support.
