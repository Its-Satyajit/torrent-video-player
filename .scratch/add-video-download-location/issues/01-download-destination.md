# Show downloads destination in Add Video

Status: Done

Spec: `../spec.md`.

## Scope

- Add `add_video.download_dir` label to the Add Video dialog.
- Register the component and cover it in `tests/debug_ui.rs`.
- Update design and audit docs.

## Comments

- Added a muted folder-icon line under the torrent input showing
  `Torrent downloads go to <settings.download_dir>`.
- Extended the existing local-video-first Add Video UI test to assert the
  configured destination text and registration.
