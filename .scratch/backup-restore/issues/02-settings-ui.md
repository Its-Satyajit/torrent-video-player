# Settings → Data: back up and restore

Status: implemented and verified

## Requirement

A Settings group with **Back up library…** (`prompt_for_new_path`) and
**Restore from backup…** (`prompt_for_paths`), showing the outcome (entries and
size). Restore restarts the app.

## Acceptance

- Both buttons work with stable ids (`settings.backup.create`,
  `settings.backup.restore`) and report errors through the existing notice path.
- After a restore the app restarts and shows the restored library.

## Comments

2026-12-19: Settings → **Data** (`settings.category.data`,
`settings.section.data`) with `settings.backup.create` (`prompt_for_new_path`,
suggested `torrent-video-player-YYYYMMDD-HHMM.tvpbackup`) and
`settings.backup.restore` (`prompt_for_paths`). Commands
`BackupCreate`/`BackupRestore` report through the notification row; a missing
extension is appended; restore writes `pre-restore-<stamp>.tvpbackup` first and
asks for a restart. Live UI: both buttons render on screen at 1100×760.
