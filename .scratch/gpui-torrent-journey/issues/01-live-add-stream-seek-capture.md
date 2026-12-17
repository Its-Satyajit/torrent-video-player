# 01 — Live add magnet, select, play-before-complete and seek/buffer capture

Status: resolved

## Acceptance criteria

- [x] Start local seeder + tracker and generate throttled MP4 fixture.
- [x] Live UI resolves a magnet, selects the video and starts download.
- [x] Play starts before completion; screenshot/OCR shows Player + progress
      still incomplete and non-static video frames.
- [x] Seek into an undownloaded region shows Buffering, then Playing.
- [x] Capture findings and defects.

## Comments

Verified live on X11 with the debug build (local HTTP tracker on 45694,
throttled seeder on 45695 at 120,000 B/s, 45 s 640x480 H.264/AAC fixture of
2,925,336 bytes) using the bridge/scripts in `/tmp/tvp_journey3/` and the
debug bridge for inspection, input, screenshots and logs.

- Magnet entered through the real X11 clipboard path (X11 XTEST Ctrl+V): the
  field showed `magnet:<redacted>`, Add Torrent resolved metadata to
  `source`/`movie.mp4` (2,925,336 bytes, video) in `torrent_details`.
- Selecting the row (`details.file.0.select` → selected_file 0, selected_files
  `[0]`) and Start Download entered Downloading; tracker peer traffic reported
  `left=2925336` and progress began.
- Playing before completion (`details.play`) reached `Player`/`Playing` at
  0.08 s with only 205,592 / 2,925,336 bytes downloaded. Two composited app
  frames (spectacle crop 216,0–1100,656 including the X11 child surface) had
  mean absolute difference 9.40 and non-black pixel fraction 98.9%, proving
  decoded animated video while progress was 7%.
- Seeking +20 s into the undownloaded region (two Right presses) produced the
  status timeline `Seeking` (at 22.96 s while progress grew 533,272 →
  1,549,080 bytes; ~8.5 s) → `Playing` 23.00 → `Buffering` 23.38 with UI label
  `Buffering — waiting for torrent pieces...` (screenshot `06-buffering.png` /
  `06-buffering-app.png`, status tree label captured) → `Playing` 23.88 after
  progress reached 1,745,688 bytes. Post-resume composited frame diff was 95.8.
- Partial on-disk file had 1,987,999 non-zero bytes of 2,925,336 at close.
- Screenshots: `/tmp/tvp_journey3/shots/01-home-magnet*`, `02-details*`,
  `03-selected*`, `04-downloading*`, `05-frame-{a,b}_region.png`,
  `06-seek-seeking*`, `06-buffering*`, `07-resumed*`, `08-before-close*`.
- Defect found/fixed: mpv non-fatal error logs (for example a failed audio
  output while video keeps playing) were stored in `player.error`; now only
  end-file/open failures set playback error, with unit tests in
  `src/playback/controller.rs`.
