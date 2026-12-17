# 08 — Documentation and live debug-bridge verification

Status: resolved

## Acceptance criteria

- [x] Docs describe architecture, IPC protocol, commands, UI ID conventions,
      launching debug builds, connecting an AI agent, running UI tests and
      limitations (including Linux screenshot scope and Windows named pipes).
- [x] Live X11 debug build verified over the Unix socket end-to-end: UI tree,
      state, logs/errors, interactions, follow-up snapshot, PNG screenshot and
      overlay toggle.
- [x] Release build verified to have no debug socket / bridge symbols; roadmap,
      testing and ticket statuses updated.

## Comments

Added `docs/DEBUG_BRIDGE.md`, updated `README.md`, `docs/ROADMAP.md`,
`docs/roadmap/testing.md` and `docs/PACKAGING.md`. Live X11 verification of the
debug binary on 2026-12-17 using `/tmp/tvp_debug_live/check.py` passed:
UI tree/state/focus/element/bounds/logs/errors, settings toggle, magnet input
redaction, invalid path error, PNG screenshots with/without overlay, overlay
keyboard toggle and click-through, invalid request rejection. Release build
verified: `strings` finds no debug-bridge command/socket symbols and launching
with `TVP_DEBUG_SOCKET` creates no socket. All checks passed.
