# Group long-running anime series torrents as one series

Status: Done

Source: user report — adding the One Piece Episode 1–1155 magnet created
1000+ videos in Library.
Spec: `../spec.md`.

## Scope

- Episode parsing for long/CJK/absolute-numbered anime batches.
- Large-collection fallback grouping and anime preference.
- Series title cleanup.
- Regression tests for classifier and media grouping.

## Comments

- Implemented in `src/media/classify.rs` (4-digit/CJK/contextual episode
  parsing, large-collection `SeriesCollection` fallback, long-anime preference
  and `clean_title` batch marker removal) and `src/media/model.rs` (series items
  no longer inherit the first episode number for untagged extras).
- Added regression tests for episode parsing, One Piece title cleanup, a
  1155-episode + Special + Movie batch rendering as one series with 1,157 rows
  and no movie/other cards, and opaque large collections.
- Verified with `cargo test --lib media::` and against the existing local
  One Piece media set (1,162 rows: 1,155 unique episodes + 7 extras, all one
  `One Piece` series collection).
