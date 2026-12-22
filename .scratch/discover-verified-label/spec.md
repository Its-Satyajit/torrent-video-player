# Label the confirmed result check icon

The confirmed result state in Discover was a lone green check icon, which is
ambiguous without text. Add a visible `Verified` label beside the icon.

## Design

- Keep the `search.result.N.state` component with the green CircleCheck icon.
- Add a visible `Verified` text label beside it (tooltip/accessible label
  `Verified: video detected`).
- Keep the row compact and existing tests/baselines updated.

## Acceptance criteria

1. Confirmed Discover rows show a check icon plus visible `Verified` text.
2. Row still fits at compact width and in the screenshot layout.
3. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
