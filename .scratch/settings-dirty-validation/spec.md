# Settings unsaved-changes tracking and inline validation (F23)

P1 item 8 from [`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md):
finding F23 — the Settings dirty check only sees toggles and category chips,
text/numeric edits never mark the form dirty, Save is always enabled, and
errors only appear as top-right toasts. No other P1/P2 items are in scope.

## Existing architecture (inspected)

- `AppView` (`src/app.rs`) holds:
  - `settings_draft: AppSettings` — currently only mutated by toggles, category
    chips and the folder chooser.
  - Text fields as separate entities: `settings_download_dir`,
    `settings_max_concurrent`, `settings_dl_limit`, `settings_low_limit`,
    `settings_ul_limit`, `settings_video_extensions`,
    `settings_availability_region`. Only `settings_search_input` (UI filter) has
    an observer; edits to the other fields do not notify the parent view.
  - `apply_settings_from_inputs` parses these inputs only when Save is
    clicked, reporting failures with `coordinator.report_error` (toast/banner)
    and returning early.
- `src/ui/settings.rs::render_settings` computes
  `dirty = draft != coordinator.state().settings`. Because `settings_draft`
  never receives text edits and is a snapshot that includes non-form fields
  (`volume`, `theme`, `search_content_category`, `search_sort`), this is both
  under-reporting (text/numeric/dir edits) and can over-report (player volume,
  theme, Discover filters changed outside Settings).
- The dirty state renders an "Unsaved changes" label and an always-clickable
  `settings.save` button; there is no navigation guard.
- `LibraryManager::save_settings` / `load_settings_report` persist all
  `AppSettings` fields; `Coordinator::save_settings` validates the download
  directory and saves. Restart applies loaded `AppSettings` in `AppState::new`
  and `AppView::new` initializes the draft/inputs from it.
- Navigation is usually `view.coordinator.navigate(screen)` directly from nav
  links, buttons, profile/compact menus and shortcuts; no intermediate guard.

## Editable Settings fields (complete inventory)

| Field | Control / id | Kind | Saved field | Validation |
| --- | --- | --- | --- | --- |
| Restore playback position | `settings.restore_pos_toggle` | toggle | `restore_playback_position` | — |
| Autoplay | `settings.autoplay_toggle` | toggle | `autoplay_on_open` | — |
| Download folder | `settings.download_dir_input` + `settings.choose_dir` | directory text | `download_dir` | non-empty (trimmed) |
| Simultaneous downloads | `settings.max_concurrent_input` | numeric | `max_concurrent_downloads` | whole number ≥ 1 |
| Resume unfinished downloads | `settings.resume_toggle` | toggle | `resume_downloads_on_start` | — |
| Download speed limit | `settings.dl_limit_input` | optional numeric | `download_speed_limit_kbps` | empty or whole number (u32) |
| Playback download priority | `settings.auto_downloads_toggle` | toggle | `auto_download_management` | — |
| Low-priority limit | `settings.low_limit_input` | optional numeric | `low_priority_download_limit_kbps` | empty or whole number (u32) |
| Upload speed limit | `settings.ul_limit_input` | optional numeric | `upload_speed_limit_kbps` | empty or whole number (u32) |
| Default search category | `settings.search_category.<id>` | category chips | `search_default_category` | — (choices fixed) |
| Auto-update plugins | `settings.plugin_auto_update_toggle` | toggle | `plugin_auto_update` | — |
| Auto-disable unreliable plugins | `settings.plugin_auto_disable_toggle` | toggle | `plugin_auto_disable` | — |
| Show adult content | `settings.adult_toggle` | toggle | `show_adult_content` | — |
| Auto-select subtitles | `settings.auto_subtitles_toggle` | toggle | `auto_subtitles` | — |
| Preferred subtitle language | `settings.subtitle_lang.<code/none>` | category chips | `preferred_subtitle_language` | — (choices fixed) |
| Video extensions | `settings.video_extensions_input` | text | `video_extensions` | empty or string (existing behaviour) |
| External metadata | `settings.external_metadata_toggle` | toggle | `external_metadata_enabled` | — |
| Streaming availability | `settings.availability_toggle` | toggle | `streaming_availability_enabled` | — |
| Availability region | `settings.availability_region_input` | text | `streaming_availability_region` | two ASCII letters (normalized uppercase) |

Not part of the Save-changes draft (existing immediate controls):
provider API key inputs (`settings.provider.<p>.key_input` with per-row Save),
keyless provider enable toggles, cache/backup/restore buttons, Manage plugins
link, and read-only About rows. Volume, theme, Discover content category and
sort are remembered outside Settings and are preserved rather than overwritten
when saving Settings.

## Design

### 1. Effective form state, validation and dirty tracking
In `src/ui/settings.rs` add:
- `SettingsField` (`DownloadDir`, `MaxConcurrent`, `DownloadLimit`,
  `LowPriorityLimit`, `UploadLimit`, `AvailabilityRegion`) with stable
  input/error/field ids, its section category and document order (Downloads,
  Network, Services).
- `SettingsValidation` collecting ordered inline errors for those fields.
- `SettingsFormState { settings: AppSettings, validation, dirty }`.
- `AppView::settings_form_state(&self, cx)`:
  1. clones `settings_draft` and copies non-form fields (`volume`, `theme`,
     `search_content_category`, `search_sort`) from the current saved
     `state.settings` so external changes never make Settings look dirty or
     get overwritten by a later save;
  2. parses every text/numeric/dir input into `settings`, recording inline
     errors for invalid values while leaving the invalid field out of the
     effective settings;
  3. normalizes video extensions (trim, empty → `None`) and region
     (trim, uppercase via `normalize_region`) exactly like the current save;
  4. `dirty = !validation.is_empty() || settings != saved` — this covers every
     editable field, invalid raw input, and ignores non-form fields.
- Add observers for all seven settings text inputs so every keystroke re-renders
  header/save state/errors.
- Add inline error rows under the invalid field: stable id
  `settings.error.<field>`, `Role::Status`, `aria_label`, danger text directly
  beneath the control; wrapper rows anchored with `ScrollAnchor` on a
  `settings_scroll` `ScrollHandle` and stable ids `settings.field.<field>`.
  Error copy:
  - Download folder: "Download folder cannot be empty."
  - Simultaneous downloads: "Enter a whole number of 1 or more."
  - Limits: "Enter a whole number, or leave empty for unlimited."
  - Region: "Enter a two-letter country code, e.g. US."

### 2. Save area and validation behaviour
- `settings.unsaved_indicator` (Role::Status, label "Unsaved changes") appears
  only while `dirty`.
- `settings.save` is disabled (`.aria_disabled(!dirty)`, 50 % opacity, no click
  handler) when clean; clicking it does nothing if invoked programmatically.
- When Save is clicked while dirty:
  - valid: write effective settings (preserving non-form saved fields), update
    `settings_draft`, normalize the text inputs to the persisted values, execute
    `Command::SaveSettings`; after success the form is clean and Save disabled.
  - invalid: open the section of the first invalid field (Downloads → Network
    → Services in document order), clear the settings search filter so the row
    is visible, mark pending focus and, on the render, focus that field's input
    and scroll its anchored row to the top of the Settings viewport. No toast
    error and no persistence happens.

### 3. Navigation guard
- Add `AppView::navigate(screen, cx)` as the single UI navigation entry point;
  replace UI `view.coordinator.navigate(...)` calls (top nav, compact/profile
  menus, in-page buttons, player return bar, Ctrl-K) with it.
- If the current screen is Settings and the form is dirty and the target is not
  Settings, show the existing confirmation dialog with a new
  `DestructiveAction::DiscardSettingsChanges { target }`:
  - title "Discard unsaved settings changes?"
  - body "You have unsaved changes in Settings. Leaving now will discard them."
  - confirm button "Discard changes" (danger); Cancel / Escape keeps editing.
  - confirming resets the form draft and text inputs to the saved settings,
    then navigates to the requested screen; returning to Settings shows the
    saved values and a disabled Save.
- Clean navigation continues without a dialog. Ctrl-K while guarded stays on
  Settings and does not focus the Discover search field.
- Download folder chooser keeps its existing behaviour (persist only the chosen
  folder); it updates the draft/input and leaves unrelated unsaved edits dirty.

### 4. Persistence
- `apply_settings_from_inputs` still saves via `Command::SaveSettings`, so all
  existing persistence paths remain. Regression tests verify saved values for
  directory, numeric, toggle, category, text and region fields survive a
  coordinator restart on the same data/download directories.

## Acceptance criteria

1. Editing any Settings field (toggle, category/language chip, folder text,
   numeric fields, video extensions, region) marks "Unsaved changes" visible
   and enables Save; restoring the saved value (including normalized forms such
   as `gb` ↔ `GB` or whitespace) clears it and disables Save.
2. Changes to volume, theme or Discover filters do not create false Settings
   dirty state, and saving Settings preserves those values.
3. Save starts disabled with no unsaved indicator on a clean Settings screen.
4. Invalid Download folder, Simultaneous downloads, limits and Region show an
   inline error directly beneath the field; valid edits clear it live.
   Clicking Save with one or more invalid fields stays on Settings, persists
   nothing, switches to the first invalid field's section, clears a filtering
   search query, focuses that input, and scrolls its row into view.
5. Valid Save persists every edited field and after a restart (new coordinator
   + new UI) the values are restored in Settings and Discover; Save is disabled
   and no errors remain.
6. Navigating away with unsaved changes (nav links, compact menu, profile menu,
   in-page links, Ctrl-K) opens the discard confirmation; Cancel/Escape stays
   on Settings with changes intact; Discard navigates and resets the form to
   saved values. Navigation with a clean form does not prompt.
7. Existing Settings features (toggles, category chips, provider keys, backup,
   plugins link, search filter, sections) behave unchanged; desktop and compact
   layouts render the indicator, disabled button and inline errors without
   clipping/overlap.
8. `cargo test`, `cargo clippy --locked --tests -- -D warnings`,
   `cargo fmt --check` and the screenshot gate pass; modified Settings screens
   are visually inspected.

## Regressions and risks

- Existing UI test `debug_actions_type_focus_toggle_and_overlay` toggles a
  setting then clicks Home without saving; with the guard it must either toggle
  back or accept/confirm discard. Other tests that change Settings then leave
  will be updated to reflect the guard, not weaken it.
- Tests that call `settings.save` after changes keep working; clean-save clicks
  now no-op (disabled).
- Navigation replacement touches shell/home/history/library/search/search
  plugins/torrent details/settings/app; all listeners already have `cx`, and
  the guard only triggers on Settings, so other screens' navigation is
  identical apart from going through `AppView::navigate`.
- `settings.choose_dir` remains immediate-save for the folder only (existing
  behaviour) and must not clear unrelated dirty fields.
- No new crates, no persistence format changes, no unrelated redesign.
- Not addressed here: window-close/quit confirmation with unsaved changes
  (navigation away only), and provider key inputs retain their separate
  immediate Save controls.
