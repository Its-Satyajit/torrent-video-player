# 03 — Honour resume_downloads_on_start=false on startup restore

Status: resolved

## Problem

Restored Queued/Downloading torrents keep their saved status when
`resume_downloads_on_start` is false, and `enforce_queue` starts Queued ones.

## Acceptance criteria

- [x] Saved Queued/Downloading torrents restore as Paused when the setting is false.
- [x] Saved Queued/Downloading torrents restore as Queued and obey queue limits when true.
- [x] Integration test covers the disabled setting.

## Comments

## Comments

Resolved: startup restore now maps Queued/Downloading to Paused when `resume_downloads_on_start=false`. Added `resume_downloads_on_start_false_keeps_restored_torrents_paused`.
