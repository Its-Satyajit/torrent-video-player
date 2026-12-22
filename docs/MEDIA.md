# Media discovery, classification, subtitles and artwork

This document describes the media layer that turns qBittorrent search-plugin
results into a content-first Discover and Library experience.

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

## Video-only filtering and metadata inspection

- Extension list defaults: `mkv mp4 avi mov wmv webm m4v mpg mpeg ts m2ts ogv
  3gp vob flv`. Configurable via Settings → Content & Subtitles → Video
  extensions (persisted setting) or `TVP_VIDEO_EXTENSIONS`.
- A torrent is **eligible for Discover only when its actual file list contains
  at least one supported video file**. Titles, plugin categories and
  extensions are never trusted as proof.
- After a search, results in the revealed window are queued for inspection
  (max 8 worker threads, never the UI thread; priority queue ordered by seeder
  count with explicit user requests first; up to 120 results per search are
  checked automatically, the rest show "Not checked yet" with **Check
  contents** and **Check next results**):
  - **Magnet links** are resolved through the existing librqbit session using
    `AddTorrentOptions { list_only: true }`: peers/trackers/DHT deliver
    metadata only, the torrent is not added to the session and no content is
    downloaded. 12 s timeout per inspection; cancelled on a new search, cancel
    button or shutdown. The public `ngosang/trackerslist` best trackers
    (mirrored, cached, see README) are appended to the inspection input so
    magnets with no embedded trackers resolve reliably.
  - **Torrent links** are fetched through the plugin's own download handler
    (`nova2dl.py` → `download_torrent()` / `helpers.download_file()`), then
    parsed with the same `list_only` call. The downloaded `.torrent` is reused
    for the later handoff so the plugin is not called twice.
  - Successful metadata inspections are cached by infohash in memory and in
    SQLite (`media_inspections`, file list + name only; classification and
    assets are recomputed deterministically). Inspections also reuse torrents
    already in the downloads list. Failures are not cached.
- Discover states per card: *Queued for checking…*, *Resolving magnet metadata
  and checking video contents…*, *Video detected*, *No supported video found*,
  *Metadata unavailable: …*, *Not checked yet*. Unverified magnets are never
  presented as confirmed videos.
- Play only hands a torrent to the engine when its inspection is **confirmed**
  (or reuses an already resolved torrent with the same infohash). Clicking Play
  while an inspection is still running queues the handoff and completes it when
  the inspection confirms; non-video torrents are refused with an explanation
  and never added to downloads or the library.
- Inspection never creates library items; a torrent already in downloads with
  the same infohash is reused instead of duplicated.

## Classification rules and confidence

Inputs are the torrent title, the actual video filenames and the folder
structure. Signals are matched deterministically (no AI per result, no network
lookups during classification):

- Episode markers: `S01E12`, `1x12`, `Season 1 Episode 12`, `Episode 12`,
  `Title - 07` / `[Group] Title - 07` (anime release shape), Chinese
  `第12集/话/話/回`, and contextual bare/trailing numbers (`001.mp4`,
  `Title 001.mp4`) in multi-file collections; folder `Season 01` supplies the
  season number. Numbers up to 4 digits are accepted while year-like numbers
  (1900–2035) are rejected outside explicit episode markers; obvious
  specials/OVA/movie stems never get invented episode numbers.
- Resolution tokens (`2160p`/`4k`, `1440p`, `1080p`, `720p`, `576p`, `480p`,
  `360p`) and release years (1900–2035).
- Keyword families: anime (`anime`, `ova`, `ona`, `fansub`, release groups,
  anime episode shape, `Anime` folder), concert (`concert`, `unplugged`,
  `live at/in/from`, `full concert`, `world tour`, `symphony`), music video
  (`music video`, `official video`, `lyric video`, `vevo`, short `mv`),
  sports (league/event tokens and `full match`, `match highlights`, `world cup`,
  `formula 1`, …), documentary (`documentary`, `docuseries`, `national
  geographic`, `bbc horizon`, `the making of`), educational (`tutorial`,
  `course`, `lecture`, `lesson`, `udemy`, `coursera`, `workshop`, `how to`, …),
  adult (unambiguous explicit tokens such as `porn`, `xxx`, `hentai`, `nsfw`,
  `brazzers`, `onlyfans`, `xnxx`, `xvideos`, `pornhub`, `jav`, `r18`, plus
  explicit phrases/stems; ambiguous words like `naked`, `hardcore`, `erotic`,
  `stripper` or `ecchi` only count when two or more appear together, so
  mainstream titles such as *The Naked Gun*, *Hardcore Henry* or *Striptease*
  stay non-adult). Pending, unresolved results use the same conservative token
  check on their title so explicit Adult/NSFW rows are hidden before metadata
  finishes resolving.
- Categories: `Movie`, `TvShow`, `Anime`, `MusicVideo`, `Concert`, `Sports`,
  `Documentary`, `Educational`, `Adult`, `Other`, `Unknown`. Formats:
  `FeatureFilm`, `TvEpisode`, `SeriesCollection`, `ShortFilm`,
  `MusicPerformance`, `LiveEvent`, `Tutorial`, `Compilation`, `Unknown`.
- A batch of 10+ non-sample video files with no stronger structure falls back
  to `SeriesCollection` (never one Library card per file), and long
  absolute-numbered anime batches without season tags are preferred as
  **Anime** when anime episode shapes dominate.
- Overlaps are modelled with tags/genres instead of contradictions: a sports
  documentary is `Documentary` with genre `Sports` and tag
  `sports-documentary`; anime keeps its `TvEpisode`/`SeriesCollection`/
  `FeatureFilm` format and is filterable as **Anime**; `Anime` is a Discover
  content filter.
- Confidence: each signal family scores evidence (episode patterns 0.8–0.85,
  explicit keyword families 0.75–0.9, movie structure 0.35 base + year 0.15 +
  resolution 0.10 + release tokens 0.10 + single-video 0.05); the highest
  scoring family wins with a small corroboration bonus (+0.05 when a year or
  resolution was also found), rounded to 0.01. Bands: **high ≥ 0.70**, **medium
  0.45–0.70** (shown with "(uncertain)"), **low < 0.45** → category stays
  `Unknown` instead of guessing.
- Source: `filename`, `torrent_metadata`, `external_metadata`,
  `user_correction`. User corrections are persisted and never overwritten by
  later refreshes.
- Batch markers such as `(Episode 1-1155 + Specials + Movie)` and release
  tags are removed from `clean_title`, so `[台配] 海贼王 (One Piece) (Episode
  1-1155 + Specials + Movie)` reads `海贼王 (One Piece)`.
- Duration is not used for classification.

## Search organization

- Deduplication: magnet infohash (`xt=urn:btih:`, hex or base32 normalised to
  lowercase hex40) or normalised link. Titles are never used for identity.
  Duplicates across providers merge into one entry with `provider_count` and
  keep every provider's link/seed count as alternative sources; a magnet is
  preferred as the primary handoff link. Confirmed results are additionally
  merged by inspected infohash.
- Filters/sort (remembered in settings): content category (All Videos, Movie,
  TV Show, Anime, Music Video, Concert, Sports, Documentary, Educational,
  Adult only when enabled, Other), sort by Seeders, Size, Newest, Relevance
  (plugin order) or Title, provider restriction (existing source chips), and a
  **Video torrents only** toggle that shows non-video / unavailable /
  not-yet-checked results too.
- Result cards show: title (cleaned from the actual filename/name), original
  torrent name when different, category with uncertainty note, format, year,
  resolution, size, seeders/leechers, date, provider(s), magnet vs plugin
  download, video count, detected subtitle languages, cached poster artwork
  when available, and the inspection state. Actions: Play / Stream, Add to
  Library, View Details, Description (http/https only), Check contents for
  deferred results.

## Adult / NSFW

- Hidden by default everywhere (Discover entries, Library groups, category
  chips). Enabled only via Settings → Content & Subtitles → Show adult content.
- Classification is conservative (unambiguous tokens only) and applied before
  any poster lookup, so disabled state never shows adult titles or artwork.
- Adult items can be corrected to/from the category in media details when the
  setting is on.

## Subtitles

Supported formats: `srt`, `ass`, `ssa`, `vtt`, `sub`, `idx`, `sup`, `smi`/
`sami`, `ttml`, `dfxp`. VobSub `.idx` + `.sub` are one asset with a companion;
both files are retrieved together and saved with the same base name so mpv
reads the pair.

Detection and association (`media/subtitles.rs`):
- Language from the filename: ISO 639-1/639-2 codes and English names for 39
  languages (English, Hindi, Japanese, Bengali, Spanish, French, German,
  Korean, Chinese, …). Unknown → `Unknown`, never guessed from the torrent.
  `Movie.en.hi.srt` = English + hearing-impaired; a bare `.hi.` is Hindi.
  Flags: hearing-impaired, forced, default, commentary, vobsub.
- Association order: exact base name → base name minus trailing language/flag
  tokens → episode marker (season+episode, same folder or root) → otherwise
  unassociated. More than one matching video marks the subtitle **ambiguous**
  and it is never auto-attached. Unmatched/ambiguous files are kept on the
  item and can be attached or detached by the user in Details.

Playback:
- Embedded container tracks and external subtitle files are shown separately
  in the player ("Subtitles" chips vs "Subtitle files" chips). Embedded tracks
  come from mpv's `track-list` (`external: false`); external files are added
  with `sub-add … select` and appear as `external: true` tracks.
- Files are listed from the torrent file list and **not downloaded until
  selected**. Selecting one fetches only that file (plus `.sub` companion for
  VobSub) through `fetch_file_bytes` (selects the subtitle alongside existing
  selection, restores awaiting-selection state afterwards), validates it
  (non-empty; text formats reject binary garbage; UTF-16 BOM accepted), stores
  it under `<data_dir>/subtitles/`, and hands the local path to mpv.
- Auto selection: Settings → *Auto-select subtitles* (on by default) and
  *Preferred subtitle language*. Per-item preferred subtitle wins; otherwise
  the preferred language picks an external file (preferring non-HI) or a
  matching embedded track once tracks load. Turning the toggle off or selecting
  **Off** disables subtitles; nothing is fetched automatically.
- Controls: track selection, Off, external file selection, subtitle delay
  ±0.5 s (`sub-delay`, clamped ±600 s), font size A−/A+ (20–120).
- Persistence: downloaded subtitle paths and user associations/preferences are
  stored on the `MediaItem`. The original subtitle file bytes are preserved.

## Artwork

Recognised image formats: JPEG, PNG, WebP, GIF (first frame), BMP; **AVIF is
recognised but not decodable by the current image stack** and is reported as
unavailable rather than used.

Candidate detection uses the actual file list only (no downloads):
`poster`, `cover`, `folder`, `movie`, `series`, `show` → poster (series poster
for TV/anime-shaped torrents); `folder.jpg` inside `Season NN/` or
`seasonNN` → season poster; `banner` → banner; `fanart`/`backdrop`/
`landscape`/`background` → backdrop; `thumb`/`thumbnail`/`still`/`episode`/
`ep` + episode marker → episode thumbnail (matched to its episode); screenshots
(`screen*`, `preview`, `sample`, `contact`) and any other image are recorded
with role `Unknown` and never automatically used as a poster.

Validation (`validate_and_process`): size cap 12 MiB, dimensions ≤ 8000 px and
≤ 36 Mpixel, decoder allocation limit 128 MiB, format decided by content (not
extension; a mismatch is recorded), corrupt/truncated data rejected without
panicking, landscape images guessed as posters demoted to `Backdrop`
(aspect > 1.4). A downscaled JPEG (max 480×720) is cached under
`<data_dir>/artwork/` and the original bytes are preserved alongside.

Retrieval and selection:
- Only identified poster/backdrop/first-episode-thumbnail candidates are
  fetched (typically 1–3 small files, 45 s timeout), each via
  `fetch_file_bytes` selecting only that file. Nothing else in the torrent is
  downloaded; unrelated/`Unknown` images are never fetched.
- Selection priority: user-selected artwork → verified external-provider
  artwork → poster/season/episode artwork from the torrent → neutral fallback
  (never a fabricated poster or an unrelated image). User selection and any
  reset-to-automatic are persisted and survive restarts and metadata refreshes.
- Artwork and media items are persisted independently from torrent sessions in
  `media_items`, so posters stay available after a torrent is removed from the
  download queue. Files on disk remain valid until deleted by the user.
- In the Library, movies show a poster card; series are one entry grouped by
  season with episode rows (episode thumbnails when validated); "Other videos"
  lists uncategorised/other items. Details lets the user switch posters, reset
  to automatic, refresh unavailable artwork, and correct the category.
- The player Info panel shows the associated poster, title/category and
  subtitle summary without covering the video.

## Library model

`MediaItem` (one per non-sample video file, stable id `{infohash}:{file_index}`)
holds: title, series title, category, format, tags, genres, confidence, source,
year, resolution, season, episode, user correction flag, poster/user
poster/backdrop paths, the video file asset, subtitle asset records (format,
language, flags, association, local path, user-assigned flag), artwork asset
records (role, dimensions, cached paths, validation, user selection, external
URL), and optional external metadata. Media items are grouped at display time
into movies, TV/anime series → seasons → episodes, and other videos. Raw
torrent and local-file cards remain available below the media sections.

## Third-party services (external metadata, availability)

See [`docs/INTEGRATIONS.md`](INTEGRATIONS.md) for the full capability model,
attribution/terms review list and deferred integrations. Optional and disabled
by default; the app works normally with no provider, no key or an unreachable
provider. Settings → **Services** holds the master
*External metadata* toggle and one row per provider (status, usage,
capabilities, **Test**; keyed providers have a masked key field, **Save** and
**Remove**; keyless providers have **Enable/Disable**):

- **TMDB** (`ProviderId::Tmdb`, keyed, preferred): `/search/movie`,
  `/search/tv`, `/tv/{id}/season/{n}` and watch-providers paths.
- **TVmaze** (`ProviderId::Tvmaze`, keyless, opt-in): `/search/shows` and
  `/shows/{id}/episodes`; series and episode metadata under CC BY-SA 4.0.
- **OMDb** (`ProviderId::Omdb`, keyed, fallback): `s=` search plus one `i=`
  detail call. Free plan quota: 1,000 requests/day.
- **AniList** (`ProviderId::Anilist`, keyless, opt-in, anime only): GraphQL
  media search with romaji/English/native/synonym titles, `idMal`,
  `streamingEpisodes`, season hints and absolute-numbering tolerance.

Metadata lookup order: TMDB → AniList → TVmaze → OMDb for Anime; TMDB → TVmaze
→ OMDb otherwise. Keyless providers are stored as non-secret enable flags in
`providers.json`; old files without the flags load with them disabled.

### Keys and redaction

- Stored in `<data_dir>/providers.json` (mode `0600` on Unix, atomic
  temp-file + rename), **not** in `AppSettings`, the `settings` table, debug
  snapshots, logs or `.tvpbackup` archives.
- The Settings field is a masked input; the stored key is never read back into
  the UI (status shows only *Configured* / *Configured from environment*).
- `TVP_TMDB_API_KEY` and `TVP_OMDB_API_KEY` remain as environment fallbacks;
  `TVP_TMDB_BASE_URL`, `TVP_TMDB_IMAGE_BASE`, `TVP_OMDB_BASE_URL`,
  `TVP_TVMAZE_BASE_URL` and `TVP_ANILIST_BASE_URL` override endpoints.
- Removing a key or disabling a provider clears that provider's cached
  responses and resets its failure state.
- Error messages, statuses, provenance and logs never contain a key or a
  request URL.

### Quota, caching, retries and fallback

- A provider is skipped when it lacks a key (keyless provider disabled), its
  key was rejected (401/403 or provider invalid-key body), it is cooling down
  (60 s after network/timeout/5xx/malformed errors, 15 min or `Retry-After`
  after a 429), or its daily budget is spent (OMDb 1,000/day, counted before
  every HTTP attempt including retries and persisted per UTC day). Cache hits
  never spend quota.
- Requests are spaced per provider (TMDB/OMDb 250 ms, TVmaze 600 ms, AniList
  2,000 ms). Transient network/5xx failures get at most one retry for
  TMDB/TVmaze/AniList (none for OMDb); every attempt is counted. Malformed
  bodies and provider error bodies (including OMDb HTTP-200 `Response:
  "False"` and GraphQL error entries) are classified distinctly and never
  cached.
- One lookup runs at a time (queued in the coordinator); items that already
  have an `external_id` or a user correction are not looked up again.
- Responses are cached in the `provider_cache` table (migration v9) with a
  `v1:` schema prefix: 7 days for searches (including valid "no match"), 30
  days for season/episode and OMDb details, 24 h for availability. Expired rows
  are purged at startup; Settings shows the cached count and has **Clear
  cache**.
- A candidate is accepted only when the kind matches and confidence (multi-
  variant title similarity + year agreement, season-hint checks) is ≥ 0.6.
  Accepted matches add title/series title (when not user corrected), year,
  genres, overview, external ids and an optional poster (validated and cached
  like torrent artwork). Episode titles apply only to the matching episode.
- `MediaItem.metadata_provenance` records provider, external ids, matched
  title/field, confidence, supplied fields and non-sensitive evidence; user
  corrections always win and keep existing provenance. The details dialog
  shows the provenance line.
- Streaming availability is a separate capability: Settings toggle + region
  (default `US`), TMDB-matched items only, offers grouped by Stream/Free/Ads/
  Rent/Buy in the details dialog, links to the TMDB watch page only (never a
  video source), JustWatch/TMDB attribution shown.
- All network work runs off the UI thread; failures fall through to the next
  provider and end as "no match" without surfacing an app error.
- Tested against local mock HTTP servers only (`tests/external_metadata.rs`,
  `tests/providers.rs`); live TMDB/OMDb/TVmaze/AniList services have **not**
  been exercised in this environment (no API keys), so live availability is
  unverified.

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

## Known limitations

- No OS sandbox for search plugins (see `docs/SEARCH_PLUGINS.md`).
- Classification is rule-based on filenames/titles/structure: genre-level and
  language-specific conventions outside the keyword lists can be misclassified;
  low-evidence content stays `Unknown` and can be corrected manually.
- Samples/trailers are excluded from main video selection and media items when
  other videos exist, but `sample` must appear as a name token to be detected.
- AVIF images are recognised but not decoded.
- Only one subtitle appearance control (font size) and delay; no colour/font
  family selection. No picker for arbitrary local subtitle files outside the
  torrent/tested sources.
- VobSub has no language metadata parsing from the `.idx` header (`id: en`):
  language detection uses the filename only, so an unnamed `.idx` shows
  `Unknown` language. VobSub retrieval itself is verified against a real
  sample.
- External metadata requires a TMDB/OMDb key for those providers (TVmaze and
  AniList are keyless but opt-in); the full pipeline and poster fetch were
  verified against local mock servers, not against live services. Streaming
  availability requires a TMDB key and displays links only.
- Episode thumbnails are only fetched for the first thumbnail candidate per
  torrent; series/season posters use validated torrent or external artwork when
  present, otherwise the neutral fallback.
