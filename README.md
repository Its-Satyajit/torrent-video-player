<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/icons/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/icons/logo-light.svg">
    <img src="assets/icons/logo-light.svg" alt="Swarmio" width="420">
  </picture>
</p>

# Swarmio

Swarmio is a free, open-source BitTorrent video player for Linux and Windows. It
lets you stream video from magnet links and `.torrent` files while the download
is still running. Playback uses libmpv in the same app, with no external player.

Built with Rust, GPUI, librqbit and libmpv.

[Download](https://github.com/Its-Satyajit/swarmio/releases/latest) ·
[Report a bug](https://github.com/Its-Satyajit/swarmio/issues) ·
[Documentation](docs/README.md)

![Swarmio home screen](assets/screenshots/home.png)

## Download and install

### Linux x86_64 and aarch64

```sh
curl -fsSL -o /tmp/install-linux.sh \
  https://github.com/Its-Satyajit/swarmio/releases/latest/download/install-linux.sh
bash /tmp/install-linux.sh
```

The script downloads the latest release, verifies `SHA256SUMS` and installs to
`~/.local/bin` with desktop shortcuts under `~/.local/share`. Run it again to
update. No sudo is required.

### Windows x86_64

```powershell
$installer = "$env:TEMP\install-windows.ps1"
Invoke-WebRequest -UseBasicParsing `
  -Uri "https://github.com/Its-Satyajit/swarmio/releases/latest/download/install-windows.ps1" `
  -OutFile $installer
powershell -ExecutionPolicy Bypass -File $installer
```

The script installs to `%LOCALAPPDATA%\Programs\Swarmio` and creates a Start
Menu shortcut. Close Swarmio before running the installer for an update.

You can also download the portable ZIP or Linux archive from
[GitHub Releases](https://github.com/Its-Satyajit/swarmio/releases). On Windows,
keep `swarmio.exe` and `libmpv-2.dll` in the same folder.

Windows builds are not code signed, so SmartScreen or Microsoft Defender may
show a warning. Verify `SHA256SUMS` before running the executable.

## Screenshots

| Library | Discover |
| --- | --- |
| ![Swarmio library](assets/screenshots/library.png) | ![Swarmio discover search](assets/screenshots/discover.png) |

| Downloads | History |
| --- | --- |
| ![Swarmio downloads](assets/screenshots/downloads.png) | ![Swarmio watch history](assets/screenshots/history.png) |

| Player | Settings |
| --- | --- |
| ![Swarmio video player](assets/screenshots/player.png) | ![Swarmio settings](assets/screenshots/settings.png) |

| Plugins | Torrent details |
| --- | --- |
| ![Swarmio search plugins](assets/screenshots/plugins.png) | ![Swarmio torrent details](assets/screenshots/torrent-details.png) |

## Features

- Stream torrent video while downloading and seek into missing pieces.
- Add magnet links, `.torrent` files and HTTP(S) torrent URLs.
- Select video files from multi-file torrents.
- Manage download priority while watching and resume paused downloads later.
- Discover torrents through qBittorrent search plugins with metadata checks.
- Organize movies, TV shows and other videos in a poster library.
- Handle embedded and external subtitles, audio tracks and playback speed.
- Clean up completed downloads only after ownership and fingerprint checks.
- Back up and restore the library, plugins and settings.
- Check GitHub Releases automatically and install staged updates on restart.

## How it works

Swarmio uses librqbit for peer-to-peer downloads and libmpv for playback. The
player can start before the full file arrives, and download priority follows the
video being watched. The media layer classifies torrent files, finds artwork,
attaches subtitles and stores metadata without touching your files.

See [`docs/engineering/architecture.md`](docs/engineering/architecture.md) for
the module layout and [`docs/product/features/media.md`](docs/product/features/media.md)
for media handling.

## Build from source

Requirements: Rust stable, libmpv and the system packages listed in
[`docs/getting-started/installation.md`](docs/getting-started/installation.md).

```sh
cargo build --release --locked
cargo test
cargo fmt --check && cargo clippy --tests
```

Package scripts:

```sh
./scripts/package-linux.sh
./scripts/package-windows.ps1
```

## Documentation

- [Installation](docs/getting-started/installation.md)
- [Packaging](docs/PACKAGING.md)
- [Testing](docs/engineering/testing.md)
- [Architecture](docs/engineering/architecture.md)
- [Media handling](docs/product/features/media.md)
- [Search plugins](docs/product/features/search-plugins.md)
- [Backup and restore](docs/BACKUP.md)
- [Full documentation index](docs/README.md)

## Licence

Swarmio is free software licensed under the GNU General Public License, version
2 or any later version (`GPL-2.0-or-later`). See [`LICENSE`](LICENSE).
