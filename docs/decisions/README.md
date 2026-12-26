# Architecture decision records

One record per decision, newest last. Each states the context, the decision and
its consequences; a later ADR supersedes an earlier one rather than editing it.

| ADR | Decision |
|---|---|
| [0001](0001-media-engine.md) | Media engine: libmpv in-process |
| [0002](0002-video-rendering.md) | Video rendering: native surface embedding |
| [0003](0003-torrent-stream-adapter.md) | Torrent stream adapter: custom libmpv protocol over VideoSource |
| [0004](0004-packaging-and-licensing.md) | Packaging and licensing for the first release |
| [0005](0005-webtorrent-interoperability.md) | WebTorrent interoperability: defer, keep the backend boundary |
| [0006](0006-windowing-wayland-first.md) | Windowing: native Wayland first, X11 fallback |
| [0007](0007-player-overlays-and-gpuicn.md) | Player overlays through the software video path; gpuicn |
| [0008](0008-app-wide-design-system.md) | App-wide design system with GPUI-CE and gpuicn |

The research behind these decisions - evaluated candidates, alternatives and
licensing reasoning - is kept in [`rationale.md`](rationale.md).
