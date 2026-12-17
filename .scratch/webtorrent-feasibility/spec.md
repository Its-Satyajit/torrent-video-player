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

## Open work

Ticket 01 tracks the prototype that would resolve the open question.
