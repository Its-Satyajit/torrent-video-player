# 01: Show what a valid plugin install input looks like

**What to build:** a first-time user who lands on Discover's "No sources
connected" empty state, or on the Plugins setup panel, sees one concrete example
of a valid install input — the direct link to a `.py` plugin file or the file
itself — and a one-sentence explanation of what the plugin does at runtime. The
example is plain monospace text on the reserved `example.org` domain, never a
link, and no plugin source is bundled, recommended or linked.

**Blocked by:** None (can start immediately).

**Status:** done (2026-12-24)

- [x] Discover's plugin empty state shows the example line (`search.empty_plugins.example`)
      inside the panel, above the Install button.
- [x] The empty-state body states what a plugin is and what it does in two short
      sentences, replacing the long paragraph.
- [x] The Plugins setup panel shows the same example from one shared helper
      (`plugins.setup_example`), so the wording cannot drift.
- [x] The example is text only: no anchor, no real source domain, and it is never
      submitted or copied into the install field.
- [x] UI test: with no plugins installed, Discover shows the empty state and the
      example naming `example.org`, and the Plugins page shows the same example.
- [x] Screenshot baselines unchanged.

## Comments

Implemented through one shared builder, `ui::search::plugin_install_example`, used
by Discover's "No sources connected" empty state
(`search.empty_plugins.example`) and by the Plugins setup panel
(`plugins.setup_example.example`). Discover's empty-state body lost its long
paragraph and now states only what a plugin is and what it does;
`discover_empty_state` gained an optional hint slot so the example sits inside
the panel above the Install button.

Verified with `debug_ui::discover_and_plugins_stay_plugin_free_and_explain_where_plugins_come_from`
(`assert_plugin_example` checks the `.py` + `example.org` shape at desktop and
600 px, and rejects `github`, `wiki`, `http://` and `qbittorrent` in the copy).
Rendered scenes reviewed offscreen at 1280x800 and 600x1200: the example sits
centred under its caption with the Install button below it; on the Plugins page
it sits under the three steps.

Full gate green: 427 tests, `cargo fmt --check`, `cargo clippy --tests` 0
warnings, screenshot baselines unchanged (the Discover scenes install a fixture
plugin, so they show results, not the empty state).
