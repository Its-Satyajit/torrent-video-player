# Vendored qBittorrent Nova 3 search runtime

These files are copied from upstream qBittorrent (with one documented
backwards-compatibility alias in `helpers.py`):

- Repository: https://github.com/qbittorrent/qBittorrent
- Tag: `release-5.3.1`
- Commit: `f3cfbccd42dc07e7aa174b525f6d6dfd2d0595a0`
- Path upstream: `src/searchengine/nova3/`

| File | Upstream version |
|---|---|
| `nova2.py` | 1.54 (runner: capabilities, search) |
| `nova2dl.py` | 1.27 (torrent download handler) |
| `novaprinter.py` | 1.56 (result record format, size conversion) |
| `helpers.py` | 1.59 (`retrieve_url`, `download_file`, SOCKS proxy; adds `headers = _headers` compatibility alias) |
| `socks.py` | PySocks 1.7.1 (bundled by upstream) |
| `__init__.py` | empty package marker |

## Licence

`nova2.py`, `nova2dl.py`, `novaprinter.py` and `helpers.py` are BSD-3-Clause,
© the qBittorrent authors and contributors (notices are preserved verbatim at
the top of each file). `socks.py` is PySocks 1.7.1, BSD-3-Clause, © 2006
Dan-Haim (notice preserved verbatim).

## Local compatibility adjustment

`helpers.py` keeps the upstream 1.59 body and adds `headers = _headers` after
the private dict is created. Upstream 1.59 renamed the old public `headers`
dict to `_headers`, but many community plugins still import `headers` for
`urllib.request.Request(..., headers=headers)`; the alias keeps those plugins
loadable without changing upstream request behaviour.

## Upstream requirement

`src/searchengine/nova3/pyproject.toml` declares `requires-python = ">=3.13"`,
and `INSTALL` lists "Python >= 3.13.0 (optional, run-time only, used by the
bundled search engine)". This application requires CPython 3.13 or newer for
plugin execution.

## How the files are used

At startup the application writes these files to
`<data_dir>/search/nova3/` and installs plugins as
`<data_dir>/search/nova3/engines/<engine>.py`. Searches run
`python3 -I -B nova2.py <engine> <category> <query>` and torrent downloads run
`python3 -I -B nova2dl.py <engine> <download_parameter>`, one process per
plugin, so Nova's own discovery, import and execution code is what runs.
