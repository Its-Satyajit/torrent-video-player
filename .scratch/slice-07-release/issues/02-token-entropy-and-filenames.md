# 02 — Stream token entropy and torrent filename validation

Status: resolved

## Problem

- `StreamRegistry` tokens are `pid-nanos-counter`, predictable from outside
  observations and not suitable as a capability token.
- `validate_relative_path` rejects traversal and symlinks but not control
  characters or Windows-reserved device names, which matter for the torrent
  metadata threat model.

## Acceptance criteria

- [x] Tokens include OS/process-random entropy (no new dependency).
- [x] Existing uniqueness test still passes and new token format is asserted.
- [x] Paths with control chars, Windows reserved names (CON, NUL, COM1, ...)
      and trailing dots/spaces are rejected.
- [x] Unit tests cover the new rejections.

## Comments

Resolved in Slice 7 implementation; covered by automated tests / docs verified in repo.
