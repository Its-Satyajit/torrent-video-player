# 06 — Perform orderly shutdown on window close and Drop

Status: resolved

## Problem

Window close drops `AppCoordinator` without saving playback position; Drop also
stops the torrent session before the player.

## Acceptance criteria

- [x] Window close/quit invokes `AppCoordinator::shutdown()` via GPUI quit hook.
- [x] Drop follows the same order: save position, stop player, stop session.
- [x] Test verifies drop without explicit Shutdown persists the latest position.

## Comments

## Comments

Resolved: `AppView` registers GPUI `on_app_quit` calling `AppCoordinator::shutdown()`; Drop saves position, stops player, then stops session best-effort. Added `dropping_coordinator_persists_playback_position_without_shutdown_command`.
