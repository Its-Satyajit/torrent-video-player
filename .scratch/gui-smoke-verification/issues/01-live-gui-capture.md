# 01 — Live X11 launch, capture and control check

Status: resolved

## Acceptance criteria

- [x] App launches with `--open <mp4>` on `DISPLAY=:0`.
- [x] Window geometry captured and screenshot inspected.
- [x] Video frame visible inside the app window.
- [x] Space key pauses/resumes and is visible in the capture.
- [x] Findings recorded, app terminated cleanly.

## Comments

Live verification on KDE Plasma Wayland + XWayland (`DISPLAY=:0`), app built in debug:

- App launched with `--open /tmp/tvp_gui_long.mp4`; 1100x760 window mapped at 410,159 with pid matching the process; Vulkan selected Intel UHD 630 adapter; mpv child window class `('gl', 'mpv')` created at 1100x626.
- While playing, captured window showed the colorful 320x240 test pattern in the video area; toolbar/controls OCR read `Torrent Video Player`, `Home`, `Downloads`, `Library`, `Player`, `Settings`, source path, status `Playing`, `00:03 / 00:20`, `vol 100%`, buttons `-10s/+10s/Stop/Mute/Vol-/Vol+/Fullscreen`.
- **Bug found:** Space did not pause; keybindings never fired because `AppView` had no `FocusHandle`/`track_focus` and the `Player` key context was on an unfocused child. Fixed in `src/app.rs` (focus root + conditional `Player` key context + action handlers on root) and `src/ui/player.rs` (focus Player view on render). Removed duplicate handlers from player view.
- Re-verified: Space paused (`Paused`, time held at `00:02` across captures), second Space resumed (`Playing 00:03`), Right arrow seeked +10s (`00:13 / 02:00`).
- App terminated cleanly with no panic/stderr output.

Re-verified on 2026-12-17 with the release binary (`--open /tmp/tvp_gui_long.mp4`, `DISPLAY=:0`, XWayland): 1100x760 window at 410,159, no stderr output; OCR confirmed `Playing 00:05 / 02:00`; video-region frame difference over 1.5 s was 30.0 while playing, 0.0 across two captures after Space (`Paused 00:05`), and 48.6 after the second Space (`Playing`). App terminated cleanly.
