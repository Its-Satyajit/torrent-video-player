# Add Video inline validation

Status: Done

Findings: F16. Plan: `../spec.md` section 4.

## Acceptance
- Invalid or empty input keeps the dialog open and the text preserved, shows
  `add_video.error`, and raises no toast.
- Editing the input clears the inline error.
- Valid input closes the dialog, clears the field and adds the torrent as
  before.

## Comments

Implemented: `add_video_error` inline row, validation before close via `parse_torrent_input`, input observer clears error on edit, open/close reset. Verified: `debug_ui::add_video_validation_keeps_dialog_and_text_until_fixed` (empty, invalid, fixed, valid, 600px bounds) and updated `debug_ui::debug_actions_click_by_id_and_coordinates_trigger_handlers`.
