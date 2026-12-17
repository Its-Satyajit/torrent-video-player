# Slice 5 optional — Video thumbnails

## Goal

Generate small PNG thumbnails for local videos and completed torrent videos
using a controlled media-engine screenshot, and show them in Downloads and
Library without ever blocking playback or failing app flows when a thumbnail
cannot be produced.

## Design

- New `library/thumbnails.rs`: deterministic paths under `<data_dir>/thumbnails/`,
  generate via a **separate headless mpv instance** (`vo=null`, `screenshot-sw=yes`,
  `start=10%`) running on a background thread. Never touches `PlayerController`.
- Trigger points: opening a local file, and when a torrent's selected file is
  complete (polled engine state, includes restores). Attempted keys are
  remembered so failures are not retried in a loop.
- `AppEvent::ThumbnailReady` wakes the UI; UI checks deterministic paths for
  existence and renders `gpui::img` when present, skipping otherwise.
- Failures are logged at debug level and ignored; thumbnail generation is not a
  dependency of playback or download.

## Out of scope

- Thumbnails for incomplete torrent streams (waits until file is complete).
- Thumbnail DB columns (paths are deterministic from info hash / local path).
