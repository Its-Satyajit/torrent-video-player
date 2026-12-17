# 04 — Resume/Retry on Failed torrents with no handle

Status: resolved

## Problem

Resume is offered for Failed torrents, but without a manager handle
`resume_download` sets status Queued and `enforce_queue` skips it forever.

## Acceptance criteria

- [x] Resume on a Failed torrent with no handle re-resolves its source and queues
      the selected file without waiting for the startup resume preference.
- [x] Retry does the same; failures remain visible.
- [x] Integration test covers recovery from a failed restore/source.

## Comments

## Comments

Resolved: `ResumeDownload` with no handle calls `retry_torrent` with explicit resume flag; metadata restore queues the selected file. Added `resume_after_failed_restore_retries_source_instead_of_sticking_queued`.
