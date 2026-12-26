# First run

What a new user sees on a fresh install, in order. The reasoning and the
audit that produced this behaviour are in
[`../ux/ux-audit.md`](../ux/ux-audit.md); keyboard behaviour is in
[`../design/interactions.md`](../design/interactions.md).

## Empty starts lead with local video and a torrent

- **Home** shows a guided empty state that leads with `Open local video…` and
  then `Or add a torrent`, so the app explains itself without any torrent
  source configured.
- **Library** shows one empty state with two actions - `Add video` and
  `Discover` - rather than empty source sections.
- **Downloads** and **History** stay empty until there is something to show;
  they never display placeholder cards.

## Discover needs a plugin, and says so plainly

- Discover does not bundle, preconfigure, recommend or link to any search
  source. Without one it explains that no sources are connected and shows a
  single install-input example (`https://example.org/mysite.py`, plain text,
  not a link).
- The **Plugins** page carries the same example in its setup panel, so the
  first install does not require guessing what to paste.
- Download destination is shown in the Add Video dialog
  (`add_video.download_dir`) instead of only in Settings.

## Add Video validates before it acts

- The dialog leads with local-first copy, then an `Or add a torrent` section
  accepting a magnet link, a `.torrent` URL or a local `.torrent` file, with
  `Paste` and `Add`.
- Invalid or empty input reports the reason inline and keeps the dialog open;
  a valid add closes it and starts resolving.
- The compact top bar shows a labelled `+ Add` pill (tooltip `Add Video`) so the
  primary action is never an unlabeled icon.

## Single-video torrents explain what is happening

- A single-video torrent skips the selection screen, and the resolving card
  says so and offers Cancel, so the short wait never looks stuck.
- Torrent details has `Back to Downloads`; Downloads and Torrent details keep
  their selection state.

## Notifications, playback and returning

- Notifications appear where the action was taken, not in a far corner.
- The player can be left with a visible Back control; Escape closes a menu or
  panel first, then leaves fullscreen.
- Home's Continue Watching hero, Home history cards and History rows show
  cleaned titles with the raw filename as a secondary line.
- Player control tooltips include their shortcut keys, and a top-bar `?` opens
  the shortcut list (see [`../design/interactions.md`](../design/interactions.md)).

## Where values are stored

Settings → Downloads holds the download folder and simultaneous download
limit; Settings → Backup & Restore covers backups (`docs/BACKUP.md`); every
`SWARMIO_*` environment variable is in
[`../engineering/configuration.md`](../engineering/configuration.md).
