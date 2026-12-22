# Discover concise list redesign and scalable filters

Redesign the Discover page after real use with many sources: results should be
scannable as a concise list, status/help text should not stack into several
tall rows, the default minimum seeders should be 10+, and the torrent-source
filter must work with 90+ plugins.

## Problems

- Result cards (16:9 poster card with multiple stacked metadata rows and
  full-width buttons) take a lot of vertical space, so only a few results fit
  on screen.
- Three separate full-width lines appear before results: the failed-sources
  sentence (often wraps), the long summary with every clause, and the
  `Play now ... · Add to library ...` hint. Together they consume a large part
  of the viewport.
- The minimum-seeder filter defaults to `Any`, so low-seed results appear by
  default; 10+ is the useful default for video searches.
- The advanced filter drawer lists every enabled source as a chip; with 90+
  plugins this becomes a huge wall of chips that is hard to scan or use.
- A result set smaller than the 8-column grid leaves most of the page blank.

## Design

### Concise result list

- Replace result cards with compact single-row list items (~70 px tall):
  - small 16:9 thumbnail (96×54; 64×40 on compact widths) with poster or
    monogram fallback;
  - title line with resolution, state, and duplicate badges inline;
  - one metadata line with year/category/size, source (globe + provider),
    Seeders/Leechers, and `Check contents` when deferred;
  - compact right-aligned actions: icon buttons for details/source page and
    small `Play now` / `Add to library` buttons.
- Keep stable debug/accessibility ids (`search.result.N`, `.play`, `.library`,
  `.details`, `.desc`, `.state`, `.source`, `.seeders`, `.leechers`,
  `.duplicate`, `.check`, `search.results_grid`, `search.skeleton_grid`).
- The virtualized list renders one row per visible result and still pages via
  `Show more results`/infinite scroll. Skeleton loading uses compact rows too.

### Compact status strip

- Replace the three stacked status/hint lines with one compact row above the
  results:
  - summary text (`search.inspect_progress`) with shortened clauses, e.g.
    `44 video torrents found · 31 unavailable · 240 adult hidden · 3,807 not checked`
    (thousands separators, single line truncated with full tooltip);
  - failed-sources status chip (`search.sources_failed`) showing
    `N sources didn't respond` with the source names and app-log note in its
    tooltip/accessible label instead of a wrapping sentence;
  - the `Play now ... · Add to library ...` help (`search.results_hint`) as a
    small info icon with the full text as its tooltip/accessible label.
- Whole-search errors and the transient handoff line remain as-is.

### Default minimum seeders

- Add `DEFAULT_MIN_SEEDERS = 10`; `SearchState::default()` uses it and filter
  reset returns to 10+.
- The Filters badge counts only differ-from-default filters (so 10+ is not
  flagged as active); all presets including `Any` remain available.

### Scalable source filter

- Keep the `All enabled` chip.
- When more than 8 enabled plugins exist, show a search field
  (`search.source_filter_input`, placeholder `Find a source...`) and a count
  (`N of M sources` / `M sources`), and render matching source chips inside a
  bounded scrollable area (`max_h ~132px`, `search.engine.list`) instead of an
  unbounded chip wall.
- Search matches plugin display name and engine id, case-insensitively, with
  every whitespace-separated term required.
- With 8 or fewer plugins the existing chip row remains without extra chrome.
- Reset filters also clears the source search text.

## Files

- `src/ui/discover_card.rs` — compact list row + skeleton row.
- `src/ui/search.rs` — list rendering, status strip, summary formatting,
  source filter search/scroll, default seeder reset.
- `src/core/state.rs` — `DEFAULT_MIN_SEEDERS`, default state.
- `src/app.rs` — `discover_source_filter` input entity/subscription.
- `src/ui/component_registry.rs` — new ids/descriptions.
- `tests/debug_ui.rs` — list/status/default-seeder/source-filter tests.
- `docs/UI_DESIGN.md`, `docs/UX_FIRST_TIME_AUDIT.md`, screenshot baselines.

## Acceptance criteria

1. Discover results render as concise single-line items in a virtualized list;
   all actions and ids stay accessible and fit at 600 px.
2. Failed sources, summary, and hint occupy one compact status row, with the
   long text available via tooltip/accessible label.
3. Minimum seeders defaults to 10+; Reset restores 10+; Any remains selectable.
4. 90+ enabled plugins use the searchable, bounded source picker without
   breaking single-plugin behavior.
5. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
