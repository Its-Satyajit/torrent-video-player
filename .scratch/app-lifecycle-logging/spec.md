# App lifecycle logging

## Goal

Write a per-boot application lifecycle log file so debugging and journey
analysis can reconstruct every step in order.

## Scope

- Add a global `log(component, message)` helper writing timestamped,
  single-line, secret-redacted entries to `<data_dir>/app.log`.
- Truncate the file on every boot and write a boot header.
- Log startup/platform selection, commands, backend events, torrent lifecycle
  and progress transitions, playback transitions, queue actions, errors,
  shutdown and panics.
- Document the log path and add tests for truncation/redaction.

## Acceptance criteria

- [x] Each boot replaces the previous `app.log` and starts with a boot header.
- [x] Every command, backend event, torrent/playback transition, error and
      shutdown is recorded with timestamp and component.
- [x] Magnet URIs and URL credentials/tokens are redacted in the log.
- [x] Unit test covers formatting, redaction, newline safety and truncation.
- [x] Docs mention the log location.
