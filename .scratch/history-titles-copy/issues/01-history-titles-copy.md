# Home and History copy, titles and contrast (F21)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` finding F21.
Spec: `../spec.md`.

## Scope

- Cleaned titles with raw filenames secondary on Home hero, Home history cards
  and History rows.
- Human-readable `Last played 14 Nov 2023` date format.
- Higher-contrast `CONTINUE WATCHING` pill on the hero.
- Registry, tests, docs and screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–6.

## Comments

Implemented (2026-12-22):
- `src/core/state.rs`: `civil_date` helper, `format_human_date` (`14 Nov
  2023`), unit test; ISO `format_date` kept for logs/plugin metadata.
- `src/ui/history.rs`: `history_display_title(entry, media_title)` (stream
  `—` prefix handling, `clean_title`, secondary file name); History rows use
  cleaned title/file/human date with `history.entry.<id>.{title,file,last_played}`;
  unit test.
- `src/ui/home.rs`: `history_display`/`hero_title_meta` use the helper; hero
  renders `home.hero.{badge,title,file,last_played}` and the badge is a
  `media_scrim(0xCC)` pill; history cards use cleaned titles, file line and
  human dates.
- `src/ui/component_registry.rs`: static hero ids and dynamic
  `home.history.*.{file,last_played}` / `history.entry.*.{title,file,last_played}`.
- Tests (`tests/debug_ui.rs`): new Home/History cleaned-title, secondary-file,
  human-date and hero-badge test.
- Docs updated (`UI_DESIGN.md`, audit status). Screenshot baseline re-seeded
  for the changed Home hero/cards; all baselines match.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
