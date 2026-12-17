# 08 — Persist volume and stop unsaved settings drafts leaking

Status: resolved

## Acceptance criteria

- [x] Volume changes persist and survive restart; saving unrelated settings does
      not reset runtime volume.
- [x] Picking a download directory does not save unrelated unsaved toggle changes.

## Comments

## Comments

Resolved: volume changes update and persist `settings.volume`; settings save preserves live volume instead of resetting from stale draft; choosing download directory saves only the directory on current settings. Volume persistence covered in `playback_state_and_settings_commands`.
