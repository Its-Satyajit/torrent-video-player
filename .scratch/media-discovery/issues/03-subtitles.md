# Subtitle detection, language, association and player integration

Status: done (2026-12-18)

Files: src/media/subtitles.rs, src/media/model.rs, src/playback/controller.rs, src/ui/player.rs

## Verification

- Unit tests in the media services (`cargo test --lib media::`, `search::organize`,
  `coordinator::discover`) cover classification signals, subtitle formats,
  language detection, association/ambiguity, VobSub pairing, artwork roles,
  image validation/rejection, dedupe and organization filters.
- Integration tests (`cargo test --test media_pipeline`, 6 tests) run against
  the real torrent engine, a local seeder and headless mpv.
- GPUI interaction test `discover_filters_media_library_and_content_settings_ui`
  in `tests/debug_ui.rs`.
- Live verification with a local fixture torrent installed through the plugin
  URL/trust flow; screenshots in `.scratch/media-discovery/live/`.
- Limits and untested paths are listed in `docs/MEDIA.md` (VobSub retrieval not
  e2e tested, AVIF unsupported, live TMDB not verified).

## Follow-up (2026-12-18)

Real VobSub pair verified end to end with the FFmpeg sample
`sub/VOB/X.The.Movie.DVDivX-SChiZO.idx/.sub`: one asset with companion, both
files fetched byte-exact to `<data_dir>/subtitles/` with matching base names,
and mpv selects the external VobSub track. Covered by the ignored smoke test
`real_vobsub_pair_is_detected_fetched_with_companion_and_selected`
(`TVP_VOBSUB_SAMPLE_IDX=... cargo test --test media_pipeline real_vobsub -- --ignored`).
Language detection still uses the filename only, not the `.idx` header.
