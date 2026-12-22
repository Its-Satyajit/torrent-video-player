# Torrent details wayfinding and selection clarity (F11, F12, F13)

Implementation spec for findings F11–F13 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problems

- **F11** — File/folder selection uses tinted rows and Select/Deselect text
  buttons with no checkboxes; the header meta (`3 videos • 3 selected (3.0 MB)
  • 4.0 MB`) is terse; the `UP NEXT` badge is unexplained.
- **F12** — Header `Play`, `Download selected` and per-row `Play` compete with
  no explanation of how they differ; two primary buttons can appear at once.
- **F13** — Torrent details has no back affordance and no active nav state
  (`Screen::TorrentDetails` is not a primary nav destination).

## Design

### F11: checkboxes and plain selection summary

- Replace the per-file and per-folder Select/Deselect text buttons with real
  checkboxes (role `CheckBox`, `aria_toggled`) keeping the existing ids
  `details.file.<index>.select` and `details.folder.<section>.<path>.select`.
  - File checkboxes show checked when selected; click toggles that file.
  - Folder checkboxes show checked when every file in the folder is selected;
    click selects all folder files or deselects them, matching the current
    action.
- Add `details.summary` under the title with a plain sentence:
  - No selection: `N videos in this torrent · nothing selected yet · X total`
  - Selection: `S of N videos selected (Y) · X total`
  - Single-file/non-video statuses keep `N files · X total`.
- Replace the `UP NEXT` badge with `Play button uses this`
  (`details.file.<index>.primary`, role `Status`, aria label
  `The Play button uses this video`) so the header Play target is explicit.

### F12: clear labels and one primary action per context

- Header actions:
  - `Download selected` becomes the primary action while awaiting selection
    with ticked videos (tooltip: download only the ticked videos).
  - `Play now` (`details.play`) streams the marked video immediately; it is
    secondary while `Download selected` is available and primary otherwise
    (tooltip explains it uses the marked video).
  - `Download all videos` remains the primary action when nothing is selected.
  - Order: download-all, download-selected, play-now, pause/resume/retry.
- Per-row Play becomes a default `Play this` button
  (`details.file.<i>.play`, aria label `Play this video now`, tooltip explains
  it starts that file immediately and the checkbox controls downloading) so it
  no longer competes with the header primary action.
- Update `details.selection_hint` wording to mention ticking checkboxes,
  `Download selected`/`Download all videos`, and that `Play now` streams the
  marked video without waiting for the download.

### F13: back affordance under Downloads

- Add a `Back to Downloads` button at the top of Torrent details
  (`details.back`) that navigates to `Screen::Downloads`.
- Highlight `nav.downloads` while on `Screen::TorrentDetails` in both desktop
  and compact navigation (no other nav item highlighted), matching the screen
  living under Downloads.

## Files

- `src/ui/torrent_details.rs` — back button, summary helper, checkbox helper,
  primary action ordering/variants/labels/tooltips, hint copy, primary badge.
- `src/ui/shell.rs` — active nav selection maps TorrentDetails to Downloads.
- `src/ui/component_registry.rs` — `details.back`, `details.summary`; update
  dynamic file/folder/select/play descriptions and add `.primary`.
- `tests/debug_ui.rs` — update existing expectations; add wayfinding desktop +
  compact test and checkbox/summary/action clarity assertions.
- `docs/UX_FIRST_TIME_AUDIT.md`, `docs/UI_DESIGN.md`.

## Acceptance criteria

1. File rows and folder rows expose checkboxes (`role == CheckBox`,
   `toggled` reflects selection) with existing ids; selecting/deselecting via
   checkboxes still updates torrent selection and folder-tree tests.
2. Header summary uses plain `S of N videos selected (...) · X total` /
   `nothing selected yet` wording via `details.summary`.
3. Primary badge reads `Play button uses this` with an explanatory label/tooltip;
   `UP NEXT` no longer appears.
4. Awaiting selection: `Download selected` is primary when files are ticked;
   `Play now` is secondary; before selection `Download all videos` is primary.
   Completed/downloading: `Play now` is primary. Per-row action is `Play this`
   with tooltip; hints explain the difference.
5. `details.back` returns to Downloads; `nav.downloads` is toggled/selected on
   Torrent details at desktop and in the compact menu, and no other nav item
   is selected.
6. Existing file selection, folder collapse, download, pause/resume, play and
   technical details behaviours keep working.
7. Desktop and 600×900 layouts stay unclipped; tests, fmt, clippy, full suite
   and screenshot gate pass.
