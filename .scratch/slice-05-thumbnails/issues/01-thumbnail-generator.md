# 01 — Thumbnail generator and deterministic paths

Status: resolved

## Acceptance criteria

- [ ] Deterministic torrent and local thumbnail paths under `<data_dir>/thumbnails`.
- [ ] `generate_thumbnail` uses separate headless mpv, writes PNG atomically.
- [ ] Unsupported/invalid source returns Err without panic; existing output is kept.
- [ ] Unit and integration tests (PNG magic bytes, idempotence, bad input).

## Comments

Implemented; covered by tests/thumbnails.rs and unit tests; verified with full `cargo test`.
