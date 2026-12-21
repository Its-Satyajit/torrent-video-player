# 02 — Match provenance, alternate titles and anime numbering

Status: done

## Scope

- `AlternateTitle`, `MatchEvidence`; shared candidate scoring across all
  metadata providers (alternates, year, kind, season hints).
- `MediaItem.metadata_provenance` with serde default; merge preserves it;
  coordinator records supplied fields, evidence and external ids without
  overwriting user corrections; episode title applied only for matching
  episode.

## Comments

Implemented `AlternateTitle`, `MatchEvidence`, shared `evaluate_candidate` (alternate titles, year, season hints, confidence), `ExternalMatch` matched title/field/external ids, `MediaItem.metadata_provenance` (serde default, preserved on merge), coordinator supplied-field tracking that never overwrites user corrections and scopes episode titles to the matching episode, and details-dialog provenance line. Unit tests cover legacy JSON without provenance, merge preservation, user-correction precedence, episode-title scoping, and alternate/season scoring. Full `cargo test --locked` passed.
