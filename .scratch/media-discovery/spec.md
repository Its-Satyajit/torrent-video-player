# Feature: Video-Only Torrent Search, Content Classification, Subtitles, Artwork & Organized Discovery

Status: implemented (2026-12-18)

## Summary

Upgrades the qBittorrent Nova plugin Discover experience into a content-first
streaming view: only torrents whose actual file list contains supported video
are shown, each torrent is classified by deterministic rules with confidence,
subtitles are detected/associated and retrieved on demand for playback, torrent
images are validated and used as library posters/artwork, and the Library is
organized around media items (movies, series, seasons, episodes) while keeping
the existing torrent engine, plugin compatibility, playback pipeline and
persistence intact.

## Documentation

- Architecture, classification rules, formats, selection behaviour, limits and
  testing: `docs/MEDIA.md`
- Screenshots: `.scratch/media-discovery/live/` (d1 Discover confirmed,
  d2 result details dialog, d3 category filter, d4 library media section,
  d5 settings content, d6 player Info panel with poster and subtitle controls,
  d7 library poster card, d8 media details dialog)

## Design decisions

- Inspection uses librqbit `list_only` for magnets (metadata only, no session
  registration, no download) and the plugin download handler for torrent links
  (prefetched `.torrent` reused for handoff).
- One shared `Inspection` derived purely from `(infohash, name, file list)` so
  it can be cached in SQLite and recomputed deterministically.
- `MediaItem` per video file with stable id `{infohash}:{file_index}`; series
  grouping happens at display time by normalized series title.
- External subtitle files and embedded tracks are kept separate; external
  files are fetched only when selected.
- Artwork and subtitle bytes are only retrieved for the specific validated
  candidate files, through the existing engine, with byte/timeout limits.
- Optional external metadata is disabled by default, needs `TVP_TMDB_API_KEY`,
  and rejects weak matches.
