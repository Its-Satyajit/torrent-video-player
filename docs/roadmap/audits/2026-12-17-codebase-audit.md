# 2026-12-17 — Deep codebase audit

Read-only audit of the full tree at commit `cbc1155` against `docs/ROADMAP.md`,
slice specs, ADRs and packaging/licence docs. Test suite: 67 passing. Clippy:
28 warnings.

Remediation tracker: [.scratch/codebase-audit-2026-12-17/](../../../.scratch/codebase-audit-2026-12-17/spec.md).

## P1 — broken/release-blocking findings

| # | Finding | Ticket | Status |
|---|---|---|---|
| 1 | `Cargo.lock` ignored while packaging uses `--locked`; fresh clone build fails | 01 | resolved |
| 2 | Adding a torrent pre-creates/preallocates all entries and can truncate existing files before selection/validation; failed validation leaks handle | 02 | resolved |
| 3 | `resume_downloads_on_start=false` ignored for saved Queued/Downloading torrents | 03 | resolved |
| 4 | Resume on Failed torrent without handle leaves it stuck Queued | 04 | resolved |
| 5 | Completed/removed downloads unreachable from History Continue | 05 | resolved |
| 6 | Window close/Drop skips orderly shutdown and save position | 06 | resolved |

## P2 — partial / UX findings

| # | Finding | Ticket | Status |
|---|---|---|---|
| 7 | Remove/cancel during metadata resolution fails; late handle leaks | 07 | resolved |
| 8 | Volume not persisted and reset by any settings save; unsaved draft toggles leak when choosing directory | 08 | resolved |
| 9 | Switching torrent playback does not flush previous position; delete-files notification says files kept | 09 | resolved |

## P3 — tests, docs and quality

- End-to-end GPUI torrent scenario in `docs/roadmap/testing.md` is not automated.
- Pause/resume test pauses a Completed torrent rather than an active transfer.
- Blocked-output-path test accepts an `Ok` branch without asserting an error.
- Mid-download disk-full failure and Wayland embedding are unverified.
- Project licence decision is still open and no `LICENSE` file exists.
- Clippy is clean and dead `AppEvent` variants were removed (ticket 11 resolved).
- All 72 slice acceptance checkboxes remain unchecked despite "Implemented" status.

Tickets: 10 (test/docs cleanup, open), 11 (clippy/dead events, resolved).

## Remediation outcome

Tickets 01–09 and 11 are resolved and covered by tests (full suite: 74 passing,
clippy clean). Remaining open work is tracked by ticket 10: active-transfer
pause/resume test, automated/manual GPUI E2E decision, mid-download storage
failure coverage, and acceptance-checkbox reconciliation.

## What remains solid

Custom mpv stream protocol and token, buffering/seek state machine, error
redaction, filename validation, SQLite migrations, queue priority, thumbnails,
media corpus tests and local playback all match the ADRs.
