# Media architecture

How the media services are structured and how they behave under load. The
feature behaviour is in [`../product/features/media.md`](../product/features/media.md);
its tests are in [`testing.md`](testing.md).

## Architecture and services

All media logic lives in `src/media/` as deterministic, UI-free services that
are unit-tested directly, and is wired into `src/coordinator/discover.rs`
(background work + state) and the GPUI screens (`src/ui/search.rs`,
`library.rs`, `media_details.rs`, `player.rs`, `settings.rs`).

| Service | Module | Responsibility |
|---|---|---|
| Asset rules | `media/kinds.rs` | Configurable extension lists; classifies files into video / subtitle / artwork / supporting / unrelated |
| Classification | `media/classify.rs` | Content category, format, tags, genres, resolution, year, episode marker, confidence, source |
| Subtitles | `media/subtitles.rs` | Format + language detection, video association, VobSub companion pairing |
| Artwork | `media/artwork.rs` | Candidate detection by name/folder, safe image validation, poster rendering, cache paths |
| Inspection model | `media/inspect.rs` | `Inspection` (videos, subtitles, artwork, classification) derived from the real file list |
| Media library model | `media/model.rs` | `MediaItem` per video file, merge preserving user choices, grouping into movies / series / seasons / episodes |
| External metadata | `media/external.rs` | Pure parsing/matching for TMDB and OMDb responses, shared candidate scoring, alternate titles and match evidence |
| Provider service | `media/providers/` | Key/opt-in file (0600), capability descriptors, daily quota ledger, versioned SQLite response cache, fallback order, retries and rate-limit cooldowns; `tvmaze.rs` and `anilist.rs` adapters |
| Availability | `media/availability.rs` | TMDB Watch Providers / JustWatch parsing, region normalization, 24 h cache policy, attribution |
| Result organization | `search/organize.rs` | Dedupe by infohash, video-only filter, content categories, adult visibility, sorting |
| Coordinator integration | `coordinator/discover.rs` | Inspection queue, handoff gate, media registration, artwork fetch, subtitle fetch, corrections |
| Metadata-only inspection | `torrent/inspect.rs` | librqbit `list_only` metadata resolution (no torrent registered, nothing downloaded) |
| Single-file fetch | `torrent/manager.rs::fetch_file_bytes` | Selects only the requested file alongside existing selection, streams its bytes, restores awaiting-selection state |

## Performance and resource considerations

- Inspections: 8 worker threads, 12 s timeout each, priority queue by seeder
  count (user-requested first), 120 results per search automatic + batches of
  60 on demand, cached in memory and SQLite (max 500 rows), list-only
  resolution downloads metadata pieces only.
- Discover rendering: only the visible rows of the revealed page (20 results
  per page) are built; the cached summary is shared by reference instead of
  cloned per frame, and rendering never triggers reveal-more (wheel at the
  bottom or **Show more results** does). Default `Seeds` sorting groups
  confirmed video results first (seed-ordered), then checking results, then
  checked non-video/unavailable/deferred rows when Show all is enabled, so new
  unchecked results never push already-confirmed videos down.
- Asset retrieval: one small file per request with byte cap and timeout;
  in-flight sets prevent duplicate fetches; images validated with strict
  decode limits before any resize/encode; failed fetches leave the asset
  unavailable (retry via Refresh artwork).
- No network or disk work runs on the GPUI thread; the UI stays responsive
  during search, inspection, classification and asset retrieval.
