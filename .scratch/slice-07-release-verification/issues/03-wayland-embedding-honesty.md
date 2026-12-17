# 03 — Report native Wayland video embedding as unsupported

Status: resolved

## Acceptance criteria

- [x] Verified and documented (see comments).

## Comments

Resolved as part of release verification; evidence recorded in
`docs/roadmap/testing.md` and `docs/roadmap/audits/2026-12-17-codebase-audit.md`.

Forced native Wayland (`TVP_FORCE_WAYLAND=1`) reached Playing with advancing playback clock but rendered a black video area because mpv `--wid` supports X11/Win32 only. Changed the Wayland raw-window-handle path to return an explicit `native video embedding requires X11/XWayland` backend error; added a unit test (`wayland_native_embedding_reports_explicit_error`), verified the error notification live under forced Wayland, and updated README, PACKAGING and ADR 0002.
