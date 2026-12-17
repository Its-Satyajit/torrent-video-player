# 01 — Redact sensitive references from errors and logs

Status: resolved

## Problem

`TorrentResolveFailed`, `fetch_limited_url` and librqbit add errors can carry
full magnet URIs (tracker passkeys) or HTTP(S) URLs with userinfo/query tokens
into notifications, persisted `error` fields and `tracing::error!` logs.

## Acceptance criteria

- [ ] `magnet:?...` in any message becomes `magnet:<redacted>`.
- [ ] URLs are shown without userinfo or query string.
- [ ] Applied centrally to `AppState::error` and persisted torrent errors.
- [ ] Unit tests cover magnet, credentialed URL and plain text untouched.
- [ ] Existing tests still pass.

## Comments

Resolved in Slice 7 implementation; covered by automated tests / docs verified in repo.
