# Icons and destructive-action safeguards

## Goal

Improve UI recognition and safety without redesigning existing screens:

- Add clear leading Lucide icons to text-labeled actions where they aid
  recognition, and tooltips + accessible names to icon-only controls.
- Require an explicit confirmation dialog before every destructive or
  hard-to-reverse action, with Cancel as the safe default and action-specific
  confirm labels. Permanent high-impact actions also require typing a
  confirmation word.

## Scope

- Shared widget primitives: `*_with_icon` button variants, `icon_only_button`,
  hover tooltips for icon buttons and player chrome, consistent 15 px icons.
- Icons applied to primary/operational actions across Home, Discover, Library,
  Downloads, History, Torrent details, Media details, Plugins, Settings, add
  video and notification actions; priority stepper uses Minus/Plus icons with
  descriptive accessible names.
- New `DestructiveAction` + modal `confirm.dialog` in `src/app.rs`, with
  Escape/Cancel handling, default safe focus, typed acknowledgement for
  permanent file deletion and backup restore.
- Wired destructive actions: torrent remove/delete, history entry remove/clear,
  media item remove/reset poster, provider key remove/cache clear, plugin
  remove/reset score, backup restore.
- Registry entries/docs/tests updated.

## Out of scope

- New screens, navigation changes, icon-library migration or player redesign.
- Changing the underlying coordinator behaviour of destructive commands.

## Acceptance criteria

- [x] Shared icon button primitives keep roles, labels, focus rings and debug IDs.
- [x] Icon-only controls have accessible names and tooltips.
- [x] Every destructive UI action goes through `confirm.dialog`; confirm and
      cancel are keyboard accessible; Escape closes the dialog.
- [x] Permanent actions require the typed word and show disabled confirm until
      matched.
- [x] Existing tests updated and new confirmation test added.
- [x] fmt, clippy and full test suite verified.
