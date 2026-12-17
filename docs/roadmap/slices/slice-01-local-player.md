# Slice 1 — Local video playback

*First user-facing increment*

**Depends on:** [Slice 0](slice-00-feasibility.md) · **Next:** [Slice 2 — Add torrent and inspect contents →](slice-02-torrent-inspection.md)

**Implementation status:** Implemented — `src/playback/`, `src/ui/player.rs`; coverage in `tests/local_playback.rs` (MP4, MKV, HEVC, VP9, AV1, broken containers, init failure); live X11 smoke pass verified embedded video, Space/Right-arrow shortcuts, audio output, resizing and fullscreen (`.scratch/gui-smoke-verification/`). A/V sync measured with a frame-barcode + 2 kHz beep fixture: ~+36 ms audio offset under X11 and ~−14 ms under native Wayland software rendering (resolution ~±20–30 ms; `.scratch/av-sync-verification/`).


**User story**

As a user, I can open a video file and watch it inside the application.

This slice deliberately uses local files instead of torrents.

Why? It isolates media playback and GPUI rendering from all networking concerns.

## Features

### 1. Application shell

- Initialize GPUI.
- Open a main window.
- Provide a basic toolbar.
- Provide a video display area.
- Add an Open File action.
- Add a basic error notification area.

### 2. Video playback

Integrate the proven libmpv backend.

Implement:

- Open file.
- Play.
- Pause.
- Seek.
- Volume.
- Mute.
- Stop.
- Position.
- Duration.
- Playback status.

### 3. Player events

Subscribe to actual player events.

Represent playback state explicitly:

```rust
enum PlaybackStatus {
    Idle,
    Opening,
    Buffering,
    Playing,
    Paused,
    Seeking,
    Ended,
    Failed,
}
```

Do not make the UI assume that clicking Play means the video is already playing.

### 4. Basic controls

- Space: play/pause.
- Left/right: seek.
- Up/down: volume.
- F: fullscreen.
- Escape: leave fullscreen.

Shortcuts must not interfere with focused text inputs.

## Acceptance criteria

- [x] User can open a local video.
- [x] Video renders inside GPUI.
- [x] Playback controls work.
- [x] Audio is synchronized.
- [x] Seeking works.
- [x] Window resizing works.
- [x] Fullscreen works.
- [x] Closing the player releases native resources.
- [x] Unsupported files display an error rather than crashing.

**Deliverable:** A functioning native video player with an actual video surface.

**Tests:** Playback tests using locally generated MP4 and MKV fixtures.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 0 — Technical feasibility spike](slice-00-feasibility.md) · [Slice 2 — Add torrent and inspect contents →](slice-02-torrent-inspection.md)