# Roadmap — Torrent Video Player
### Evidence-based, vertical-slice development plan
**Stack:** Rust · GPUI-CE · librqbit · libmpv

**Roadmap principle:** Build complete user journeys, not isolated backend and frontend layers.

---

# 1. Product vision

Build a native desktop application that allows users to add BitTorrent links, inspect their contents, download selected video files, and play videos directly inside the application.

The application must support streaming before the entire torrent finishes downloading, including seeking to sections that have not yet downloaded.

There must be no separately launched video player process.

## Core user journey

```text
Launch application
       |
       v
Paste magnet link / Open .torrent
       |
       v
Resolve torrent metadata
       |
       v
Inspect files
       |
       v
Select video
       |
       v
Choose download location
       |
       v
Start download
       |
       v
Play video before download completes
       |
       v
Pause / Resume / Seek
       |
       v
Continue downloading in background
       |
       v
Close and reopen application
       |
       v
Restore download and playback state
```

This is the journey that the roadmap should progressively implement.

# 2. Technical decisions and evidence

Research checked: **16 December 2026**.

| Component | Candidate | Verified information |
|---|---|---|
| UI | GPUI-CE 0.3.0 | Native GPU-rendered UI and background task support |
| Torrent | librqbit 9.1.0 | Session management, file selection, streaming |
| Media | libmpv2 7.0.1 | Playback, custom rendering and stream protocols |
| Async | Tokio | Used by librqbit |
| Persistence | SQLite | Application metadata and history |
| Serialization | Serde | Configuration and data models |
| Logging | tracing | Application diagnostics |
| Alternative media engine | GStreamer 0.25.x | Random-access application-provided streams |

### 2.1 Why librqbit?

Evidence: [librqbit documentation](https://docs.rs/librqbit/9.1.0/librqbit/)

Its documented functionality includes:

- `Session` for managing torrent downloads.
- `AddTorrent` for adding torrents.
- `ManagedTorrent` for inspecting individual torrents.
- `ManagedTorrent::stream(file_id)` for opening a selected torrent file as a stream.
- File selection and download control through session APIs.

The project also documents streaming with piece prioritization and seeking.

**Conclusion:** There is little reason to implement a custom BitTorrent engine or your own piece scheduler for the first release.

Evidence strength: **Documented capability.**

### 2.2 Why libmpv?

Evidence: [libmpv2 documentation](https://docs.rs/libmpv2/7.0.1/libmpv2/)

It provides a Rust interface to the libmpv media engine.

Relevant capabilities:

- Play and pause.
- Seek.
- Playback properties and events.
- Audio and video decoding.
- Custom stream protocols.
- Custom rendering.

One particularly useful capability is its custom stream protocol.

The stream callbacks can provide:

```text
open()
read()
seek()
get_size()
close()
```

This makes direct integration with a torrent file stream worth testing.

Evidence strength: **Documented APIs; integration remains unproven.**

### 2.3 Why GPUI-CE?

Evidence: [GPUI-CE documentation](https://docs.rs/gpui-ce/0.3.0/gpui/)

GPUI provides:

- Native desktop UI.
- GPU-accelerated rendering.
- Entity-based application state.
- Background tasks.
- Keyboard shortcuts.
- Lists and scrolling.
- Custom GPU drawing capabilities.

An important limitation: the `custom-gpu` feature is optional, and the renderer also needs the appropriate device-sharing support.

This is why video rendering must be tested early rather than assumed to work.

Evidence strength: **Documented UI functionality; libmpv compatibility requires proof.**

### 2.4 Alternative: GStreamer

Evidence: [GStreamer AppSrc Rust documentation](https://gstreamer.freedesktop.org/documentation/rust/stable/latest/docs/gstreamer_app/struct.AppSrc.html)

GStreamer has an `appsrc` element that accepts data provided by the application.

It supports `seekable` and `random-access` stream modes, with a `seek-data` callback.

Random-access mode requires the total stream size to be configured.

This makes it a viable alternative if libmpv becomes unsuitable.

Do not develop both media backends at the same time.

### 2.5 Important licensing decision

The `libmpv2` Rust crate has an LGPL-2.1 licence, but this does not automatically determine the licensing of the native mpv build.

mpv is GPLv2+ by default. It provides an LGPL build configuration using `-Dgpl=false`, with certain features disabled. Other linked libraries also need to be checked.

Evidence: [mpv licensing information](https://github.com/mpv-player/mpv/blob/master/Copyright).

Make a distribution/licensing decision before bundling the media engine in a public release.

---

# 3. Architecture

Use a modular monolith.

Do not introduce microservices or separate processes for the torrent engine and media player.

```text
                    GPUI Application
                           |
                           v
                    AppCoordinator
                           |
                Application Commands
                           |
          +----------------+----------------+
          |                |                |
          v                v                v
    TorrentManager   PlayerController   LibraryManager
          |                |                |
          v                v                v
       librqbit          libmpv           SQLite
          |                |
          |                |
          +------ Stream --+
                  Adapter
```

## Module boundaries

```text
src/
├── main.rs
├── app.rs
│
├── core/
│   ├── commands.rs
│   ├── events.rs
│   ├── state.rs
│   └── errors.rs
│
├── torrent/
│   ├── manager.rs
│   ├── session.rs
│   ├── metadata.rs
│   ├── files.rs
│   └── stats.rs
│
├── streaming/
│   ├── stream.rs
│   ├── mpv_protocol.rs
│   ├── buffering.rs
│   └── cancellation.rs
│
├── playback/
│   ├── controller.rs
│   ├── backend.rs
│   ├── events.rs
│   └── render_surface.rs
│
├── persistence/
│   ├── database.rs
│   ├── migrations.rs
│   ├── torrents.rs
│   └── history.rs
│
├── library/
│   ├── manager.rs
│   └── models.rs
│
└── ui/
    ├── home.rs
    ├── torrent_details.rs
    ├── downloads.rs
    ├── library.rs
    ├── player.rs
    └── settings.rs
```

## Architectural rules

1. GPUI must not directly manipulate torrent engine internals.
2. Player controls must go through `PlayerController`.
3. The torrent engine is responsible for downloading and piece scheduling.
4. libmpv is responsible for media parsing, decoding, and playback.
5. SQLite stores application metadata, not a replacement for torrent engine state.
6. Long-running operations must not block the GPUI UI thread.
7. The player and torrent manager must have independent lifecycles.
8. Application state should be derived from backend events, not assumed from button clicks.

Use a long-lived Tokio runtime for torrent operations and communicate with GPUI through application events. Use GPUI's background execution facilities for appropriate background work.

---

# 4. Vertical-slice roadmap

The roadmap has seven user-facing slices and one preliminary engineering spike.

Each slice must produce a working application increment.

A slice is not complete when its backend functions compile. It is complete when the user can perform its described journey through the actual application.

---

# Slice 0 — Technical feasibility spike

<small>Type: Engineering prerequisite · No production UI required</small>

**Objective:** Eliminate the two largest architectural risks before developing the full application.

These are:

1. Rendering libmpv video inside GPUI.
2. Reading incomplete torrent files through libmpv.

Do these experiments independently.

## Experiment A — GPUI + libmpv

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

## Experiment B — librqbit + libmpv streaming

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

## Experiment C — Build and licensing

Check:

- Can libmpv be installed and linked?
- Does the selected libmpv2 version compile?
- Can the required render API be used?
- Is the chosen native mpv build distributable under the desired licence?
- Are required codec libraries available?

## Acceptance criteria

- [ ] A local video renders inside GPUI.
- [ ] The application does not launch mpv as another process.
- [ ] Playback and seek controls work.
- [ ] Audio works.
- [ ] An incomplete torrent stream can be read.
- [ ] Missing data does not appear as valid video data.
- [ ] Seeking to missing data waits for the required pieces.
- [ ] Cancellation releases blocked stream operations.
- [ ] A viable native dependency and distribution plan exists.

**Deliverable:** A technical prototype and three architecture decision records.

```text
.scratch/decisions/
├── ADR-001-media-engine.md
├── ADR-002-video-rendering.md
└── ADR-003-torrent-stream-adapter.md
```

<badge color="danger">Critical gate</badge> Do not build the full application until the rendering and streaming approaches have been demonstrated.

---

# Slice 1 — Local video playback

<small>First user-facing increment</small>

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

- [ ] User can open a local video.
- [ ] Video renders inside GPUI.
- [ ] Playback controls work.
- [ ] Audio is synchronized.
- [ ] Seeking works.
- [ ] Window resizing works.
- [ ] Fullscreen works.
- [ ] Closing the player releases native resources.
- [ ] Unsupported files display an error rather than crashing.

**Deliverable:** A functioning native video player with an actual video surface.

**Tests:** Playback tests using locally generated MP4 and MKV fixtures.

---

# Slice 2 — Add torrent and inspect contents

**User story**

As a user, I can paste a torrent link, inspect its contents, and choose a video to download.

This slice introduces the torrent engine and connects it to an actual GPUI interface.

## Features

### 1. Torrent input

Support:

- Magnet URI.
- Local `.torrent` file.
- HTTP(S) `.torrent` URL.

Validate the input.

Reject malformed URLs, unsupported schemes, and malformed torrent files.

Place reasonable size limits on downloaded torrent metadata.

### 2. Metadata resolution

Use librqbit.

Workflow:

```text
User submits torrent
        |
        v
Validate input
        |
        v
Add torrent to session
        |
        v
Resolve metadata
        |
        v
Get file listing
        |
        v
Display torrent contents
```

Magnet metadata resolution must have an explicit loading and timeout state.

### 3. Torrent inspection UI

Display:

- Torrent name.
- Info hash.
- Total size.
- File and folder hierarchy.
- Individual file sizes.
- Video candidates.

Video extensions may be used for candidate identification, but the media engine must determine actual compatibility.

Allow the user to select a video file.

### 4. State handling

```rust
enum TorrentStatus {
    ResolvingMetadata,
    AwaitingSelection,
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}
```

The torrent's metadata-resolution state should not be confused with its downloading state.

## Acceptance criteria

- [ ] Magnet links are accepted.
- [ ] Local torrent files are accepted.
- [ ] Remote torrent URLs are accepted.
- [ ] Metadata resolves.
- [ ] File listings are correct.
- [ ] Directory structure is preserved.
- [ ] Video candidates are identified.
- [ ] The user can select a video.
- [ ] Invalid input and metadata failures are displayed correctly.

**Deliverable:** A user can add a torrent and inspect its files in GPUI.

**Tests:** Valid torrent fixture, malformed torrent, delayed magnet metadata, and multi-file torrent.

---

# Slice 3 — Download and manage a selected video

**User story**

As a user, I can select a video from a torrent and download it while seeing its progress.

This slice converts the torrent inspection screen into a functional download manager.

## Features

### 1. Download configuration

Allow the user to:

- Choose a download directory.
- Confirm the selected video.
- Start downloading.

Initially, only the selected video file should be downloaded.

Avoid automatically downloading large unrelated files.

Use librqbit's file-selection capabilities rather than implementing a separate selection system.

### 2. Download lifecycle

Implement:

- Start.
- Pause.
- Resume.
- Remove from session.
- Retry failed downloads.

Keep deletion separate from removal.

Removing a torrent must not silently delete downloaded content.

### 3. Download progress

Display:

| Metric | UI |
|---|---|
| Downloaded bytes | 120 MB / 1 GB |
| Progress | Progress bar |
| Download speed | Current transfer speed |
| Upload speed | Current transfer speed |
| Peers | Connected peers |
| Status | Downloading / Paused / Completed |
| Errors | Actionable message |

Use actual engine statistics.

### 4. File verification

Use the torrent engine's piece verification.

A file should not be marked complete merely because its apparent file length matches the expected length.

### 5. UI behaviour

The download screen should reflect backend events.

Do not update the interface independently from the actual engine state.

Throttle UI refreshes so frequent torrent events do not cause unnecessary rendering.

## Acceptance criteria

- [ ] Selected video downloads.
- [ ] Download directory is respected.
- [ ] Progress is accurate.
- [ ] Download and upload rates are displayed.
- [ ] Pause and resume work.
- [ ] Download errors are visible.
- [ ] Removing a torrent preserves data unless deletion is explicitly requested.
- [ ] Completion is based on actual engine completion.
- [ ] UI remains responsive.

**Deliverable:** A functioning torrent download manager inside the application.

**Tests:** Local seeder, file-selection fixture, pause/resume, corrupted piece, and disconnected peer.

---

# Slice 4 — Stream an incomplete torrent video

<small>The most important product milestone</small>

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

# Slice 5 — Library and multiple downloads

**User story**

As a user, I can manage multiple torrents and easily return to previously played videos.

Now that the full torrent-to-player journey works, expand the application into a usable daily desktop application.

## Features

### 1. Home screen

Display:

- Add torrent field.
- Active downloads.
- Recently played videos.
- Completed downloads.
- Quick access to the library.

### 2. Download library

Each entry displays:

- Torrent name.
- Selected filename.
- Progress.
- Speed.
- Status.
- Play action.
- Pause/resume action.
- Remove action.

### 3. Playback history

Display:

- Video name.
- Last played date.
- Previous playback position.
- Continue watching action.

### 4. Multiple downloads

Support several active torrent downloads.

Add:

- Maximum concurrent download setting.
- Download queue.
- Download speed limit.
- Upload speed limit.
- Priority for selected downloads.

Keep playback limited to one active video for the first release.

### 5. Thumbnails

Treat thumbnails as optional work within this slice.

Generate them using a controlled media-engine screenshot operation after the necessary file data is available.

Do not make thumbnail generation a dependency of video playback.

## Acceptance criteria

- [ ] Multiple torrents can be added.
- [ ] Downloads are displayed in a single library.
- [ ] Each download has independent controls.
- [ ] A video can be opened from the library.
- [ ] Recently played videos are visible.
- [ ] A second download does not interfere with existing playback.
- [ ] Removing a torrent does not accidentally remove unrelated files.
- [ ] The UI remains responsive with a larger list.

**Deliverable:** A practical download and video library application.

---

# Slice 6 — Persistence and recovery

**User story**

As a user, I can close the application, reopen it, and continue where I left off.

This slice makes the application dependable.

## 1. SQLite persistence

Suggested tables:

### torrents

```text
id
info_hash
source_reference
torrent_name
download_directory
status
added_at
updated_at
```

### torrent_files

```text
id
torrent_id
file_index
relative_path
file_size
selected
is_video
```

### playback_history

```text
id
torrent_id
file_index
position
duration
last_played_at
```

### settings

```text
key
value
updated_at
```

Use migrations from the beginning.

### 2. Download restoration

On startup:

1. Initialize database.
2. Load saved torrents.
3. Recreate the torrent session.
4. Restore available torrent state.
5. Reconcile saved metadata with actual files.
6. Restore the download queue.
7. Resume according to user settings.

Do not assume that SQLite alone can restore BitTorrent peer and piece state.

Use librqbit's actual resume capabilities where available and verify how partial files are recovered.

### 3. Playback restoration

Save:

- Selected torrent.
- Selected file.
- Playback position.
- Last playback timestamp.

On reopening:

1. Open the video.
2. Wait for player readiness.
3. Restore position.
4. Resume only according to the application's playback preference.

Do not issue a seek before the player has opened the media successfully.

### 4. Shutdown handling

Implement orderly shutdown:

- Stop playback.
- Cancel outstanding stream reads.
- Persist playback position.
- Stop or preserve torrents according to configuration.
- Flush database writes.
- Release native resources.

## Acceptance criteria

- [ ] Library survives restart.
- [ ] Incomplete downloads can recover.
- [ ] Completed downloads remain accessible.
- [ ] Playback positions restore correctly.
- [ ] Missing files are handled.
- [ ] Database failures do not crash the application.
- [ ] Abrupt termination does not corrupt application metadata.
- [ ] Shutdown does not leave uncontrolled background workers running.

**Deliverable:** A restart-safe application.

---

# Slice 7 — Reliability, security and distribution

**User story**

As a user, I can install and use the application reliably without worrying about ordinary network, disk, and media failures.

## 1. Torrent security

Treat torrent metadata as untrusted input.

Protect against:

- Path traversal.
- Invalid filesystem paths.
- Excessively large metadata.
- Excessive file counts.
- Unexpected symbolic links.
- Invalid filenames.
- Disk exhaustion.
- File permission errors.

Never allow a torrent-provided filename to escape the configured download directory.

## 2. Network security

- Keep local streaming services bound to loopback.
- Use unpredictable session access tokens.
- Do not expose the stream API to the LAN.
- Avoid logging full magnet URIs and sensitive tracker credentials.
- Make network and peer behaviour understandable to users.

Remember that BitTorrent peer connections expose the user's IP address to connected peers.

## 3. Failure handling

Test:

- No peers.
- Tracker errors.
- Internet disconnect.
- Peer disconnect while playing.
- Disk full.
- Corrupt torrent data.
- Invalid video.
- Unsupported codec.
- Player initialization failure.
- Player crash.
- Torrent removal during playback.
- Application termination during downloading.

A failed torrent should not crash the application.

## 4. Media compatibility

Use a fixed test corpus.

| Format | Example test |
|---|---|
| MP4 | H.264 / AAC |
| MKV | H.264 / AAC |
| MKV | HEVC |
| WebM | VP9 |
| WebM | AV1 |

Also test:

- Different resolutions.
- High-bitrate videos.
- Large files.
- Metadata located near the end of a file.
- Broken containers.

Do not claim support for a codec merely because the extension is recognized.

## 5. Packaging

Start with one supported platform during development.

After it works, extend to:

- Windows.
- Linux.
- macOS.

Verify:

- Native libmpv dependencies.
- GPUI graphics backend.
- Hardware decoding.
- Audio output.
- Required codecs.
- Database directories.
- Application configuration.
- Installation and upgrades.
- Licensing requirements.

## Acceptance criteria

- [ ] No known critical crash in the tested workflows.
- [ ] Torrent paths are safe.
- [ ] Local streaming endpoint is not exposed to the LAN.
- [ ] Disk errors are handled.
- [ ] Interrupted playback is recoverable.
- [ ] Native dependencies are correctly packaged.
- [ ] Installation and upgrades work.
- [ ] Licence audit is completed.

**Deliverable:** An installable first release.

---

# 5. Risk register — where to invest the most care

The most important part of evidence-based planning is allocating engineering effort according to technical uncertainty rather than visual complexity.

| Rank | Risk | Severity | How to reduce it |
|---|---|---|---|
| 1 | GPUI/libmpv GPU integration | Critical | Prototype rendering before the full UI |
| 2 | Seeking through incomplete files | Critical | Test arbitrary reads and missing pieces |
| 3 | Stream callback threading and cancellation | High | Bounded worker and explicit cancellation |
| 4 | Native dependency packaging | High | Build and install a standalone prototype |
| 5 | Torrent state recovery | High | Test interrupted downloads and restart |
| 6 | Filesystem and network security | High | Validate untrusted metadata and paths |
| 7 | Media compatibility | Medium-high | Maintain a fixed codec/container test set |
| 8 | GPUI interface complexity | Medium | Build UI incrementally |
| 9 | Library and thumbnails | Low | Implement after the core pipeline works |

## Three critical engineering rules

**Rule 1 — Never postpone GPU integration.**

GPUI-CE custom GPU functionality is documented, and libmpv exposes a rendering API. But the compatibility between the relevant GPU resources is not established merely by the existence of both APIs.

That is an integration problem, not a UI styling problem.

**Rule 2 — Never treat streaming as sequential downloading.**

Video containers and players need random access.

A successful sequential read test is insufficient.

Your integration must prove that arbitrary reads and seeks work with incomplete torrent data.

**Rule 3 — Never let a blocking stream callback block the UI.**

The media player's read callback may need to wait for missing torrent pieces.

Isolate that waiting operation from the UI and ensure it can be cancelled.

---

# 6. Evidence and validation matrix

This section separates documented capabilities from assumptions that still require engineering proof.

| Claim | Evidence | Status |
|---|---|---|
| librqbit supports torrent sessions | Official crate documentation | Documented |
| librqbit can stream torrent files | `ManagedTorrent::stream` API and project documentation | Documented |
| rqbit supports stream seeking | HTTP streaming and Range support | Documented |
| libmpv supports custom stream protocols | libmpv2 protocol API | Documented |
| libmpv supports custom video rendering | Render API | Documented |
| GPUI supports custom GPU drawing | GPUI-CE feature documentation | Documented |
| GPUI and libmpv can share GPU resources reliably | Combined API integration | Unproven |
| rqbit streams can be adapted directly into libmpv callbacks | Combined stream/protocol implementation | Plausible, must prototype |
| GStreamer can accept random-access app-provided data | AppSrc documentation | Documented |
| Incomplete video seeking is reliable in the complete application | End-to-end integration | Unproven |
| Downloads recover correctly after abrupt shutdown | Engine-specific recovery tests | Must verify |
| Native media dependencies can be distributed under the intended terms | Full build and dependency audit | Must verify |

## Primary references

1. [librqbit 9.1.0 documentation](https://docs.rs/librqbit/9.1.0/librqbit/)
2. [librqbit ManagedTorrent API](https://docs.rs/librqbit/9.1.0/librqbit/struct.ManagedTorrent.html)
3. [librqbit Session API](https://docs.rs/librqbit/9.1.0/librqbit/struct.Session.html)
4. [rqbit streaming documentation](https://github.com/ikatson/rqbit)
5. [GPUI-CE 0.3.0 documentation](https://docs.rs/gpui-ce/0.3.0/gpui/)
6. [libmpv2 7.0.1 documentation](https://docs.rs/libmpv2/7.0.1/libmpv2/)
7. [libmpv2 custom protocol implementation](https://docs.rs/crate/libmpv2/latest/source/bindings.md)
8. [mpv Render API examples](https://github.com/mpv-player/mpv-examples/tree/master/libmpv)
9. [GStreamer AppSrc documentation](https://gstreamer.freedesktop.org/documentation/rust/stable/latest/docs/gstreamer_app/struct.AppSrc.html)
10. [mpv licensing](https://github.com/mpv-player/mpv/blob/master/Copyright)

---

# 7. Testing strategy

Every vertical slice must have tests.

Do not leave all testing until the end.

## Test levels

### Unit tests

Test:

- Magnet validation.
- Torrent input validation.
- Video file classification.
- State transitions.
- Filesystem path validation.
- Database operations.
- HTTP Range parsing if the fallback is implemented.
- Player event conversion.

### Integration tests

Test:

- Torrent metadata resolution.
- File selection.
- Download lifecycle.
- Pause and resume.
- Stream reads.
- Arbitrary seeking.
- Cancellation.
- Missing-piece waiting.
- Playback event delivery.
- Application restart.

### End-to-end tests

Use a locally seeded torrent rather than depending on public trackers.

Build test fixtures from generated short video files.

The most important end-to-end test:

```text
Start local torrent seeder
       |
       v
Launch GPUI application
       |
       v
Add magnet
       |
       v
Resolve metadata
       |
       v
Select video
       |
       v
Start download
       |
       v
Click Play before completion
       |
       v
Verify first video frame
       |
       v
Seek to an unavailable region
       |
       v
Verify buffering
       |
       v
Make the missing piece available
       |
       v
Verify playback resumes
       |
       v
Close application
       |
       v
Restart application
       |
       v
Verify download recovery
```

Test both files with indexes near the beginning and files with metadata/indexes near the end.

The latter helps expose assumptions about sequential reads.

---

# 8. Issue-driven development structure

Keep your existing `.scratch/` approach.

Organize tickets around complete vertical slices.

```text
.scratch/
│
├── roadmap.md
│
├── decisions/
│   ├── ADR-001-media-engine.md
│   ├── ADR-002-video-rendering.md
│   └── ADR-003-stream-adapter.md
│
├── features/
│   ├── slice-00-feasibility/
│   │   └── SPEC.md
│   │
│   ├── slice-01-local-player/
│   │   └── SPEC.md
│   │
│   ├── slice-02-torrent-inspection/
│   │   └── SPEC.md
│   │
│   ├── slice-03-download-manager/
│   │   └── SPEC.md
│   │
│   ├── slice-04-torrent-streaming/
│   │   └── SPEC.md
│   │
│   ├── slice-05-library/
│   │   └── SPEC.md
│   │
│   ├── slice-06-persistence/
│   │   └── SPEC.md
│   │
│   └── slice-07-release/
│       └── SPEC.md
│
└── issues/
    ├── 001-gpui-libmpv-rendering.md
    ├── 002-rqbit-stream-prototype.md
    ├── 003-local-player-ui.md
    ├── 004-player-controls.md
    ├── 005-magnet-input.md
    ├── 006-metadata-resolution.md
    ├── 007-torrent-file-selection.md
    ├── 008-download-lifecycle.md
    ├── 009-download-progress-ui.md
    ├── 010-stream-adapter.md
    ├── 011-player-protocol.md
    ├── 012-incomplete-file-seeking.md
    ├── 013-library-view.md
    ├── 014-download-queue.md
    ├── 015-sqlite-storage.md
    ├── 016-download-recovery.md
    └── 017-release-hardening.md
```

Each feature SPEC should contain:

```text
# Feature specification

## Goal
What can the user accomplish?

## User journey
The actions the user takes.

## Scope
What is included?

## Architecture
Which modules and libraries are involved?

## Implementation
Concrete development tasks.

## Failure cases
What can go wrong?

## Acceptance criteria
How will completion be verified?

## Tests
Unit, integration and end-to-end tests.

## Evidence
Official documentation and verified API assumptions.

## Out of scope
What will not be implemented in this slice?
```

## Rules for tickets

1. A ticket should produce a testable outcome.
2. Avoid tickets such as "implement backend" or "build frontend."
3. Every user-facing feature should connect its UI to the real backend.
4. Every ticket must have explicit acceptance criteria.
5. A ticket cannot be marked complete just because it compiles.
6. Any unverified integration assumption should create a separate investigation ticket.

Keep `AGENTS.md` as the canonical instruction file. Make `CLAUDE.md` point to it rather than duplicating instructions.

---

# 9. Release milestones

These are outcome-based milestones rather than calendar estimates.

| Milestone | What you will have |
|---|---|
| M0 | GPUI video rendering and torrent streaming prototypes |
| M1 | Standalone in-app local video player |
| M2 | Torrent input and inspection |
| M3 | Functional torrent download manager |
| M4 | Incomplete torrent video playback |
| M5 | Library and concurrent download management |
| M6 | Restart-safe application |
| M7 | Hardened, installable first release |

## Minimum viable release

The MVP should be reached at M4, not M7.

It should already allow the user to:

- Open the application.
- Add a magnet link or torrent file.
- Inspect torrent contents.
- Select a video.
- Download the video.
- Play the video before the download completes.
- Pause and resume playback.
- Seek to undownloaded sections.
- Buffer while the required data arrives.
- Continue the download independently.

M5–M7 turn that functional prototype into a dependable desktop product.

---

# 10. Final development priority

If I were organizing the repository and implementing this project, I would follow this exact order:

1. **Prove GPUI + libmpv rendering.**
2. **Prove librqbit + libmpv streaming.**
3. Build the local video player.
4. Add torrent input and file inspection.
5. Add selected-file downloading.
6. Connect incomplete torrent streaming.
7. Implement seeking and buffering.
8. Build the library and download queue.
9. Add persistence and recovery.
10. Harden and package the application.

The order is intentional.

Do not spend time building a beautiful Home screen, thumbnail system, settings panel or complex database before the central playback pipeline works.

**The real MVP is not a torrent downloader with a video player attached. It is a video player whose source can be an incomplete torrent.**

That distinction should drive every architectural and implementation decision.