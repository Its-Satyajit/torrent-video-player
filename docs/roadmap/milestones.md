# Release milestones and development priority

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

## Final development priority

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

---

[← Back to roadmap index](../ROADMAP.md)