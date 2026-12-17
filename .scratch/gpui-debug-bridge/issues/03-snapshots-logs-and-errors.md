# 03 — Structured UI/state snapshots, logs and errors

Status: resolved

## Acceptance criteria

- [x] UI snapshot is built from the real GPUI accessibility tree with window
      size, screen, focused element, components, role/type, label, enabled,
      selected/toggled/value, bounds, actions and parent-child links.
- [x] State snapshot covers screen, torrents/downloads, buffering/playback,
      library, history, dialogs/notification, settings and focus with
      magnet/URL secrets redacted.
- [x] Logs are structured with timestamp, severity, component and correlation
      ID; get_logs/get_errors return parsed entries and current error states.
- [x] Unit tests cover redaction, parsing and snapshot normalization.

## Comments

Implemented `src/debug/snapshot.rs` (real AccessKit tree + bounds + focus +
overflow + state snapshot with redaction), upgraded `src/logging.rs` to
`[timestamp] [severity] [component] [cid=...] message` with scoped correlation
IDs (`cmd-N`/`evt-N`/`ui-N`), `read_entries`, `get_logs`, `get_errors`.
Unit tests cover protocol, snapshot overflow, logging truncation/redaction
scoping; live X11 bridge verified tree/state/logs/errors and redacted magnet
values (`magnet:<redacted>` in UI value, no secrets in state/logs).
