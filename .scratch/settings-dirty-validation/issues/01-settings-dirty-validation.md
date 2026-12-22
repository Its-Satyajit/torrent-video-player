# Settings unsaved-changes tracking and inline validation

Status: Done

P1 item 8 from the first-time UX audit (finding F23). Plan: `../spec.md`.

## Acceptance
- Every editable Settings field (directory, numeric, limits, text, toggles,
  category and language chips) drives unsaved-changes state; Save disabled when
  clean; non-form settings (theme/volume/Discover filters) don't cause false
  dirty state.
- Invalid fields show inline errors directly beneath them; Save focuses and
  scrolls to the first invalid field (opening its section/clearing filter) and
  persists nothing.
- Navigating away with unsaved changes asks to discard; Cancel keeps editing,
  Discard resets to saved values and navigates.
- Saved values persist after restart; regression tests cover all field kinds,
  navigation guard, focus/scroll and desktop/compact visuals.

## Comments

Implemented (2026-12-22):
- `src/ui/settings.rs`: `SettingsField`, `SettingsValidation` and
  `SettingsFormState`; `AppView::settings_form_state` parses all editable
  inputs (download folder, max concurrent, download/low-priority/upload limits,
  video extensions, availability region) together with draft toggles and chips,
  preserves non-form fields from saved settings, validates with inline errors
  under the affected control, and computes exact dirty state. Added
  `settings_scroll`/per-field `ScrollAnchor` rows, disabled `settings.save`
  when clean, `settings.unsaved_indicator`, and inline error ids
  `settings.error.<field>`.
- `src/app.rs`: observers on all seven Settings inputs; `AppView::navigate`
  navigation guard with `DestructiveAction::DiscardSettingsChanges`; Save
  validates, persists via `Command::SaveSettings`, normalizes inputs and
  focuses/scrolls to the first invalid field (opening its section and clearing
  the search filter); discard resets draft and inputs to saved values; UI
  navigation call sites in app/shell/home/library/history/search/settings/
  search_plugins/torrent_details route through the guard.
- `src/ui/component_registry.rs`: registered `settings.unsaved_indicator`,
  dynamic `settings.error.*` and `settings.field.*` ids.
- Tests (`tests/debug_ui.rs`): `settings_tracks_every_field_dirty_state_and_disables_clean_save`,
  `settings_validation_shows_inline_errors_and_focuses_first_invalid_field`,
  `settings_navigation_guard_keeps_or_discards_unsaved_changes`,
  `settings_saved_values_persist_after_restart`,
  `settings_narrow_layout_keeps_indicator_errors_and_focus_reachable`; updated
  `debug_actions_type_focus_toggle_and_overlay` for the discard guard and
  `replace_text` to support clearing a field.
- Visual verification: offscreen screenshots at 1280×800 and 600×900 of clean
  Settings (no indicator, faded disabled Save), dirty/error Downloads
  (indicator, enabled Save, red errors directly beneath folder/max concurrent
  fields), and the discard confirmation dialog at 600×900; no clipping or
  overlap.
- Verification: `cargo test`, `cargo clippy --locked --tests -- -D warnings`,
  `cargo fmt --check`, screenshot gate. Unverified: real Wayland/X11 pointer
  and keyboard interaction, and window-close/quit confirmation (navigation
  away only; provider key inputs keep their separate immediate Save buttons).
