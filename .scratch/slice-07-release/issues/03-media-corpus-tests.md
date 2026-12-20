# 03 — Media compatibility corpus and broken-container handling

Status: resolved

## Problem

Slice 7 requires a fixed test corpus: MP4 H.264/AAC, MKV H.264/AAC, MKV HEVC,
WebM VP9, WebM AV1, different resolutions, high bitrate, large files, broken
containers, plus player initialization failure. Current tests only cover
MP4/MKV H.264 and WebM VP9.

## Acceptance criteria

- [x] Fixture helper can encode HEVC (libx265) and AV1 (libsvtav1) and skips
      the test with a clear message when the encoder is missing.
- [x] Tests for MKV HEVC and WebM AV1 open and report duration > 0.
- [x] Test for high-bitrate larger fixture plays.
- [x] Truncated/broken container fails cleanly (`PlaybackStatus::Failed` with
      error) instead of crashing.
- [x] Using the player without backend initialization returns an error, not a
      panic.

## Comments

Resolved in Slice 7 implementation; covered by automated tests / docs verified in repo.
