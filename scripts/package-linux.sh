#!/usr/bin/env bash
# Build a Linux release archive for Torrent Video Player.
# Links system libmpv; does not bundle mpv or codecs. See docs/PACKAGING.md.
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
ARCH="$(uname -m)"
NAME="torrent-video-player-${VERSION}-linux-${ARCH}"
STAGE="dist/${NAME}"

if ! (ldconfig -p 2>/dev/null || true) | grep -q 'libmpv\.so'; then
  echo "warning: libmpv.so not found via ldconfig; the packaged binary needs system libmpv at runtime" >&2
fi

cargo build --release --locked

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/share/applications" "$STAGE/share/licenses" "$STAGE/docs"
install -m755 target/release/torrent-video-player "$STAGE/bin/torrent-video-player"
cp README.md "$STAGE/README.md"
cp LICENSE "$STAGE/LICENSE"
cp docs/PACKAGING.md docs/LICENSE-AUDIT.md "$STAGE/docs/"
cp assets/fonts/OFL.txt "$STAGE/share/licenses/OFL-Geist.txt"
cp assets/licenses/gpui-icons-LICENSE.txt "$STAGE/share/licenses/Lucide-ISC.txt"
cp assets/licenses/gpui-icons-MIT.txt "$STAGE/share/licenses/Lucide-Feather-MIT.txt"

cat > "$STAGE/share/applications/torrent-video-player.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Torrent Video Player
Comment=Stream and play video from BitTorrent
Exec=torrent-video-player %f
Terminal=false
Categories=AudioVideo;Video;Player;
MimeType=application/x-bittorrent;
Icon=torrent-video-player
EOF

# Install icons into the hicolor theme so the desktop entry resolves Icon=.
# The -dark variant is the inverted pair for dark desktops and themes.
for name in torrent-video-player torrent-video-player-dark; do
  for size in 16 24 32 48 64 128 256 512; do
    install -d "$STAGE/share/icons/hicolor/${size}x${size}/apps"
    install -m644 "assets/icons/hicolor/${size}x${size}/apps/${name}.png" \
      "$STAGE/share/icons/hicolor/${size}x${size}/apps/${name}.png"
  done
  install -d "$STAGE/share/icons/hicolor/scalable/apps"
  install -m644 "assets/icons/hicolor/scalable/apps/${name}.svg" \
    "$STAGE/share/icons/hicolor/scalable/apps/${name}.svg"
done

tar -czf "dist/${NAME}.tar.gz" -C dist "$NAME"
echo "Created dist/${NAME}.tar.gz"
