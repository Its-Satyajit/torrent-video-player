# Group long-running anime series torrents as one series

Fix the bug where adding a complete-series anime torrent (for example the
One Piece Episode 1–1155 batch) creates 1000+ individual videos in Library
instead of one series group.

## Problems

- Episode parsing only accepts 1–3 digit episode numbers, only recognises
  `Title - 01` without a bracket prefix when the filename starts with `[Group]`,
  and does not recognise Chinese episode markers or bare-numbered files
  (`001.mp4`, `One Piece 001.mp4`).
- When episode parsing fails for most files, `classify_torrent` produces
  `VideoFormat::Compilation`/`Unknown`; `group_media_items` then shows one
  Library card per video file instead of one series card.
- `clean_title` leaves batch metadata such as `(Episode 1-1155 + Specials +
  Movie)` in the series title.

## Design

- Accept 4-digit episode numbers in all episode patterns and in the
  `Title - NNN` anime pattern, skipping plausible years (1900–2035).
- Accept `Title - NNN` without requiring a `[Group]` prefix, and add Chinese
  `第NNN集/话/話/回` markers and contextual bare/trailing episode numbers for
  multi-file collections (`001.mp4`, `One Piece 001.mp4`,
  `海贼王 001 [1080p].mp4`), excluding obvious specials/movie stems from
  invented numbers.
- Treat a torrent with 10+ non-sample videos and no other structure as a
  series collection, so an opaque 1000-file series batch still renders as one
  series card instead of 1000+ cards.
- Broaden anime shape detection to CJK/bracket-numbered files and prefer Anime
  for long absolute-numbered series without season tags.
- Cut batch markers like `(Episode 1-1155 ...)` from `clean_title`, so the
  series title reads `海贼王 (One Piece)` rather than the whole release blurb.
- Keep `MediaItem::from_inspection` one-item-per-file (episode) design and
  series grouping at display time.

## Files

- `src/media/classify.rs` — episode parsing, large-collection fallback, title
  cleanup, classification tests.
- `src/media/model.rs` — grouping regression test for the long series batch.
- docs (if behaviour notes need updating).

## Acceptance criteria

1. A synthetic One Piece-style batch (1155 numbered files, including 4-digit
   numbers and Specials/Movie files) classifies as a series collection and
   `group_media_items` returns one series with all numbered episodes, not
   1000+ movie/other cards.
2. Unbracketed `Title - 001`, Chinese `第001集`, bare `001.mp4` and
   `Title 001.mp4` patterns parse episode numbers contextually; year-like
   numbers in movie names stay unparsed.
3. The torrent title cleanup yields `海贼王 (One Piece)` for the reported
   release name.
4. Existing classifier/media grouping tests keep passing.
5. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
