# 04 — Bulk install plugins from multiple URLs

Status: resolved

## Acceptance criteria

- [x] Plugin URL field accepts comma- or newline-separated lists; pasted line
      breaks become comma separators (trailing/duplicate separators cleaned).
- [x] One trust confirmation dialog lists all URLs (plural title/label) and
      confirms the whole list.
- [x] Coordinator installs each URL independently in one background thread,
      preserving the single-URL behaviour and reporting partial failures.
- [x] `parse_plugin_urls` trims blanks and removes duplicates.
- [x] Tests cover parser, newline paste conversion, plural trust dialog and
      coordinator success/partial-failure bulk installs.
- [x] Docs and component descriptions updated.

## Comments

Implemented `parse_plugin_urls`, `PluginInstallTarget::Urls`, bulk trust dialog
copy, `Command::SearchInstallPluginsFromUrls`, `spawn_plugins_install`,
`TextInput::with_newline_separator` and the updated Plugins install panel.

Follow-up: bulk installs now also dedupe URLs in the coordinator (for direct
command callers), compare trimmed URLs against installed plugins' saved
`source_url`, and skip already-installed URLs with an "already installed"
result instead of re-fetching/reinstalling. Covered by the coordinator bulk
install test.
