# 04 — Native Wayland manual audio and pointer-reveal checks

Status: resolved

## Goal

Complete the two native-Wayland checks left open by ticket 03: confirm audio is
routed through the system audio server and confirm pointer movement reveals
hidden controls and auto-hide resumes.

## Verification

- Environment: KDE Plasma Wayland, release binary from
  `./scripts/package-linux.sh`, isolated HOME/XDG, `TVP_FORCE_WAYLAND=1`.
- Audio: played a 60 s H.264/AAC fixture (`/tmp/tvp_wl_audio.mp4`). While
  software video frames advanced, `pactl list sink-inputs` showed an active
  `mpv` stream: `application.name = "mpv"`,
  `media.name = "tvp_wl_audio.mp4 - mpv"`, `Corked: no`, `Mute: no`,
  `Volume: 100%`, connected to the PipeWire sink.
- Pointer reveal/auto-hide: played a 120 s video with controls hidden; moved the
  pointer into the active app window (temporary `/dev/uinput` virtual mouse,
  pointer at ~1429,860 inside the window) and jiggled it slightly. Controls
  reappeared (screenshot OCR showed source, status/time and controls); after
  holding still for 4 s the controls hid again (screenshot OCR showed no player
  controls). The virtual device was closed afterwards.

## Acceptance criteria

- [x] Native Wayland audio output confirmed on PipeWire.
- [x] Native Wayland pointer motion reveals hidden controls; controls auto-hide
  again after inactivity.

## Comments

No application code changed. Results recorded in `docs/roadmap/testing.md`
and `docs/roadmap/evidence.md`; the manual Wayland checks are no longer listed
as unverified.
