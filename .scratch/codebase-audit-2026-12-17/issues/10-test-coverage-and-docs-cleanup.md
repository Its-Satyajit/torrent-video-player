# 10 — Close roadmap test gaps and keep slice checklists honest

Status: resolved

## Acceptance criteria

- [x] Pause/resume of an active transfer is tested.
- [x] GPUI end-to-end torrent journey is automated or explicitly documented as manual.
- [x] Mid-download storage failure is tested or documented.
- [x] Acceptance checkboxes/status lines match verified reality.

## Comments

Resolved:
- Added `active_download_pause_stops_progress_and_resume_completes` in
  `tests/torrent_flow.rs`: partial progress pauses without growth, resumes and
  completes with exact bytes.
- Strengthened `blocked_output_path_reports_storage_error_cleanly` to require
  surfaced error/Failed state; documented manual `ENOSPC` and release-install checks.
- Added "Current automation status" to `docs/roadmap/testing.md`; the full GPUI
  journey is explicitly listed as manual.
- Reconciled slice acceptance checkboxes: verified items checked; manual items
  remain unchecked (audio sync/resize/fullscreen, large-list responsiveness,
  packaging/install/licence decision).
