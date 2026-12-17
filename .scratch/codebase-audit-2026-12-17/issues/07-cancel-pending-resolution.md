# 07 — Remove torrents while metadata resolution is pending

Status: resolved

## Problem

Pending torrents have provisional id `req-N`; Remove calls the manager with no
handle and errors. Late resolution events can also leave an untracked handle.

## Acceptance criteria

- [x] Remove on a resolving torrent removes its provisional view and pending request.
- [x] Late TorrentMetadataResolved for a cancelled request deletes the added handle.
- [x] Test covers removing a pending magnet resolution.

## Comments

## Comments

Resolved: Remove on a pending provisional id cancels the pending request and removes the view; late `TorrentMetadataResolved` deletes the registered handle via cancelled request tracking. Added `remove_during_metadata_resolution_cancels_and_cleans_late_handle`.
