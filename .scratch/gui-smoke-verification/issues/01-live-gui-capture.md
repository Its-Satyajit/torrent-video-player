# 01 — Live X11 launch, capture and control check

Status: resolved

## Acceptance criteria

- [ ] App launches with `--open <mp4>` on `DISPLAY=:0`.
- [ ] Window geometry captured and screenshot inspected.
- [ ] Video frame visible inside the app window.
- [ ] Space key pauses/resumes and is visible in the capture.
- [ ] Findings recorded, app terminated cleanly.

## Comments

Live verification on KDE Plasma Wayland + XWayland (`DISPLAY=:0`), app built in debug:

- App launched with `--open /tmp/tvp_gui_long.mp4`; 1100x760 window mapped at 410,159 with pid matching the process; Vulkan selected Intel UHD 630 adapter; mpv child window class `('gl', 'mpv')` created at 1100x626.
- While playing, captured window showed the colorful 320x240 test pattern in the video area; toolbar/controls OCR read `Torrent Video Player`, `Home`, `Downloads`, `Library`, `Player`, `Settings`, source path, status `Playing`, `00:03 / 00:20`, `vol 100%`, buttons `-10s/+10s/Stop/Mute/Vol-/Vol+/Fullscreen`.
- **Bug found:** Space did not pause; keybindings never fired because `AppView` had no `FocusHandle`/`track_focus` and the `Player` key context was on an unfocused child. Fixed in `src/app.rs` (focus root + conditional `Player` key context + action handlers on root) and `src/ui/player.rs` (focus Player view on render). Removed duplicate handlers from player view.
- Re-verified: Space paused (`Paused`, time held at `00:02` across captures), second Space resumed (`Playing 00:03`), Right arrow seeked +10s (`00:13 / 02:00`).
- App terminated cleanly with no panic/stderr output.
