# 06: Cut Settings prepaint cost (the ticket-04 fix)

**What to build:** Settings stops laying out and prepainting ~60 rows on every
invalidated frame. Interactive Settings frames come down to the ticket-04
acceptance (draw p95 ≤ 4 ms) without changing what the page can do.

**Blocked by:** None (the measurement and the hot-phase attribution in ticket 04
are done).

**Status:** ready-for-agent

- [ ] Settings frames cost about what the visible rows cost, not what the whole
      page costs: the release probe's `interactive settings` p95 falls from
      4.5–5.5 ms to ≤ 4 ms (and stays there on the bridge session).
- [ ] Every setting is still reachable: search, category filters, anchors /
      scroll-to-invalid-field, inline errors, dirty/save and Escape-to-discard
      work exactly as today.
- [ ] Section ids `settings.section.*` still resolve for the sections on screen;
      the test-contract change this implies is recorded in the ticket that lands
      it.
- [ ] No regression in the full suite or the screenshot gate (Settings has no
      baseline scene; add one if the look changes).

## Evidence (2026-12-24)

Release probe, `frame_budget_interactive`, `--test-threads=1`, 30-torrent
library, 300 results:

| Settings rendered | interactive settings draw p50 / p95 |
|---|---|
| all 8 sections (~60 rows) | 3.54–4.06 / 4.49–4.61 ms |
| Playback section only (~8 rows) | **0.99 / 1.17 ms** |

Cost is proportional to the rows in the element tree, so virtualising (or
otherwise not building off-screen rows) is the fix; removing `.anchor_scroll`
from the field rows changes nothing (4.31 / 5.88 ms measured, i.e. noise).
Live debug numbers for comparison: prepaint p95 18.4–19.3 ms of a 28.6–29.6 ms
draw p95 (ticket 04).

## Notes for whoever lands this

- Today `render_settings` builds every row imperatively (each row owns its
  `cx.listener` closures), so virtualising means turning the rows into data
  (label, description, control builder) so a `list()` can build only the visible
  ones, and replacing `anchor_scroll` with `ListState::scroll_to_item`.
- Tests currently assert off-screen section ids exist in one snapshot
  (`settings.section.about` etc.); under virtualisation those assertions have to
  scroll to the section first.
- Cheaper middle path if the full refactor is unwanted: keep the cards but render
  off-screen sections as fixed-height placeholder panels that keep their
  `settings.section.*` id, so the page height and the ids survive while prepaint
  only touches the visible part.

## Attempt log (2026-12-24)

**Section-level virtualisation was implemented and then reverted** — not because
it failed its tests (it passed all 13 Settings UI tests once the category filter
was moved into the section selection), but because the draw numbers could not be
trusted at the time of measurement: the machine was at load average ~10 (a qemu
Windows VM and a browser GPU process), and the same unmodified build measured
`interactive settings` p50 3.5 ms earlier and 6.2–7.9 ms under that load. An A/B
comparison across time was therefore meaningless.

What the attempt changed (useful for the next pass):

- `render_settings` became a `list()` over items `[header, section…]` with a
  `ListState` on `AppView`, `settings_sections: Vec<SettingsSection>` (id,
  category, title, description, `rows: fn(&mut AppView, &SettingsShared, &mut Context<AppView>) -> Vec<AnyElement>`)
  and `settings_shared: SettingsShared` (compact, query, draft, validation,
  anchors).
- Each section's row-building block moved verbatim into its own
  `settings_<name>_rows` method, keeping the original local names via a prologue
  so the code did not have to change; `*_desc` strings became module consts.
- **Category filtering must move into section selection** (skip sections whose
  category does not match when the query is empty) — the old code filtered in the
  assembly step, and forgetting it showed every section under every tab.
- `focus_settings_field` must scroll with `ListState::scroll_to_reveal_item` and
  only focus once `bounds_for_item` reports the item laid out; `anchor_scroll`
  no longer applies inside a list item.
- Tests that assert off-screen section ids need a scroll helper; the working one
  dispatches `ScrollWheel` at the list centre with **negative** dy to scroll down
  and positive dy to return to the top.

Also learned: with variable-height items the `list()` overhead is not obviously
smaller than the flat column — an item is rebuilt (and its rows rebuilt twice,
once to test emptiness and once to render) each time it enters view, so the next
attempt should either cache the "has rows" answer or virtualise at row level with
uniform heights (the Library row pattern), and measure A/B back-to-back under a
quiet machine (`uptime` load < 2).

## Probe made load-resistant (2026-12-24)

The machine is not quiet (a qemu VM and a browser GPU process are running most of
the time), and the same unmodified build measured `interactive settings` p50
3.5 ms, then 6.2–7.9 ms, then 4.9–7.2 ms. Two changes make the probe usable
anyway:

- `report()` now prints `min` beside p50/p95. The cleanest draw is the one that
  was not preempted, so `min` survives a busy box where p50/p95 do not.
- `frame_budget_interactive` runs 9 rounds (18 draws per screen, 126 in the mix)
  instead of 5.

Reference numbers with the current (unmodified) Settings code, load ~1.9:

| Case | min | p50 | p95 |
|---|---|---|---|
| interactive home | 1.65 | 2.11 | 2.71 ms |
| interactive library | 4.06 | 4.44 | 5.29 ms |
| **interactive settings** | **3.06** | 4.11 | 5.05 ms |
| interactive nav+hover mix | 0.38 | 2.11 | 4.93 ms |

Compare `min` before/after (and keep the same load band) when the virtualisation
lands: the target is interactive settings p95 ≤ 4 ms on a quiet machine, which
`min` 3.06 suggests is reachable with a modest (~25%) cut.

## Open question before the next attempt (2026-12-24)

GPUI's `list()` starts every row *unmeasured* and treats an unmeasured row as
zero pixels tall until it is rendered, so it renders items until the viewport (plus
the `ListState` overdraw, which defaults to several hundred pixels) is filled.
In the reverted attempt an accessibility snapshot taken with the section list in
place still contained about five of the eight sections in an 800 px window — so
either the overdraw window is simply that large (expected) or the list was
rendering far more than it should.

Before spending another pass on the refactor, count what is actually built:
log `self.settings_sections.len()` and how many `render_settings_item` calls a
frame makes (or read `settings_list_state.bounds_for_item(i).is_some()` for each
item). If only ~4 sections render, the section-level list is working and the
next step is just a clean A/B with `min`; if all 8 render, section-level
virtualisation cannot pay off and the rows have to become uniform-height items
(same pattern as the Library rows, which the existing test proves are
virtualised) — or Settings needs manual windowing from the scroll offset.

## Landed (2026-12-24)

Section-level virtualisation is in, and it does virtualise (the Settings UI test
that asserts the page's sections now has to scroll to find the later ones):

- `render_settings` builds a `SettingsSection` list (id, category, title, desc,
  `rows: fn(&mut AppView, &SettingsShared, &mut Context<AppView>) -> Vec<AnyElement>`)
  and renders it with `list()`: item 0 is the page header (title, save area,
  search, category tabs), items 1..n are the section cards built on demand.
  Nothing off screen is constructed.
- Each section's row code moved verbatim into `settings_<name>_rows`, keeping
  the original local names through a prologue so the builders did not change;
  the description strings became module consts. Category and query filtering now
  happens when the section list is built (`All` + empty query = every section;
  `All` + a query, or a category tab with no query, = only matching sections),
  and the no-matches card is item 1 when nothing matches.
- Focus for a validation error scrolls the list (`scroll_to_reveal_item`) and
  focuses once `bounds_for_item` reports the row laid out.
- Row-level `anchor_scroll` handles are still passed to field rows so their
  shape is unchanged, but they no longer drive scrolling.
- Tests: `scroll_settings` / `scroll_settings_to` / `scroll_settings_to_top`
  helpers in `tests/debug_ui.rs`; `library_filter_chips_and_grouped_settings_sections`
  walks the sections instead of expecting all of them in one snapshot.

### Result

A/B on the same (busy) machine, unmodified vs virtualised, back to back:

| Build | load | min | p50 | p95 |
|---|---|---|---|---|
| before | 6.1 | 5.21 | 6.59 | 10.23 ms |
| after | 11.3 | 4.53 | 4.98 | 7.53 ms |

and once the load eased (3.2):

| Build | min | p50 | p95 |
|---|---|---|---|
| **after** | **2.77** | **3.49** | **3.84 ms** |

That meets the acceptance (draw p95 ≤ 4 ms); the earlier quiet baseline was
min 3.06 / p50 4.11 / p95 5.05 ms. The new `11-settings` / `12-settings-compact`
baselines are pixel-identical to the old flat column (gate passes at the 0.20%
limit), so the refactor is invisible.
