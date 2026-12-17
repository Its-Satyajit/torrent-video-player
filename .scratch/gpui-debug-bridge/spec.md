# GPUI Debug Bridge and AI-Assisted UI Inspection

## Goal

Give a developer or AI agent a structured, local, development-only way to
inspect the running GPUI application (UI tree, state, logs/errors, screenshot)
and perform supported UI interactions (click, type, key press), then verify the
effect through a fresh snapshot. Add a visual debug overlay and automated GPUI
interaction tests on top of the same primitives.

## User journey

1. Developer launches a debug build (`cargo run`).
2. The app opens a user-only local Unix socket and forces GPUI's accessibility
   tree so UI nodes are inspectable without a screen reader.
3. An agent connects, calls `get_ui_tree` / `get_ui_state` / `get_logs` to learn
   the current screen and stable component IDs.
4. Agent calls `click` / `type_text` / `press_key` using stable IDs and verifies
   the result with another `get_ui_state` or `get_ui_tree`.
5. Developer presses `Ctrl+Shift+D` to toggle a non-interactive overlay showing
   component bounds, IDs, labels, focus, layout dimensions and overflow.
6. Automated GPUI tests exercise navigation, forms, toggles, shortcuts, focus,
   download transitions and player controls with real GPUI test APIs.

## Scope

- Stable hierarchical IDs and a component metadata registry.
- Accessibility metadata (`role`, `aria_label`, `aria_value`, state/actions)
  on important controls; structured snapshot built from GPUI's real
  `accesskit::TreeUpdate`, bounds and focus.
- Read-only application state snapshots with secret redaction.
- Structured per-boot logs with timestamp, severity, component and correlation
  ID, plus current error retrieval.
- Development-only local debug bridge over Unix domain sockets with JSON Lines
  protocol and strict command validation. Compile-gated out of release builds.
- Window screenshot capture (X11/XWayland via X11 image capture; Wayland-native
  capture is reported unsupported).
- Visual overlay toggled with `Ctrl+Shift+D`, pointer-transparent and hidden
  from the accessibility tree.
- Automated GPUI tests using `TestApp` / `TestAppContext` and related real APIs.
- Documentation for architecture, protocol, commands, ID conventions, debug
  launch, AI agent connection, UI tests and known limitations.

## Architecture

```text
AI agent / developer
        | JSON Lines over Unix socket
        v
debug bridge I/O thread (std::thread, UnixListener)
        | validated request + response channel
        v
GPUI foreground task (spawn_in, single UI thread)
        |-- GPUI accessibility tree / bounds / focus
        |-- AppCoordinator read-only state snapshot
        |-- GPUI input/action dispatch
        |-- X11 screenshot capture (x11rb + image PNG)
        |-- logging::read_entries()
        v
response JSON line
```

GPUI-CE 0.3.0 capabilities verified in the vendored crate source:

- `Application::with_accessibility_forced()` / `Window::set_a11y_forced(true)`
  build the real accessibility tree every frame for automation.
- `StatefulInteractiveElement::role`, `aria_label`, `aria_value`,
  `aria_disabled`, `aria_selected`, `aria_toggled`, `accessibility_id`
  populate AccessKit nodes.
- `Window::a11y_tree()`, `Window::a11y_node_bounds()`, `Window::a11y_frame_number()`
  expose the real tree, bounds and focus without parsing debug-only JSON.
- `Window::perform_a11y_action()` activates a control by stable node ID.
- `Window::dispatch_event()` / `Window::dispatch_keystroke()` deliver pointer
  and keyboard input identical to the platform path.
- `TestApp`, `TestAppContext`, `VisualTestContext` and `TestContext` provide
  `simulate_click`, `simulate_keystroke`, `simulate_input`, `draw`,
  `debug_bounds`, deterministic timers and prompt/clipboard mocks.
- `Window::render_to_image()` screenshot capture is only implemented for the
  test platform (and macOS visual test platform); the live Linux X11 window
  needs X11 capture instead. No GPUI-CE Linux `PlatformWindow::render_to_image`
  implementation exists.

## Implementation

1. Feature specification and tickets.
2. Stable IDs + a11y metadata on UI components and a metadata registry.
3. Snapshot builder (UI tree, state, logs/errors, focus, bounds) and structured
   logging with correlation IDs and redaction.
4. Debug bridge server + JSON protocol + read-only commands, debug-only gate.
5. Interaction commands (click/type/key), X11 screenshot capture.
6. Ctrl+Shift+D overlay.
7. Automated GPUI interaction tests.
8. Documentation, live verification and ticket updates.

## Failure cases

- Bridge socket missing/removed or permission denied: return structured error;
  log startup failures without crashing the app.
- Malformed JSON, oversized frame, unknown command or invalid fields: reject
  with an error response; never execute partial commands.
- Unknown/disabled element ID or out-of-bounds coordinates: rejected, logged.
- State responses must redact magnet URIs and URL credentials/tokens; logs also
  redact typed secrets.
- Screenshot on unsupported display backend: structured unsupported error.
- Missing accessibility tree: return a clear error telling the caller to use a
  debug build; release builds do not open the socket at all.
- Overlay must not intercept clicks/keys or enter the accessibility tree.

## Acceptance criteria

- [x] Agent can retrieve current screen and structured UI tree without a screenshot.
- [x] UI hierarchy uses stable documented component IDs and exposes bounds,
      role/type, label, focus, enabled/disabled, parent-child links and actions.
- [x] App state snapshot exposes navigation, torrents/downloads, playback,
      buffering, library, notification/dialog, settings and history with secrets
      redacted.
- [x] Structured logs/errors include timestamp, severity, component and
      correlation ID; typed secrets are redacted.
- [x] Real window screenshot returns dimensions, screen and PNG path/bytes (X11),
      with clear unsupported error on Wayland.
- [x] Supported UI interactions (`click`, `type_text`, `press_key`) work via
      stable IDs/keys and their effect is verifiable through a follow-up snapshot.
- [x] Automated GPUI interaction tests cover navigation, buttons, text input,
      focus, settings toggles, shortcuts, download state transitions and player
      controls.
- [x] Visual overlay toggles with Ctrl+Shift+D, shows IDs/labels/bounds/focus/
      dimensions/overflow and does not block interaction.
- [x] Debug bridge is compile-gated out of release builds and restricted to the
      current user (0700 directory / 0600 socket).
- [x] Documentation covers architecture, protocol, commands, IDs, launch,
      connecting an agent, UI tests and limitations.

## Tests

- Unit: protocol validation/rejection, redaction, log parsing, component
  registry uniqueness/coverage, snapshot normalization, overlay overflow logic.
- GPUI automated (`tests/` using actual `TestApp`/`TestAppContext` APIs):
  navigation, button click, text input typing/value, focus, settings toggles,
  keyboard shortcut, download AwaitingSelection→Queued→Paused transitions,
  player screen controls/seek bar status.
- Live X11 verification: launch debug build, connect over Unix socket, inspect
  tree/state/logs, click/type/press, capture PNG screenshot, toggle overlay, and
  verify release binary has no bridge.

## Evidence

- Installed `gpui-ce 0.3.0` source at
  `~/.cargo/registry/src/index.crates.io-*/gpui-ce-0.3.0`:
  `src/window/a11y.rs`, `src/window/a11y/debug.rs`, `src/window.rs`,
  `src/elements/div.rs`, `docs/guides/accessibility.md`,
  `docs/guides/testing.md`, `src/app/test_app.rs`,
  `src/app/test_context.rs`, `src/app/visual_test_context.rs`.
- `gpui_ce_linux 0.3.0` confirms no real `PlatformWindow::render_to_image` on
  Linux and X11 raw window handles are available via `HasWindowHandle`.
- Project logging module (`src/logging.rs`) already redacts through
  `core::errors::redact_sensitive`.

## Out of scope

- Remote/network IPC (localhost filesystem only).
- Automatic inspectability of arbitrary/raw GPUI elements without role+ID.
- Windows named-pipe transport in this Linux-targeted pass; the transport is
  abstracted and Unix sockets are implemented/verified. Windows packaging and
  named-pipe implementation remain future work.
- Arbitrary code execution, filesystem browsing or shell commands over IPC.
- Automating native OS file-picker dialogs.
- Wayland-native screenshot capture.
