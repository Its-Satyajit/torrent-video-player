# Home and History copy, titles and contrast (F21)

Implementation spec for finding F21 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md). This is P2
item 16 of the audit's prioritized improvement plan.

## Problems

- **F21** — The Home continue-watching hero and History cards render raw
  torrent/file names (`Another.Movie.2021.1080p.mkv`) when no metadata title
  exists; dates read as ISO (`Last played 2026-12-22`); the
  `CONTINUE WATCHING` label is low contrast on the lighter gradient area.

## Design

### Cleaned title with filename secondary

- Add `history_display_title(entry, media_title)` (used by Home hero, Home
  history cards and the History list):
  - pick the file name from the history title (the part after ` — ` when the
    stream label is present),
  - title = MediaItem title when available, else `media::classify::clean_title`
    of the file name, else the stored title,
  - secondary filename = the raw file name when it differs from the title.
- Home hero renders the cleaned title (`home.hero.title`) with the filename
  underneath in small muted mono (`home.hero.file`) when there is one.
- Home history cards show the cleaned title (card aria label uses it) with the
  filename as a secondary line (`home.history.<id>.file`).
- History page rows use the cleaned title (`history.entry.<id>.title`) with
  the filename as a secondary line (`history.entry.<id>.file`).

### Human date format

- Add `format_human_date(unix_secs)` producing e.g. `14 Nov 2023` (day, short
  month name, year) alongside the existing ISO `format_date` (kept for logs
  and plugin metadata).
- Home hero, Home history cards and the History list show
  `Last played 14 Nov 2023` (`home.hero.last_played`,
  `history.entry.<id>.last_played`).

### CONTINUE WATCHING contrast

- The hero eyebrow label becomes a pill badge (`home.hero.badge`) with a dark
  `theme::media_scrim(0xCC)` background behind `theme::MEDIA_TEXT`, so it
  stays legible over the lighter part of the hero gradient/artwork.

## Files

- `src/core/state.rs` — `format_human_date` + unit tests.
- `src/ui/history.rs` — `history_display_title`, cleaned title/secondary/date
  in list rows, new row ids.
- `src/ui/home.rs` — hero and history card title/file/date, badge pill, new ids.
- `src/ui/component_registry.rs` — `home.hero.{title,file,last_played,badge}`,
  dynamic `home.history.*.file`, `history.entry.*.{title,file,last_played}`.
- `tests/debug_ui.rs` — new history-title/date/contrast test plus existing
  expectations; screenshot baselines re-seeded where pixels move.
- `docs/UI_DESIGN.md`, audit implementation status.

## Acceptance criteria

1. A history entry titled `Another.Movie.2021.1080p.mkv` shows `Another Movie`
   in Home hero, Home history card and History list, with
   `Another.Movie.2021.1080p.mkv` as the secondary filename line.
2. Stream-prefixed titles (`Torrent Name — file.mkv`) derive the filename from
   the file part; entries with a MediaItem use its title and keep the filename
   secondary.
3. History dates render as `Last played 14 Nov 2023` (`format_human_date`)
   in hero, cards and History list; `format_date` stays ISO for logs/plugins.
4. `home.hero.badge` reads `CONTINUE WATCHING` on a `media_scrim(0xCC)` pill.
5. Existing history remove/clear, Home shelf overlap and Library tests pass;
   desktop and compact layouts stay unclipped.
6. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
