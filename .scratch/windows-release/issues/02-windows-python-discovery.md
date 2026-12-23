# 02 — Windows search-plugin Python discovery and isolation

Status: implemented, tests not run (2026-12-23)

`detect_python` only tried `python3`, `python3.14`, `python3.13` (no `python`
or `py` launcher) and returned the bare name it probed. `base_command` clears
the environment and sets `PATH` to `System32` on Windows; Rust resolves a bare
program name against the child `PATH` on Windows, so `python`/`python3` stops
resolving even when detection succeeded. Windows CPython also ignores
`HOME`/`XDG_*` for `os.path.expanduser`, so plugins would not use the sandboxed
plugin home.

Work:

- [x] Candidate list: `TVP_PYTHON`, then on Windows `python`, `python3`,
      `python3.14`, `python3.13`, `py`; on Unix keep `python3`, `python3.14`,
      `python3.13`.
- [x] `resolve_program`/`find_in_dirs` resolve each candidate against the
      current `PATH` (and `PATHEXT` on Windows) to an absolute path before
      probing; `PythonRuntime.path` is the absolute path. Unit test
      `python_is_resolved_to_an_absolute_path` covers the helper.
- [x] `base_command` on Windows also sets `USERPROFILE`, `APPDATA`,
      `LOCALAPPDATA` under the plugin workspace home; the scrubbed-environment
      test's allow-list was extended to match.
- [ ] Full `search_plugins` suite on Windows with a real Python 3.13: not run
      here — the debug/test build ran out of memory on the 8 GB machine while
      compiling `gpui-ce` (test-support). A standalone CPython 3.13.18 was
      fetched during the attempt and `python --version` succeeded, then the
      tools dir was deleted to free disk; rerun `cargo test --locked` on a
      16 GB machine or via the `checks-windows` CI job.
