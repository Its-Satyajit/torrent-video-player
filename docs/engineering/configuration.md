# Configuration reference

Every environment variable this project reads, verified against the source at
the commit that introduced this file. Nothing else is read from the
environment; persisted user settings live in the settings database
(`docs/README.md` → Data locations in `README.md`) and take precedence where
both exist.

Linux is the current supported platform. Variables the source only compiles or
only consults on one platform say so.

## Application: display and windowing

| Variable | Purpose | Default | Accepted values | Required | Consumer | Notes |
|---|---|---|---|---|---|---|
| `SWARMIO_WINDOWING` | Force a windowing backend | unset (Wayland when available, X11 fallback) | `wayland`, `x11`; anything else falls back to the default | optional | `src/main.rs` `windowing_preference` | Linux only |
| `SWARMIO_FORCE_WAYLAND` | Alias for `SWARMIO_WINDOWING=wayland` | unset | `1` | optional | `src/main.rs` | Ignored when `SWARMIO_WINDOWING` is set |
| `SWARMIO_FORCE_X11` | Alias for `SWARMIO_WINDOWING=x11` | unset | `1` | optional | `src/main.rs` | Ignored when `SWARMIO_WINDOWING` is set |

## Application: media and playback

| Variable | Purpose | Default | Accepted values | Required | Consumer |
|---|---|---|---|---|---|
| `SWARMIO_VIDEO_EXTENSIONS` | Override the file extensions treated as video | built-in list | comma-separated extensions, e.g. `mkv,mp4` | optional | `src/media/kinds.rs` `from_settings` |
| `SWARMIO_TMDB_API_KEY` | TMDB metadata/artwork provider key | unset | TMDB API key | optional — the provider stays disabled without it | `src/media/providers/mod.rs` |
| `SWARMIO_OMDB_API_KEY` | OMDb metadata provider key | unset | OMDb API key | optional — the provider stays disabled without it | `src/media/providers/mod.rs` |
| `SWARMIO_TMDB_BASE_URL` | TMDB API base | `https://api.themoviedb.org/3` | URL | optional | `src/media/providers/mod.rs` |
| `SWARMIO_TMDB_IMAGE_BASE` | TMDB image base | `https://image.tmdb.org/t/p/w342` | URL | optional | `src/media/providers/mod.rs` |
| `SWARMIO_OMDB_BASE_URL` | OMDb API base | `https://www.omdbapi.com` | URL | optional | `src/media/providers/mod.rs` |
| `SWARMIO_TVMAZE_BASE_URL` | TVmaze API base (keyless) | `https://api.tvmaze.com` | URL | optional | `src/media/providers/mod.rs` |
| `SWARMIO_ANILIST_BASE_URL` | AniList API base (keyless) | `https://graphql.anilist.co` | URL | optional | `src/media/providers/mod.rs` |

A persisted settings value for the video extension list takes precedence over
`SWARMIO_VIDEO_EXTENSIONS` (`VideoKindSet::from_settings`).

## Application: search plugins

| Variable | Purpose | Default | Accepted values | Required | Consumer |
|---|---|---|---|---|---|
| `SWARMIO_PYTHON` | Python interpreter used to run Nova search plugins | unset (search `python3`, `python3.14`, `python3.13`) | path or command name | optional | `src/search/nova.rs` `detect_python` |

The search order is the explicit `SWARMIO_PYTHON` first, then the built-in
candidates; an interpreter older than the runtime's requirement is reported in
the error text rather than silently used.

## Development and diagnostics

| Variable | Purpose | Default | Accepted values | Required | Consumer | Notes |
|---|---|---|---|---|---|---|
| `SWARMIO_FRAME_LOG` | 5-second frame-phase summary (draw p50/p95, slow views) | off | any value except ``, `0`, `false`, `off` turns it on | optional | `src/perf.rs` | Needs a build with `--features frame-profiler` for the GPUI phase counters; see `docs/PERFORMANCE.md` |
| `SWARMIO_DEBUG_BRIDGE` | Enable the development debug bridge (JSON Lines over a Unix socket) | on in debug builds | `0`, `false`, `off`, `no` disable it | optional | `src/debug/bridge.rs` | Debug builds only; release builds compile the bridge out |
| `SWARMIO_DEBUG_SOCKET` | Override the debug bridge socket path | `$XDG_RUNTIME_DIR/swarmio/debug.sock`, else under the data/home directory | path | optional | `src/debug/bridge.rs` | Debug builds only |

## Tests (opt-in env vars)

| Variable | Purpose | Default | Accepted values | Required | Consumer |
|---|---|---|---|---|---|
| `SWARMIO_UPDATE_SCREENSHOTS` | Accept new pixels as the screenshot baseline | off | any value except `0` | optional | `tests/ui_screenshots.rs` |
| `SWARMIO_UI_BASELINE_DIR` | Directory holding screenshot baselines | `target/ui-screens/baseline` | path | optional | `tests/ui_screenshots.rs` |
| `SWARMIO_REAL_PLUGIN_DIR` | Folder of real qBittorrent `.py` plugins for the ignored smoke test | unset | path | required for `real_community_plugins_smoke` | `tests/search_plugins.rs` |
| `SWARMIO_REAL_PLUGIN_QUERY` | Query used by that smoke test | `ubuntu` | text | optional | `tests/search_plugins.rs` |
| `SWARMIO_VOBSUB_SAMPLE_IDX` | Real VobSub `.idx` sample (companion `.sub` expected beside it) | unset | path | required for the ignored VobSub test | `tests/media_pipeline.rs` |
| `SWARMIO_VISUAL_GATE` | Run the screenshot comparison in CI | unset | `1` | optional | `.github/workflows/ci.yml` (currently disabled) |

`SWARMIO_VISUAL_GATE` is read by the CI workflow, not by Rust code.
