# Player discoverability: shortcut hints, shortcuts overlay and labelled stats (F26)

Implementation spec for finding F26 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md). This is P2
item 15 of the audit's prioritized improvement plan.

## Problems

- **F26** — Player chrome is icon-only with similar subtitle/audio icons,
  `1x` speed and sliders settings; keyboard shortcuts (Space, ←/→, ↑/↓, f, s,
  m, c, n, p) are never listed in the UI or tooltips; the network stats pill
  shows unlabelled `0/0` and `0 B/s`.

## Design

### Shortcut hints in tooltips and menus

- Add a control → shortcut mapping used by player tooltips:
  - Play/Pause `Space`
  - Seek bar / ±10s `←` / `→`
  - Volume `↑` / `↓`
  - Mute `M`
  - Subtitles `C`
  - Fullscreen `F`
  - Next / previous episode `N` / `P`
  - Keyboard shortcuts `?`
- Icon/text/play button tooltips read `<label> (<keys>)` (aria labels stay
  the plain action name so screen-reader names and existing contracts hold).
- More menu adds `Keyboard shortcuts` with trailing `?`; `Stop playback`
  shows trailing `S`.

### `?` shortcuts overlay

- New registered `player.shortcuts` icon button (Keyboard icon, tooltip
  "Keyboard shortcuts (?)") in the top overlay next to More.
- `PlayerMenu::Shortcuts` renders a `Keyboard shortcuts` menu with labelled
  rows (`player.shortcut.<key>`), role Label, listing:
  - `Space` — Play or pause
  - `← / →` — Seek back / forward 10 seconds
  - `↑ / ↓` — Volume up / down
  - `F` — Toggle fullscreen
  - `Esc` — Close menu or panel, then leave fullscreen
  - `M` — Mute or unmute
  - `C` — Toggle subtitles
  - `N / P` — Next / previous episode
  - `S` — Stop playback
  - `?` — Show or hide this list
  - `Tab` — Move focus between controls
  plus a focusable `Close` item (`player.shortcuts.close`) that closes the
  panel.
- New `ToggleShortcuts` app action bound to `?` (and `shift-/`) in the Player
  key context toggles the same panel; opening it records activity and uses
  the standard menu open/close/focus behaviour. `CloseDialog`/Escape and
  `player.menu_backdrop` close it like other menus.

### Labelled network stats

- `player.torrent_network` renders visible words instead of bare numbers:
  `Peers <live>/<known>`, `Down <rate>`, `Up <rate>` (keeping the existing
  icons and `aria_label` contract).

## Files

- `src/app.rs` — `ToggleShortcuts` action and bindings.
- `src/ui/player/mod.rs` — `PlayerMenu::Shortcuts`, `PlayerAction::CloseMenu`,
  trigger/tab/first-focus mappings and action handling.
- `src/ui/player/controls.rs` — shortcut hint mapping, tooltip hints on
  buttons/sliders.
- `src/ui/player/chrome.rs` — `player.shortcuts` button, labelled network pill.
- `src/ui/player/menus.rs` — Shortcuts menu rows + Close item, More menu
  shortcut entries/trailing hints.
- `src/ui/component_registry.rs` — register new ids.
- `tests/debug_ui.rs` — open via button, `?` key and More menu; assert rows and
  labels; assert network pill labels.
- `docs/UI_DESIGN.md`, audit implementation status.

## Acceptance criteria

1. `player.shortcuts` exists in the top overlay; clicking it opens the
   Keyboard shortcuts menu; clicking again or Escape/backdrop/Close closes it.
2. Pressing `?` while the player is focused opens/toggles the same menu.
3. More menu includes `Keyboard shortcuts` (trailing `?`) and
   `Stop playback` shows `S`; shortcut rows expose `Space: Play or pause`,
   seek, volume, fullscreen, mute, subtitles, episode, stop, shortcuts and Tab
   entries.
4. Tooltips for play/pause, ±10s, mute, subtitles, fullscreen, shortcuts and
   volume include their shortcut keys (unit-tested mapping, no aria-label
   change).
5. `player.torrent_network` visible text says `Peers`, `Down` and `Up`; its
   aria label still describes connections/download/upload.
6. Existing player controls, focus order, menus, `f`/`m`/`c`/`n`/`p`/arrows
   and episode tests pass; desktop and compact layouts stay unclipped.
7. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
