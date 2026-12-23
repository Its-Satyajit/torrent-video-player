# Backup and restore

Torrent Video Player saves everything that cannot be re-downloaded into a
single portable file. Downloaded videos are deliberately excluded — they are
large and can be fetched again.

## What goes into a backup

`.tvpbackup` is a zip archive with a JSON manifest:

| Entry | Contents |
|---|---|
| `manifest.json` | Format version, app name and version, database schema version, creation time, download directory, counts, plugin names and the entry list |
| `library.sqlite3` | Consistent snapshot of the library (`VACUUM INTO`), including settings, torrents, playback history, media items, items' corrections, cached inspections and plugin reliability scores |
| `plugins/<engine>.py` | Installed qBittorrent search plugins, verbatim |
| `artwork/<file>` | Downloaded posters and artwork |
| `torrent-state/<file>` | Torrent session file, tracker cache, `.torrent` files and `.bitv` resume data |

Never included: `providers.json` (third-party API keys and keyless provider opt-in flags stay on this device),
`thumbnails/` (regenerated on demand), `search/work/`,
`search/torrents/` (the hand-off fetch cache), `search/plugin-home/` (plugin
caches), `debug/`, `app.log`,
`library.sqlite3-wal` / `-shm` (folded into the snapshot) and the download
directory.

## Backing up

**Settings → Data → Back up library…** opens the platform save dialog with a
timestamped file name (`torrent-video-player-YYYYMMDD-HHMM.tvpbackup`). The
snapshot is taken from a running app without stopping playback, and the
notification reports how many torrents, media items and plugins were saved.
A missing `.tvpbackup` extension is added automatically.

Backups are ordinary zip files: copy them to another disk or a cloud drive.

## Restoring

**Settings → Data → Restore from backup…** opens a file picker and:

1. validates the manifest — wrong app, unknown format or a library schema
   newer than this build is rejected **before** anything is touched;
2. writes `pre-restore-<timestamp>.tvpbackup` next to the chosen file, so a
   restore can itself be undone;
3. extracts into `.restore-staging/` inside the data directory;
4. replaces the database (and removes the stale WAL/SHM), the plugin sources,
   `artwork/` and `torrent-state/`;
5. asks you to restart the app so every subsystem loads the restored state.

Restoring **replaces** rather than merges: plugins and settings come back
exactly as they were backed up (including disabled plugins), and library
entries added after the backup are gone. The pre-restore snapshot from step 2
is the undo.

Plugins are executable Python, so treat a `.tvpbackup` like a programme you
were given: only restore files from a source you trust. Restored plugins load
on the next search or capability check, not during the restore itself.

## Notes

- Torrents come back with their resume data; files that are no longer in the
  download directory are re-checked (and shown as missing) rather than
  deleted from the library.
- Restoring while downloads are running stops them: the app must restart and
  picks transfers up from the restored `torrent-state/`.
- Plugin reliability scores travel with the library; use **Reset score** on
  the Plugins screen after restoring onto very different hardware or network.
