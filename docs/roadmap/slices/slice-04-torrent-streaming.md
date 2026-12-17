# Slice 4 — Stream an incomplete torrent video

*The most important product milestone*

**Depends on:** [Slice 1](slice-01-local-player.md), [Slice 3](slice-03-download-manager.md) · **Next:** [Slice 5 — Library and multiple downloads →](slice-05-library.md)

**Implementation status:** Implemented — `src/streaming/`, `src/playback/controller.rs`; coverage in `tests/streaming.rs`, `tests/failure_flows.rs`.

**User story**

As a user, I can start watching a video before its download finishes and seek to sections that are still downloading.

This slice connects the torrent engine with the player.

It should reuse the player from Slice 1 and the download system from Slice 3.

## 1. Torrent stream adapter

Create an abstraction:

```rust
trait VideoSource {
    async fn open(&self) -> Result<()>;
    async fn read_at(
        &self,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>>;
    async fn size(&self) -> Result<u64>;
    async fn close(&self) -> Result<()>;
}
```

This is a conceptual application interface. Adapt its implementation to the actual librqbit stream API.

Responsibilities:

- Open the selected torrent file.
- Read available data.
- Wait for unavailable pieces.
- Support random-access reads.
- Support seeking.
- Handle cancellation.
- Report I/O failures.

Avoid implementing torrent piece scheduling yourself.

### Preferred integration

```text
libmpv
   |
   v
Custom stream protocol
   |
   v
VideoSource adapter
   |
   v
librqbit FileStream
   |
   v
Torrent storage and peers
```

The direct libmpv protocol integration should be the first implementation tested.

### Fallback integration

```text
libmpv
   |
   v
HTTP GET / Range request
   |
   v
Loopback streaming endpoint
   |
   v
librqbit
```

rqbit documents an HTTP stream endpoint that accepts Range requests.

Use a loopback-only listener and a session-specific access token if this fallback is needed.

Do not expose the stream server to the local network.

## 2. Playback before completion

When the user clicks Play:

1. Open the torrent's selected file stream.
2. Tell libmpv about the custom source.
3. Provide its actual file size.
4. Allow the player to read required data.
5. Wait for the first playable data to become available.
6. Begin playback.

The media engine should be responsible for understanding the container and deciding which bytes it needs.

Do not assume that all media metadata is located at the beginning of the file.

## 3. Buffering

Introduce explicit buffering state.

```text
User clicks Play
       |
       v
Player opens stream
       |
       v
Data available?
       |
   +---+---+
   |       |
  No      Yes
   |       |
   v       v
Buffering Playing
   |       |
   v       |
Wait for   |
pieces     |
   |       |
   +-------+
       |
       v
Continue playback
```

Display:

- Initial loading.
- Buffering.
- Playing.
- Paused.
- Seeking.
- Playback error.

## 4. Seeking

This is especially important.

Seeking means the player may request an arbitrary byte position within the file.

The application must:

1. Receive a seek request.
2. Move the underlying stream to the requested offset.
3. Let librqbit retrieve missing pieces.
4. Wait for required bytes.
5. Let libmpv continue reading.
6. Restore the playing state.

Do not calculate timestamps-to-piece offsets yourself.

The media engine understands media timestamps and container structure. The torrent engine understands file offsets and pieces.

## 5. Resource management

Ensure:

- A blocked read can be cancelled.
- Stopping playback does not stop the whole torrent session.
- Pausing playback does not necessarily pause the download.
- Removing a torrent while playing produces a controlled error.
- Buffer memory is bounded.
- Stream resources are released.

## Acceptance criteria

- [ ] A video begins playing before full download completion.
- [ ] Initial buffering is handled correctly.
- [ ] Playback works while downloading continues.
- [ ] Seeking to downloaded data works.
- [ ] Seeking to missing data waits for the pieces.
- [ ] Playback resumes when data becomes available.
- [ ] Disconnecting peers does not crash the application.
- [ ] Stopping playback releases the stream.
- [ ] Torrent downloading continues independently when appropriate.
- [ ] No external player process is launched.

**Deliverable:** The defining feature of the project: torrent streaming inside GPUI.

**Tests:** Locally seeded torrent with deliberately unavailable regions, interrupted peer, seek into missing data, and cancellation during a blocked read.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 3 — Download and manage a selected video](slice-03-download-manager.md) · [Slice 5 — Library and multiple downloads →](slice-05-library.md)
