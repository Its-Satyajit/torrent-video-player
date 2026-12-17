# 02 — Verify X11 audio, resize and fullscreen

Status: resolved

## Acceptance criteria

- [x] Verified and documented (see comments).

## Comments

Resolved as part of release verification; evidence recorded in
`docs/roadmap/testing.md` and `docs/roadmap/audits/2026-12-17-codebase-audit.md`.

Live X11 checks against the packaged binary: active PipeWire sink-input (`application.name = "mpv"`, media name matching the video), X11 window resize 1100x760→900x650 updated the embedded mpv surface to 900x516, `f` switched to fullscreen 1920x1080 and Escape restored 900x650 while video continued.
