# 01 — Measure A/V sync fixture on X11 and native Wayland

Status: resolved

## Method

- Fixture (`/tmp/tvp_sync_barcode.mp4`, generated with ffmpeg + Python raw
  frames): 320x240, 30 fps, 60 s. Every frame draws a 4x4 block barcode for its
  frame index; outer 20 px border flashes white on frames within 0.1 s of each
  integer second; audio is 2 kHz sine amplitude 0.5 for 0.1 s at each integer
  second (`aevalsrc` gated by `mod(t,1)<0.1`, AAC 128 kbps).
- Playback: release binary (`./scripts/package-linux.sh` build, commit
  `29b792e`), isolated HOME/XDG, `--open /tmp/tvp_sync_barcode.mp4`; Wayland run
  with `TVP_FORCE_WAYLAND=1` on KDE Plasma Wayland (1920x1080).
- Video wallclock: a temporary X11 override-redirect 120x60 window painted an
  18-bit binary barcode of `(epoch_ms / 20 ms) mod 2^18` at 50 Hz. Sequential
  full-screen Spectacle screenshots (~0.43 s apart) captured the overlay and
  the player; each screenshot decoded the overlay wallclock `W` and the fixture
  frame index `n` (fixture time `t = n/30`), giving video delay
  `D_video = median(W - n/30)` after filtering the initial controls-visible
  screenshots and outliers.
- Audio wallclock: `ffmpeg -use_wallclock_as_timestamps 1 -f pulse -i
  alsa_output.pci-0000_00_1f.3.analog-stereo.monitor -copyts` wrote a WAV plus a
  `framecrc` PTS trace in one run. First packet PTS mapped WAV sample 0 to
  wallclock; 2 kHz energy windows detected beep onsets. Pairing beeps to
  fixture integer seconds gave `D_audio = median(W_beep - k)`.
- Offset = `D_audio - D_video` (positive means audio later than video).

## Results

- First attempt with `ffmpeg x11grab` was abandoned: under KWin Wayland,
  XWayland root capture returned black frames. Spectacle desktop screenshots
  capture the composited desktop correctly.
- X11 native `wid` path: 15 valid screenshots, `D_video` spread 11 ms;
  7 audio beeps. `D_video` 1797518140.260, `D_audio` 1797518140.296 ->
  **offset ~+36 ms** (audio after video).
- Native Wayland software path: 19 valid screenshots, `D_video` spread 17 ms;
  14 audio beeps. `D_video` 1797518181.787, `D_audio` 1797518181.773 ->
  **offset ~−14 ms** (audio before video).
- Measurement resolution: overlay timecode 20 ms quantization, screenshot
  sampling of 30 fps frame barcode (±~17 ms), 10 ms audio onset windows. Both
  results are well within ±50 ms lip-sync tolerance and inside measurement
  resolution.

## Acceptance criteria

- [x] X11 and native Wayland software playback measured with the sync fixture.
- [x] Results recorded in slice/testing/evidence/audit docs.

## Comments

No application code changed. Fixture and analysis scripts were temporary
under `/tmp`; the method and numbers are recorded here for reproducibility.
