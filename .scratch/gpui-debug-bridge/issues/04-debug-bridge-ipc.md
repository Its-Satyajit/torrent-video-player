# 04 — Local debug bridge IPC and read-only commands

Status: resolved

## Acceptance criteria

- [x] Debug-only Unix socket server starts in debug builds (opt-out env),
      uses current-user-only permissions and is compiled out of release builds.
- [x] JSON Lines protocol documents request/response/error shapes and validates
      command names, field shapes, sizes and coordinates.
- [x] `get_ui_tree`, `get_ui_state`, `get_element`, `get_focus`, `get_bounds`,
      `get_logs` and `get_errors` work over the socket.
- [x] Failed startup or malformed requests return structured errors and do not
      crash the app.

## Comments

Implemented `src/debug/protocol.rs` + `src/debug/bridge.rs`: debug-only Unix
socket (0700 dir / 0600 socket, current user), JSON Lines validation (64 KiB
limit, unknown command/fields, text/coordinate limits, no paths/code), GPUI
`spawn_in` request task, structured errors, startup failure logged without
crashing. Live X11 session verified all read commands plus invalid
JSON/unknown command/unknown element/conflicting click fields. Release build
contained no bridge strings and created no socket with `TVP_DEBUG_SOCKET` set.
