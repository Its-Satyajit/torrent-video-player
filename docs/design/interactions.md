# Interactions and keyboard shortcuts

This is the canonical list of keyboard shortcuts. Bindings live in
`src/app.rs` (`bind_keys`) and `src/ui/player/menus.rs` (the in-player `?`
sheet); the accessibility rules are in [accessibility.md](accessibility.md).

## Global

| Keys | Action | Scope |
|---|---|---|
| `Ctrl K` (secondary + K) | Open Discover and focus the search field | Anywhere |
| `Tab` / `Shift+Tab` | Move focus to the next / previous control | Anywhere |
| `Enter` | Confirm the add-video dialog (`ConfirmAddVideo`) | Dialog |
| `Enter` | Submit a Discover search | Discover search field |
| `Esc` | Close a dialog, menu or filter | Dialog / popover |
| `Ctrl+Shift+D` | Toggle the debug overlay (`ToggleDebugOverlay`) | Debug builds |
| `Ctrl+A` / `Ctrl+V` | Select all / paste in text inputs | Text inputs |
| `Backspace`, `Delete`, `←`, `→`, `Home`, `End`, `Shift+←/→` | Text editing | Text inputs |

## Player

| Keys | Action |
|---|---|
| `Space` | Play / pause |
| `←` / `→` | Seek back / forward 10 seconds |
| `↑` / `↓` | Volume up / down |
| `F` | Toggle fullscreen |
| `M` | Mute or unmute |
| `C` | Toggle subtitles |
| `N` / `P` | Next / previous episode |
| `S` | Stop playback |
| `?` | Show or hide the keyboard shortcuts sheet |
| `Tab` | Move focus between controls (`PlayerControl` context) |
| `Esc` | Close a menu or panel, then leave fullscreen |

## Pointer and focus behaviour

- Hover uses `SURFACE`; keyboard focus uses a visible focus ring; the active
  route uses accent text/icon plus a restrained selected pill and
  `aria_toggled` — exactly one destination is selected at a time (Torrent
  details keeps Downloads selected).
- The top-bar search action opens Discover with the query field focused (the
  same behaviour as `Ctrl K`), so it never competes with the Discover nav link
  for a selected state.
- Player controls auto-hide; revealing them with the pointer or focus does not
  move the video.

<!-- canonical shortcut table, verified against src/app.rs bind_keys -->
