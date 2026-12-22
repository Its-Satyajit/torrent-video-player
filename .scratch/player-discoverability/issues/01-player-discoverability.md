# Player discoverability: shortcut hints, shortcuts overlay and labelled stats (F26)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` finding F26.
Spec: `../spec.md`.

## Scope

- Shortcut hints in player tooltips and More menu trailing labels.
- `?` Keyboard shortcuts button/overlay bound to the `?` key, listing all
  player shortcuts, with a Close item.
- Visible `Peers` / `Down` / `Up` labels on the network stats pill.
- Registry, tests, docs and screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–7.

## Comments

Implemented (2026-12-22):
- `src/app.rs`: `ToggleShortcuts` action bound to `?` and `shift-/` in the
  Player context, toggling the shortcuts sheet.
- `src/ui/player/mod.rs`: `PlayerMenu::Shortcuts` (trigger/tab/first-focus) and
  `PlayerAction::CloseMenu`.
- `src/ui/player/controls.rs`: `shortcut_hint`/`tooltip_with_shortcut` mapping
  used by icon/text/play buttons and seek/volume sliders; unit test.
- `src/ui/player/chrome.rs`: top-overlay `player.shortcuts` Keyboard button;
  network pill shows `Peers x/y`, `Down <rate>`, `Up <rate>`; helper unit test.
- `src/ui/player/menus.rs`: Keyboard shortcuts sheet rows (`player.shortcut.*`)
  plus `Close` item; More menu `Keyboard shortcuts` item and `S` trailing hint;
  sheet anchored top-right like More.
- `src/ui/component_registry.rs`: new player ids and dynamic shortcut row.
- Tests (`tests/debug_ui.rs`): button/key/More discoverability, every shortcut
  row label, close and toggle via `?`.
- Docs updated (`UI_DESIGN.md`, audit status). Screenshot baselines re-seeded
  for changed player chrome; all baselines match.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
