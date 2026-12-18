# qBittorrent search plugin compatibility

Status: implemented (2026-12-18)

## Compatibility reference (pinned)

- Upstream: https://github.com/qbittorrent/qBittorrent
- Tag: `release-5.3.1`
- Commit: `f3cfbccd42dc07e7aa174b525f6d6dfd2d0595a0`
- Generation: **Nova 3** (`src/searchengine/nova3/`, Nova2 runner with
  Python 3 plugins): `nova2.py` v1.54, `nova2dl.py` v1.27, `novaprinter.py`
  v1.56, `helpers.py` v1.59, `socks.py` (PySocks 1.7.1).
- Python: `pyproject.toml` `requires-python = ">=3.13"` and `INSTALL`
  "Python >= 3.13.0 (optional, run-time only, used by the bundled search
  engine)". We require **CPython >= 3.13** and detect it at runtime.
- The five upstream files are vendored unmodified under `assets/nova3/`
  (copyright/licence headers preserved, BSD-3-Clause; PySocks BSD-3-Clause)
  and are written to `<data_dir>/search/nova3/` at startup. Plugin files live
  in `<data_dir>/search/nova3/engines/<engine>.py`, exactly as Nova expects.

## Runtime contract (from upstream source)

- Discovery: `engines/*.py`, filename stem = module name, `_`-prefixed files
  skipped; class name must equal the module name inside module
  `engines.<name>`; class exposes `name`, `url`, `supported_categories` and
  `search(query, category)`.
- `python3 -I -B nova2.py --capabilities` → XML `name`, `url`, `categories`
  per importable engine (invalid categories warn on stderr and are dropped).
- `python3 -I -B nova2.py <engine[,engine...]|all> <category> <keywords...>`
  → result lines on stdout, diagnostics on stderr, exit 0 only when every
  engine succeeded (1 when any raised, 2 on bad arguments).
- Categories: `all anime books games movies music pictures software tv`.
- `python3 -I -B nova2dl.py <engine> <download_param>` → runs the plugin's
  `download_torrent(param)` if defined, else `helpers.download_file(url)`
  which prints `<temp path> <url>`.
- Result record, `|`-separated, 8 fields:
  `link|name(percent-encoded)|size(bytes)|seeds|leech|engine_url|desc_link|pub_date`.
  `desc_link` may be empty; `pub_date` is `-1` when unknown; `size`, `seeds`
  and `leech` may be `-1`; the printer rejects `|` in unquoted fields.

## Design

- **One process per engine per search.** Upstream runs all engines in one
  process with a spawn pool; we invoke the same `nova2.py` with a single
  engine argument in parallel from Rust so each engine has its own timeout,
  cancellation, stdout/stderr attribution and error isolation. The Nova
  runner does the discovery, import and execution.
- **No shell.** `std::process::Command` with argument arrays only.
- **Isolation:** isolated Python (`-I -B`), working directory = a per-run
  temp directory, cleared environment (`PATH`, `HOME`, `TMPDIR`, `LANG`,
  `LC_ALL` only), own process group so timeout/cancel kills children too,
  `RLIMIT_AS` memory cap on Linux, stdout/stderr size caps. This is process
  isolation, **not** a security sandbox; documented in `docs/SEARCH_PLUGINS.md`.
- **Trust:** plugin code only runs after the user confirms an explicit trust
  warning at install time. Downloading from a URL never executes anything.
- **Results:** parsed in Rust (percent-decoding, Unicode, missing/invalid
  fields, duplicates by link keeping the highest seed count).
- **Handoff:** magnet → existing `AddTorrent` path; other URLs → `nova2dl.py`
  through the plugin's own download handler → validate the `.torrent`
  (size limit, bencode `info` dict) → existing `AddTorrent` path, so metadata
  resolution, video selection and streaming/playback are unchanged.

## State / persistence

- `search_plugins` table (migration v5): engine, name, site_url, categories,
  version, author, source_url, enabled, installed_at, last_error.
- `AppSettings.search_default_category`.
- New screens: `Screen::Search`, `Screen::SearchPlugins`.

## Out of scope

- Packaged/zipped plugin archives (qBittorrent allows them; we reject them
  explicitly rather than pretending to support them).
- Nova 2 (Python 2) plugins.
- Sandboxed execution (bubblewrap/Landlock/seccomp) — investigated and
  documented, not implemented.
