# 01 — Verify GPUI-CE inspection and test capabilities

Status: resolved

## Acceptance criteria

- [x] Record exact GPUI-CE version and inspected APIs in the spec.
- [x] Confirm a11y forcing, tree/bounds/focus, a11y action, input dispatch,
      test simulation and screenshot support per platform.
- [x] Document the Linux live-screenshot gap and chosen X11 capture approach.

## Comments

Verified against installed `gpui-ce 0.3.0` / `gpui_ce_linux 0.3.0` source and
live debug build:

- `Application::with_accessibility_forced()` + `Window::set_a11y_forced(true)`
  build the real `accesskit::TreeUpdate`; `Window::a11y_tree()`,
  `a11y_node_bounds()`, `a11y_frame_number()` expose nodes/bounds/focus.
- `StatefulInteractiveElement` `role`, `aria_*` and `accessibility_id` populate
  AccessKit state; `Window::perform_a11y_action` triggers Click/Focus actions.
- `Window::dispatch_keystroke` / `dispatch_event` dispatch keyboard/pointer
  input; `TestApp`/`TestAppContext`/`VisualTestContext` simulation APIs work
  with `test-support` as a dev-dependency.
- Linux real windows have no `PlatformWindow::render_to_image`; tests can use
  `Window::render_to_image` on the test platform, while the live bridge uses
  X11 `XGetImage` through `x11rb` (verified 1100x760 PNG on X11/XWayland).
