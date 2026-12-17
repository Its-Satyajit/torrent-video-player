# 01 — Prototype real WebRTC piece exchange with frostwire-rlibtorrent

Status: Not started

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
