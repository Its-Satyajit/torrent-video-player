# Risk register - where to invest the most care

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

**Rule 1 - Never postpone GPU integration.**

GPUI-CE custom GPU functionality is documented, and libmpv exposes a rendering API. But the compatibility between the relevant GPU resources is not established merely by the existence of both APIs.

That is an integration problem, not a UI styling problem.

**Rule 2 - Never treat streaming as sequential downloading.**

Video containers and players need random access.

A successful sequential read test is insufficient.

Your integration must prove that arbitrary reads and seeks work with incomplete torrent data.

**Rule 3 - Never let a blocking stream callback block the UI.**

The media player's read callback may need to wait for missing torrent pieces.

Isolate that waiting operation from the UI and ensure it can be cancelled.

---

[← Back to roadmap index](../ROADMAP.md)