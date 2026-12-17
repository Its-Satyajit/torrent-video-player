# 01 — Truncating lifecycle log module

Status: resolved

## Acceptance criteria

- [x] Add `src/logging.rs` with `init(path)` (creates parent dirs and truncates)
      and `log(component, message)`.
- [x] Entries include UTC timestamp with milliseconds, component, redacted
      single-line message, flushed immediately.
- [x] Unit test covers truncation and redaction/newline handling.

## Comments

Implemented and updated for the debug bridge: `init(path)` truncates and writes
boot header; `log`/`log_with` write `[UTC-ms] [severity] [component] [cid=...]`
lines, redact magnet/URL secrets, escape newlines and flush each entry;
`with_scope` gives command/event/UI correlation IDs; `read_entries`/`parse_line`
serve `get_logs`/`get_errors`. Unit tests cover truncation, redaction, newline
safety, scoped structured parsing and parallel-safe locking.
