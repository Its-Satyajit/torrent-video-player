# Accessibility

Keyboard accessibility uses the actual GPUI-CE focus APIs, and every rule here
is verified through the debug tree (see [interactions.md](interactions.md) for
the key bindings and `docs/DEBUG_BRIDGE.md` for the inspection tooling).

- Interactive elements are focusable tab stops (`.focusable().tab_stop(true)`
  or explicit `.track_focus` for composite controls) with `.focus_visible`
  focus rings.
- Tab / Shift+Tab are bound application-wide to `Window::focus_next` /
  `focus_prev`; the player keeps its reveal-on-focus handling.
- Enter / Space activate focused `.on_click` controls through GPUI-CE's built-in
  keyboard click synthesis; text inputs keep their editing/IME key handling.
- Sliders and player menus handle arrows; Escape closes dialogs, menus and
  filters before leaving fullscreen; there are no keyboard traps.
- Roles, labels, `aria_selected` / `aria_toggled` / `aria_expanded` and numeric
  slider values are set on every control and verified through the debug tree.
- First-run accessibility expectations are described in
  [`../../README.md`](../../README.md) once the first-run guide lands; the
  screenshot and accessibility test recipes are in `docs/DEBUG_BRIDGE.md`.

<!-- migrated from docs/UI_DESIGN.md "Shared components and accessibility" -->
