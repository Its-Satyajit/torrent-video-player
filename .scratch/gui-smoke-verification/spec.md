# GUI smoke verification (X11)

## Goal

Verify the actual GPUI window and embedded mpv video surface on the available
X11 display (`DISPLAY=:0`), closing the roadmap's "live GUI visual pass remains
manual" gap without relying on headless tests alone.

## Scope

- Launch the built app with `--open` and a generated MP4 fixture.
- Locate the app window via X11, capture only that window to a PNG, and inspect
  it with the vision tool.
- Exercise a playback control via XTEST key input and confirm state changes in a
  second capture.
- Record findings and fix any crash/rendering issue discovered.

## Acceptance criteria

- [ ] App launches on X11 without panic, with a visible 1100x760 window.
- [ ] Home or Player screen renders readable UI chrome.
- [ ] Embedded video surface shows decoded frames for the opened file.
- [ ] Play/pause key toggles playback state in a capture.
- [ ] Any defect found is fixed or documented.
