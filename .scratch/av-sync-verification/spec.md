# A/V lip-sync verification — specification

## Problem

Slice 1 acceptance criterion "Audio is synchronized" and the slice 7 manual
lip-sync check remained unverified, especially after native Wayland moved to
software-rendered video frames (CPU render + ~33 ms update tick).

## Goal

Measure audio/video sync on a generated visual/audio sync fixture with the
release binary on both X11 native `wid` playback and forced native Wayland
software rendering:

- Generate a 60 s, 30 fps fixture whose every frame embeds a 16-bit frame-index
  barcode, whose outer border flashes white for 0.1 s at each integer second,
  and whose audio has a 2 kHz tone burst for 0.1 s at each integer second.
- Play it in the packaged release binary under both display paths.
- Map video frame times to wallclock with a top-left X11 timecode overlay
  decoded from screenshots, and map captured audio samples to wallclock with
  PulseAudio monitor capture + `framecrc` PTS.
- Compare the resulting audio and video pipeline delays.

## Out of scope

- Automated CI test (requires a live desktop session, compositor and audio
  server).
- Bluetooth/network audio latency and other output devices.

## Acceptance criteria

- [x] A/V offset measured on X11 within ±50 ms (measured ~+36 ms audio after
  video; screenshot/timecode resolution ~±20–30 ms).
- [x] A/V offset measured on native Wayland software rendering within ±50 ms
  (measured ~−14 ms audio before video).
- [x] Slice 1 "Audio is synchronized" checked; slice 7/testing/evidence/audit
  docs updated and lip-sync removed from manual checks.
