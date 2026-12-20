# 04 — Failure flows: metadata at end, peer disconnect, removal during playback

Status: resolved

## Problem

Roadmap §7 requires end-to-end tests for files whose metadata/index lies near
the end of the file, peer disconnect while playing, and torrent removal during
playback. Current tests cover faststart MP4 streaming and seek-into-missing but
not these.

## Acceptance criteria

- [x] Streaming a torrent MP4 with moov atom at the end starts playback before
      the download completes.
- [x] Stopping the seeder while playing does not crash the app; playback ends
      in buffering/failed state with an error surfaced or resumes when data
      already available.
- [x] Removing a torrent while its video is playing stops playback, clears the
      active stream, and preserves downloaded files unless deletion requested.
- [x] Coordinator test helper exists to initialize the headless player for
      these flows.

## Comments

Resolved in Slice 7 implementation; covered by automated tests / docs verified in repo.
