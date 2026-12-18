# Artwork detection, validation, fetch, selection and library display

Status: done (2026-12-18)

Files: src/media/artwork.rs, src/coordinator/discover.rs, src/ui/library.rs, src/ui/media_details.rs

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

Live playback verification found the player controls panel and media details
dialog could extend below a 760 px window once the new subtitle and Info rows
were added. Fixed by making the player panel height a function of its optional
rows (`ui::layout::player_panel_height`, shared by the UI and embedded video
surface geometry), single-line horizontally scrollable subtitle chip rows,
and a viewport-relative max height for media dialogs. Verified live: panel
bounds end exactly at the window bottom, subtitle delay/font-size controls are
clickable, Info panel/poster and technical lines are visible, and the media
details dialog fits (y 74–686 at 1100×760).
## Follow-up (2026-12-18)

Optional external metadata verified end to end at coordinator level against a
local TMDB-compatible mock server (`tests/external_metadata.rs`): disabled by
default, enabled through `Command::SaveSettings`, lookup URL carries key/title/
year, weak candidates rejected, confident match enriches title/genres/overview/
provider/id, and the external poster is downloaded through the configured image
base, validated (300×450) and selected as the automatic poster. Live TMDB
remains unverified (no API key).
