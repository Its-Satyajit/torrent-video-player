# ADR 0003 — Torrent stream adapter: custom libmpv protocol over VideoSource

Status: accepted

## Context

Playback must start before a torrent finishes and must support arbitrary seeks
into missing pieces. librqbit exposes a file stream with piece waiting; libmpv
supports custom read/seek/size/close callbacks. An HTTP Range fallback over
loopback was also considered.

## Decision

Use the direct custom protocol: libmpv `tvs://<token>` → `StreamRegistry` →
`VideoSource` trait (`open`/`read_at`/`size`/`close`) → `TorrentVideoSource`
wrapping librqbit's file stream.

- Blocking stream callbacks run off the GPUI and Tokio worker threads; each
  `read_at` is bounded (`MAX_BLOCKING_READ = 1 MiB`) and executed through the
  torrent runtime with an explicit `CancellationToken`. Cancellation releases
  blocked reads.
- `seek` only repositions the adapter; librqbit prioritises/awaits the
  required pieces, and libmpv decides byte ranges from media timestamps.
- Tokens are per-stream, unpredictable (OS-seeded hashing), and registered only
  in-process. No network listener is opened, so nothing is exposed to the LAN.
- Stopping playback closes the stream but leaves the torrent download running.

## Consequences

- No separate HTTP server or port to secure. If the fallback is ever needed,
  it must bind loopback only and use a random session token.
- A blocked read can delay mpv's demux thread, not the UI; cancellation and
  peer errors surface as controlled playback failures.
