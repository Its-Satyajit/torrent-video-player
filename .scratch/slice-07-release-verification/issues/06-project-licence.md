# 06 — Record project licence decision

Status: resolved

## Acceptance criteria

- [x] Project licence chosen and recorded in LICENSE, Cargo.toml, README,
      LICENSE-AUDIT and ADR 0004.
- [x] Release archive includes LICENSE.

## Comments

User chose GPL-2.0-or-later. Added `LICENSE` (GPLv2 text with or-later terms),
`Cargo.toml` `license = "GPL-2.0-or-later"`, README licence section, updated
`docs/LICENSE-AUDIT.md`, ADR 0004, `docs/PACKAGING.md` and
`scripts/package-linux.sh` to include `LICENSE` in the release archive.
