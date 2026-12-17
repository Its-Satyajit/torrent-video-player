# Slice 7 — Reliability, security and distribution

## Goal

Make the working torrent video player safe against untrusted torrent input and
ordinary network/media failures, and give it a documented, installable first
release path.

## User journey

1. User adds a magnet link containing tracker passkeys or a URL with
   credentials. Failures are shown without leaking those secrets to logs or
   notifications.
2. User plays a torrent video whose container metadata sits at the end of the
   file, loses its peer mid-playback, or removes the torrent while playing. The
   app keeps running, shows an actionable state, and never writes outside the
   download directory.
3. User plays a fixed media corpus (MP4 H.264, MKV H.264, MKV HEVC, WebM VP9,
   WebM AV1, high-bitrate, broken container) and sees either playback or a
   clean error, never a crash.
4. User builds and installs a release on the supported platform using the
   documented commands, and can review the dependency/licence audit.

## Scope

- Error/log redaction for magnet URIs, tracker URLs and credentialed HTTP(S)
  torrent URLs.
- Unpredictable per-stream token generation and stricter torrent filename
  validation.
- Fixed media compatibility corpus tests and broken-container / player init
  failure tests.
- Failure-flow integration tests: metadata at end of streamed file, peer
  disconnect during playback, torrent removal during playback.
- Packaging: README, Linux packaging script, dependency licence audit, ADRs
  for media engine, rendering, stream adapter and packaging.

## Architecture

No new modules or external dependencies. Changes stay inside `core/errors.rs`,
`core/state.rs`, `streaming/mpv_protocol.rs`, `torrent/files.rs`,
`torrent/metadata.rs`, tests, `docs/`, `scripts/` and `README.md`.

## Failure cases

- Malformed magnet containing credentials in query parameters.
- HTTP(S) torrent URL with userinfo or query token fails to fetch.
- Symlinked or reserved-name file entry inside torrent metadata.
- Broken/truncated container file.
- Player backend not initialized.
- Seeder disappears mid-stream.
- Torrent removed while its file is being played.

## Acceptance criteria

- [ ] Error messages and logs never contain full magnet query strings or URL
      credentials/tokens.
- [ ] Stream tokens are not predictable from pid/time/counter alone.
- [ ] Torrent paths reject traversal, symlinks, control characters and
      platform-reserved names.
- [ ] Fixed media corpus tests pass or skip clearly when an encoder is absent;
      broken containers fail cleanly.
- [ ] Streamed MP4 with metadata at the end begins playback.
- [ ] Peer disconnect during playback does not crash; state surfaces buffering/
      failure.
- [ ] Removing the torrent during playback stops playback cleanly and keeps
      files unless deletion was requested.
- [ ] README documents build/run/install; packaging script produces a release
      archive; licence audit and ADRs exist.

## Tests

Unit: redaction, filename validation, token randomness.
Integration: media corpus, broken container, init failure, removal during
playback, peer disconnect, moov-at-end torrent stream.

## Evidence

- mpv licensing: https://github.com/mpv-player/mpv/blob/master/Copyright
- librqbit 9.1.0 docs and GPUI-CE 0.3.0 docs (see `docs/roadmap/technical-decisions.md`).

## Out of scope

- Windows/macOS packaging.
- Bundling native mpv binaries.
- Thumbnails.
