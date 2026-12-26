# Slice 0 - Technical feasibility spike

*Type: Engineering prerequisite · No production UI required*

**Depends on:** - · **Next:** [Slice 1 - Local video playback →](slice-01-local-player.md)

**Implementation status:** Implemented - technical prototype, custom mpv stream protocol, and ADRs in `docs/decisions/`. Automated coverage: `tests/smoke.rs`, `tests/local_playback.rs`, `tests/streaming.rs`.

**Objective:** Eliminate the two largest architectural risks before developing the full application.

These are:

1. Rendering libmpv video inside GPUI.
2. Reading incomplete torrent files through libmpv.

Do these experiments independently.

## Experiment A - GPUI + libmpv

Build a minimal GPUI window and integrate libmpv.

Tasks:

- Initialize libmpv.
- Open a local MP4 video.
- Play and pause.
- Retrieve playback position.
- Seek.
- Resize the video surface.
- Handle player events.
- Verify audio output.
- Close the player cleanly.

Investigate libmpv's Render API first.

The official mpv embedding documentation identifies the Render API as a way to render through the application's OpenGL context. It also explains why rendering complete CPU-side image buffers for each frame is inefficient.

References:

- [mpv embedding documentation](https://github.com/mpv-player/mpv-examples/blob/master/libmpv/README.md)
- [libmpv Render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render_gl.h)

Do not assume GPUI's GPU renderer and libmpv's OpenGL renderer can share graphics resources without additional integration.

Native child-window embedding can be investigated as a fallback, but mpv documents platform-specific limitations with this approach.

## Experiment B - librqbit + libmpv streaming

Build a separate Rust program.

Tasks:

1. Start a local torrent session.
2. Add a controlled test torrent.
3. Obtain torrent metadata.
4. Select a video file.
5. Open its `ManagedTorrent::stream(file_id)` stream.
6. Expose it through a custom libmpv stream protocol.
7. Implement read, seek, size, and cleanup.
8. Attempt playback before the torrent is complete.
9. Seek to an unavailable section.
10. Verify buffering and continuation.

Prefer the direct stream protocol.

Important: libmpv stream callbacks can block while waiting for more data. Do not execute blocking reads on the GPUI thread or block a Tokio executor worker in an uncontrolled manner. Build a bounded worker/adapter with explicit cancellation and error propagation.

If the direct protocol integration is difficult, experiment with rqbit's existing HTTP streaming endpoint, which documents Range support and seeking.

Do not automatically build another HTTP Range server if an existing endpoint is sufficient.

## Experiment C - Build and licensing

Check:

- Can libmpv be installed and linked?
- Does the selected libmpv2 version compile?
- Can the required render API be used?
- Is the chosen native mpv build distributable under the desired licence?
- Are required codec libraries available?

## Acceptance criteria

- [x] A local video renders inside GPUI.
- [x] The application does not launch mpv as another process.
- [x] Playback and seek controls work.
- [x] Audio works.
- [x] An incomplete torrent stream can be read.
- [x] Missing data does not appear as valid video data.
- [x] Seeking to missing data waits for the required pieces.
- [x] Cancellation releases blocked stream operations.
- [x] A viable native dependency and distribution plan exists.

**Deliverable:** A technical prototype and architecture decision records in
[`docs/decisions/`](../../decisions/).

```text
docs/decisions/
├── 0001-media-engine.md
├── 0002-video-rendering.md
├── 0003-torrent-stream-adapter.md
└── 0004-packaging-and-licensing.md
```

**Critical gate:** Do not build the full application until the rendering and streaming approaches have been demonstrated.

---

[← Roadmap index](../../ROADMAP.md) · [Slice 1 - Local video playback →](slice-01-local-player.md)
