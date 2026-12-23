# Components

Project-owned primitives live in [`src/ui/widgets.rs`](../../src/ui/widgets.rs)
and [`src/ui/components.rs`](../../src/ui/components.rs): buttons, icon buttons,
tabs, switches, search field, section headings, cards, progress, dialogs,
popovers and the focus ring. The component registry used by the UI tests and
the debug snapshot (`src/ui/component_registry.rs`) names every one of them.

Conventions that apply to every component:

- Dialogs and player popovers carry a close (X) button in the header's top-right
  corner, alongside Escape closing them.
- Focus is visible on every control and follows the rules in
  [accessibility.md](accessibility.md); keyboard behaviour is listed in
  [interactions.md](interactions.md).
- Design tokens, spacing and layout rules are in
  [principles.md](principles.md).

<!-- migrated from docs/UI_DESIGN.md -->
