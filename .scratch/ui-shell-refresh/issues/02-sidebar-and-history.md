# 02 — Sidebar navigation and dedicated History screen

Status: resolved

## Goal

Replace the top tab toolbar with the permanent sidebar and separate playback
history from the Library screen.

## Implementation

- Add `Screen::History` to application state and route it in `AppView::render`.
- Render a sidebar component with brand block, icon+label navigation for Home,
  Library, Downloads, History, and Settings, selected state, hover states, and
  pointer cursor.
- Keep the sidebar hidden only while the Player is fullscreen.
- Add `src/ui/history.rs` rendering history entries with title, position,
  duration, last-played date in mono type, progress bar, and Continue action.
- Remove the duplicate "Continue watching" card from `library.rs`.
- Apply theme tokens to `app.rs`, `widgets.rs`, and existing screens, and set
  the root font family to Inter with mono for technical numeric lines.

## Acceptance criteria

- Sidebar navigation reaches Home, Library, Downloads, History and Settings.
- History Continue action invokes the existing `continue_history` flow.
- Library no longer renders the playback-history list.
- Existing tests pass unchanged.

## Tests

- Full `cargo test`; live X11 UI verification in ticket 03.

## Comments

Added `Screen::History`, `src/ui/shell.rs` sidebar (Home, Library, Downloads,
History, Settings with embedded Lucide icons), and `src/ui/history.rs`.
Removed the duplicate Continue watching card from Library; applied tokens
across UI screens and mono type to technical numeric lines. Sidebar hides only
for the fullscreen Player. Full automated suite passes.
