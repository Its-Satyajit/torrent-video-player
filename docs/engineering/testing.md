# Testing

How the project is tested and which suite proves what. This document owns the
test strategy, the command list and the media pipeline suite; broader roadmap
process lives in [`../roadmap/testing.md`](../roadmap/testing.md), screenshots
and the debug bridge in [`DEBUG_BRIDGE.md`](../DEBUG_BRIDGE.md) and
[`CI.md`](../CI.md).

<!-- migrated from docs/MEDIA.md "Testing" -->
## Testing

- Unit tests: `media::*` (including provider adapters, availability parsing,
  candidate scoring/evidence), `search::organize`, `media::external`,
  `search::results` (dedupe), `coordinator::discover` (subtitle validation,
  unavailable magnet, provenance/user corrections, episode-title scoping,
  availability state).
- Integration: `tests/media_pipeline.rs` (6 tests, real torrent engine,
  seeder, headless mpv): mixed-content torrent confirmed → played → poster
  fetched/validated → external subtitle fetched/selected → delay/font size;
  software-only torrent excluded and refused; preferred-language auto
  selection and disabled subtitles; embedded subtitle track auto selection;
  category/poster corrections surviving restart and torrent removal; settings
  round trip. Plus an ignored real-VobSub smoke test
  (`real_vobsub_pair_is_detected_fetched_with_companion_and_selected`): given
  `TVP_VOBSUB_SAMPLE_IDX` pointing at a real `.idx` with sibling `.sub`, it
  verifies the pair folds into one asset, both files are fetched byte-exact to
  `<data_dir>/subtitles/` with matching base names, and mpv selects the
  external VobSub track. Verified against the FFmpeg sample
  `sub/VOB/X.The.Movie.DVDivX-SChiZO.idx/.sub` (sample not committed).
- External metadata integration:
  `tests/external_metadata.rs::external_metadata_enriches_movie_and_uses_validated_external_poster`
  runs the coordinator against a local TMDB-compatible mock server: disabled
  by default; enabling via `Command::SaveSettings`; lookup request carries the
  key/title/year; weak candidate ignored and confident match accepted; title,
  genres, overview, provider/id persisted; configured external poster
  downloaded, validated (300×450) and chosen as the automatic poster.
- Provider expansion integration (`tests/providers.rs`): mock TMDB/TVmaze/
  AniList/OMDb server covering cache reuse, fallback order, quota/retry
  accounting, 429 `Retry-After`, malformed/provider error classification,
  GraphQL errors, keyless opt-in and disable-clears-cache, legacy
  `providers.json` compatibility, redaction/0600 permissions, backup exclusion,
  alternate-title/season/absolute-numbering matching, and streaming
  availability (region caching, key requirement, attribution).
- GPUI interaction test: `discover_filters_media_library_and_content_settings_ui`
  in `tests/debug_ui.rs`.
- Live verification: local fixture torrent served over HTTP + a local seeder
  and tracker, installed through the real plugin URL/trust flow and inspected
  (`Movie · Feature film · 2023 · 1080p · confidence 70% · Subtitles: English ·
  poster.jpg · 2 other files not selected`). Played in the real player
  (`Adventure.Movie.2023.1080p.mkv`, 5 s, Completed download), clicked the
  external subtitle chip to fetch and select `English` (file written under
  `<data_dir>/subtitles/`, mpv external track selected), adjusted subtitle
  delay to 1.0 s and font size to 52, opened the Info panel (validated 300×450
  poster, classification and technical lines fully visible), opened the media
  details dialog (fits the window, Escape closes), category filter, Settings
  content section and Library poster card. Screenshots in
  `.scratch/media-discovery/live/`: `d1-discover-confirmed.png`,
  `d2-discover-details-dialog.png`, `d3-discover-movies-filter.png`,
  `d4-library-media.png`, `d5-settings-content.png`, `d6-player-info.png`,
  `d7-library-poster.png`, `d8-media-details.png`. The fixture poster is a
  solid-colour JPEG, so the poster areas show that real blue image rather than
  a placeholder.
- Not covered end to end: VobSub `.idx/.sub` retrieval against a real VobSub
  torrent (pairing/validation unit-tested only), AVIF decoding (unsupported),
  live TMDB/OMDb/TVmaze/AniList lookups and live streaming availability.


## GPUI interaction tests

<!-- migrated from docs/DEBUG_BRIDGE.md "Running the GPUI interaction tests" -->
## Running the GPUI interaction tests

GPUI's `test-support` feature is enabled only as a dev-dependency. Tests use
the real GPUI test platform (`TestAppContext`, `VisualTestContext`,
`Window::set_a11y_forced`) rather than mocks of the UI:

```sh
cargo test --test debug_ui
```

`tests/debug_ui.rs` covers:

- structured UI tree: stable IDs, roles, labels, bounds, parent-child links,
  focus and navigation clicks;
- text input focus/value, caret/selection editing, Backspace/Delete,
  navigation, shift-selection and clipboard paste, settings toggle
  `aria_toggled` state;
- `Ctrl+Shift+D` overlay toggling, a11y-tree exclusion and click-through;
- click by stable ID and coordinate click (notification dismiss);
- real torrent metadata resolution → file select → Start → Pause → Resume
  transitions through UI buttons and Downloads screen;
- local playback in a headless mpv backend → player controls/seek bar
  `ProgressIndicator`, `space` shortcut pause, Play/Pause click resume.

Other tests: `cargo test` (search plugin compatibility suites included), protocol unit tests, logging
truncation/redaction/scoping tests, component registry tests and overlay
overflow detection.
