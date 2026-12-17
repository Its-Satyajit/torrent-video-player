# Player controls auto-hide — specification

## Problem

Player controls are always visible during playback and never auto-hide. Because
libmpv renders into a dedicated X11 child window, pointer movement over the
video area does not reach the GPUI window; a naive GPUI-only mouse handler would
work on Wayland but not X11. Controls must remain visible when paused, opening,
buffering, seeking, ended or failed, and reappear immediately on pointer or
keyboard activity during playback.

## Goal

Implement platform-neutral controls visibility driven by pointer/keyboard
activity, with two activity sources:

- GPUI mouse movement events (X11 chrome/sidebar/controls and Wayland UI);
- X11 child-surface pointer polling via `XQueryPointer` when the native X11
  video child exists (X11 embedding only).

When controls hide, the embedded video surface expands to the full available
player area; when controls reappear it shrinks back above the controls panel.
Wayland navigation uses GPUI events only and never calls X11-only code.

## Out of scope

- Native Wayland libmpv video embedding (still requires Render API work; app
  continues to report an explicit backend error on forced native Wayland video).
- Clicking the native X11 video surface to toggle play/pause.
- Animated opacity transitions.

## Acceptance criteria

- Pure `PlayerControlsState` state machine with idle timeout (3 s) and unit
  tests for playing/paused/buffering/ended/activity/reveal.
- GPUI pointer movement on the app shell resets activity and reveals hidden
  controls.
- X11 child-surface pointer movement is detected and also resets activity; no
  X11 calls happen on Wayland/non-X11.
- Controls remain visible whenever playback status is not Playing.
- Player layout and embedded surface bounds account for hidden/visible controls.
- Existing suite passes; live X11 check verifies hide, reveal on pointer over
  video, pause stays visible, and resume hides again; Wayland UI still launches.
