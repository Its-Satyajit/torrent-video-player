# qBittorrent search plugins

Torrent Video Player runs **qBittorrent Nova 3 search plugins**: the same
`.py` engines qBittorrent uses, discovered, imported and executed by the
upstream Nova runner rather than a re-implementation.

## Compatibility reference (pinned)

| Item | Value |
|---|---|
| Upstream | <https://github.com/qbittorrent/qBittorrent> |
| Tag | `release-5.3.1` |
| Commit | `f3cfbccd42dc07e7aa174b525f6d6dfd2d0595a0` |
| Runtime generation | Nova 3 (`src/searchengine/nova3/`) |
| `nova2.py` | 1.54 — engine discovery, `--capabilities`, search runner |
| `nova2dl.py` | 1.27 — torrent download handler runner |
| `novaprinter.py` | 1.56 — `prettyPrinter()`, result record, size conversion |
| `helpers.py` | 1.59 — `retrieve_url`, `download_file`, SOCKS proxy switch |
| `socks.py` | PySocks 1.7.1 (bundled upstream) |
| Python | **CPython 3.13 or newer** (upstream `pyproject.toml` `requires-python = ">=3.13"`; upstream `INSTALL` lists "Python >= 3.13.0, optional, used by the bundled search engine") |

The five upstream files plus the empty package marker live unmodified in
`assets/nova3/` with their BSD-3-Clause headers intact; provenance is recorded
in `assets/nova3/UPSTREAM.md`. Not supported: Nova 2 / Python 2 plugins and
packaged plugin archives (`.zip`, `.tar.gz`) — archives are rejected with an
explanation instead of being silently accepted.

## How it works

1. **Runtime**: at startup the vendored files are written to
   `<data_dir>/search/nova3/` (unchanged files are not rewritten) and plugins
   are installed as `<data_dir>/search/nova3/engines/<engine>.py` — the
   layout Nova discovers (`engines/*.py`, file stem = module name = class
   name).
2. **Python detection**: `TVP_PYTHON`, then `python3`, `python3.14`,
   `python3.13`. Anything older than 3.13 fails with an actionable message.
3. **Discovery / capabilities**: `python3 -I -B nova2.py --capabilities --names`
   and `--capabilities` give the importable engines and their `name`, `url`
   and `supported_categories`. A plugin that Nova cannot import is rejected at
   install time; the import traceback (which Nova's `import_engine()` swallows)
   is captured with a follow-up Python call and shown to the user.
4. **Search**: one `python3 -I -B nova2.py <engine> <category> <query>` process
   per engine, all in parallel from Rust. Nova still does the discovery,
   import and `engine.search()` call; running one engine per process gives
   each plugin its own timeout, cancellation, stdout/stderr attribution and
   error isolation. Queries are passed as separate arguments (never a shell
   string) and encoded by Nova exactly as upstream does
   (`urllib.parse.quote(" ".join(argv[3:]))`).
5. **Categories**: the nine Nova categories (`all anime books games movies
   music pictures software tv`); engines are only asked for categories they
   declare, using the `supported_categories` map from Nova's capabilities XML.
6. **Result format**: `link|name(percent-encoded)|size|seeds|leech|engine_url|desc_link|pub_date`
   parsed in Rust: percent-decoded names (Unicode included), `|` inside a
   title (percent-encoded by `prettyPrinter`) round-trips, `-1`/missing
   size/seeds/leech stay unknown, an empty `desc_link` is absent, invalid
   timestamps become absent, malformed lines are counted and skipped, and
   duplicate links collapse to the entry with the most seeds. Results are
   sorted by seeds.
   **Pagination**: Nova has no pagination argument; plugins that fetch several
   pages themselves simply print more records, all of which appear in the
   result list. The UI adds no paging controls of its own.
7. **Torrent handoff**: a `magnet:` result goes straight to the existing
   torrent engine. Any other link is fetched through
   `python3 -I -B nova2dl.py <engine> <link>`, which calls the plugin's own
   `download_torrent()` when it defines one and otherwise Nova's
   `helpers.download_file()`. The printed `<path> <url>` is read, the file is
   checked (size cap, bencode `info` dictionary) and only then handed to the
   engine, which resolves metadata, picks the main video and starts the
   existing streaming/playback pipeline. Cookies and custom request logic in
   `download_torrent()` are honoured because the plugin performs the request.
   **Play / Stream** plays the main video as soon as it resolves; **Add to
   Library** ingests it without starting playback.

## Trust and security

Search plugins are **third-party Python code and must be treated as
untrusted**.

What the app does:

- **Explicit consent before anything runs.** Installing from a URL or a file
  opens a trust dialog; the file is only copied and imported *after* you
  confirm. Fetching a plugin URL executes nothing.
- **Per-plugin enable/disable** and one-click removal.
- **Isolated worker process** per run: `python -I -B` (isolated mode, no
  `.pyc`, no user site, no `PYTHON*` environment), argument arrays only (no
  shell), private per-run working directory, own process group so timeouts and
  cancels kill `multiprocessing` children too, `RLIMIT_AS` memory cap
  (2 GiB virtual address space, Linux), `MALLOC_ARENA_MAX=2` to stop glibc
  reserving a large arena per plugin thread, stdout/stderr caps (4 MiB / 1 MiB), 45 s search timeout
  (20 s for capability/import checks, 60 s for a torrent download).
- **Scrubbed environment**: only `PATH`, `HOME`, `TMPDIR`, `LANG`, `LC_ALL`,
  `XDG_DATA_HOME`, `XDG_CACHE_HOME` are set. `HOME` is a plugin home owned by
  the app (`<data_dir>/search/plugin-home`, with `.local/share` and `.cache`),
  so plugins that cache under `~/` work without touching your real home
  directory. Application paths, tokens and proxy credentials are not passed
  in. (`helpers.enable_socks_proxy` reads `qbt_socks_proxy`, which is not set
  here, so SOCKS proxying is off unless you set it yourself.)
- **Safe error reporting**: stdout is protocol data (result records), stderr
  is diagnostics; only the exception summary of a traceback reaches the UI,
  and errors stay per engine.

What it does **not** do — do not read the above as a sandbox:

- A subprocess is **not** a security boundary. A plugin runs as your user: it
  can read any file you can read, make arbitrary network requests, write to
  files your user can write, and consume CPU/disk within the limits above.
  The process isolation limits blast radius and prevents UI blocking; it does
  not confine a malicious plugin.
- OS-level isolation is **not implemented** on any platform. Options
  investigated:

  | Platform | Mechanism | Status |
  |---|---|---|
  | Linux | bubblewrap (`bwrap`: mount/PID/net namespace), Landlock LSM, seccomp-bpf | Not implemented. A `bwrap` wrapper around the Python process is the most practical hardening step; Landlock would need a small Rust dependency and only restricts filesystem access |
  | macOS | `sandbox-exec` profiles (deprecated but functional), App Sandbox | Not implemented |
  | Windows | AppContainer/LowBox, Job Objects for stricter limits | Not implemented |

  Until such a layer exists, the only real protection is installing plugins
  you trust.

## Testing

`tests/search_plugins.rs` covers the Nova contract with real plugins run
through the vendored runtime: minimal plugin, multi-category plugin, magnet
result, direct torrent URL, custom `download_torrent()`, missing optional
metadata, Unicode names, `|` in a title, a raising plugin (isolated per
engine), unsupported import (rejected at install), timeout, cancellation,
malformed file, packaged archive rejection, install from URL, enable/disable,
removal and duplicate collapsing. `tests/search_handoff.rs` covers the
coordinator path: magnet result → torrent engine → playback, and Add to
Library without autoplay.

### Community plugins tested (2026-12-18)

Downloaded from the [unofficial plugin list](https://github.com/qbittorrent/search-plugins/wiki/Unofficial-search-plugins)
and run through the shipped runtime on Python 3.14.10:

| Plugin | Install / discovery | Search | Notes |
|---|---|---|---|
| `academictorrents.py` (AcademicTorrents, v1.4, LightDestory) | Installs, `name`, `version`, `url` reported | **Works**: 3 results for "ubuntu", 543 for "one piece" (size/seeds/leech/desc/date parsed) | Non-magnet results fetched through `nova2dl.py` → `helpers.download_file()`, resolved by the torrent engine (4 files) |
| `site_97d.py` (97D, v1.0) | Installs; categories `anime books games pictures` | **Works**: 5 results for "agent", 17 for "test", ~1.3 s, no error | Adult site: results are classified Adult and hidden in Discover unless **Show adult content** is enabled; queries with no site matches (e.g. "ubuntu") legitimately return 0 |
| `aio_free.py` (AiO-Free, v1.0.0, Alexey Efimov) | Installs; `name`, `version`, `author`; no categories declared (serves all) | **Works**: 303 results for "ubuntu", 555 for "agent", ~20 s, no error | Fans out over ~67 trackers in threads; fixed by raising the plugin virtual-address cap to 2 GiB with `MALLOC_ARENA_MAX=2`. Its reserved all-zero-BTIH notice rows are skipped (not torrents) |
| `solidtorrents.py` (Solid Torrents, v1.0) | Installs, `version`, `url` | 0 results, no error, ~0.6 s | Site appears to answer without usable results from here |
| `mikanani.py` (mikanani, v1.2) | Installs, `version`, `url` | One query returned 0 results; another hit the 25 s timeout | Slow/unreachable site from this network; timeout reported per engine |
| `animetosho.py` (Anime Tosho, v1.00) | Installs; category `anime` | Fails: `json.decoder.JSONDecodeError` | The plugin fetches `https://feed.animetosho.org/json`, a host that no longer resolves; site/plugin-side |
| `onlinefix.py` (Online-Fix, v1.0) | Installs, `version`, `url` | Fails: `json.decoder.JSONDecodeError` | `hydralinks.cloud` returns a non-JSON (challenge) response; site-side |

All seven were discovered and identified by Nova's own import and capabilities
code; failures were attributed per engine with no crash and no blocked UI.
AcademicTorrents, 97D and AiO-Free were observed returning real results end to
end from this environment (97D content is adult and hidden by default). Other
plugins on the list were not tested and are not claimed as compatible.

## Using it

- **Discover** (top navigation): type a query, pick a category chip, optionally limit
  the source, then **Search**. Results show the title, source badge, size,
  seeds/leechers, date (when the plugin provides one), whether the link is a
  magnet or goes through the plugin's download handler, and **Play / Stream**,
  **Add to Library**, and **Description** (opens the default browser).
  **Manage plugins** opens the plugin screen.
- **Search plugins** screen: runtime status (`Python 3.x.y`), the
  third-party-code warning, **Install from URL…**, **Install .py file…**,
  and the installed list with name, engine id, version, author, site URL,
  source URL, categories, status (`Ready` / `Load error` + message), enable /
  disable and remove.
- **Settings → Search**: default category for the Search screen and a shortcut
  to plugin management.
- To install from the command line you can also drop a plugin file into
  `<data_dir>/search/nova3/engines/` and press **Check plugins**.
