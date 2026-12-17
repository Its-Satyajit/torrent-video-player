# Architecture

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
│   ├── render_surface.rs
│   └── software_surface.rs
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

[← Back to roadmap index](../ROADMAP.md)