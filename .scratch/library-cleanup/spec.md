# One-click Home and Library cleanup

Add a Settings action that clears the Home and Library content in one click,
without deleting downloaded files on disk.

## Problems

- Importing a large misclassified torrent can flood Home and Library with
  hundreds of cards, and removing each entry one by one is tedious.
- Clearing history alone leaves media items and torrent rows in Home/Library.

## Design

- Settings → Backup & Restore gets a destructive `Clear library…` row
  (`settings.clear_library`), discoverable from Settings search via
  `clear`, `cleanup`, `reset`, `delete all`, `episodes`, etc.
- Confirmation dialog (`DestructiveAction::ClearLibrary`) shows exact counts of
  media items, history entries and torrents to remove, states that downloaded
  files stay on disk, and confirms with `Clear Home and Library`.
- `Command::ClearLibrary` stops playback, cancels pending resolutions, removes
  torrent handles without deleting files, clears in-memory media/history/
  torrents, and persists the wipe with `clear_media_items`, `clear_torrents`
  and `clear_history`.
- A notification reports that Home and Library were cleared and files kept.

## Acceptance criteria

1. Clicking `Clear library…` then confirming removes all media items, history
   and torrent rows from Home and Library, and they stay gone after restart.
2. Local/downloaded files on disk are untouched.
3. Home and Library show their empty states after clearing.
4. Settings search finds the action, and existing Backup & Restore behavior is
   unchanged.
