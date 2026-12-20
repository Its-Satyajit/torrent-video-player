#!/usr/bin/env bash
# Build a macOS app bundle for Torrent Video Player.
#
# Links the system libmpv (Homebrew `mpv`); does not bundle mpv or codecs.
# See docs/PACKAGING.md. This script has not been run on macOS yet: it mirrors
# scripts/package-linux.sh, so expect to fix paths/signing the first time.
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
ARCH="$(uname -m)"
NAME="torrent-video-player-${VERSION}-macos-${ARCH}"
STAGE="dist/${NAME}"
APP="${STAGE}/Torrent Video Player.app"
BIN="target/release/torrent-video-player"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found; install Rust from https://rustup.rs" >&2
  exit 1
fi

if ! pkg-config --exists mpv 2>/dev/null && \
   [ ! -f /opt/homebrew/lib/libmpv.dylib ] && \
   [ ! -f /usr/local/lib/libmpv.dylib ]; then
  echo "warning: mpv not found via pkg-config or Homebrew lib dirs." >&2
  echo "warning: install it with 'brew install mpv' or the build will fail." >&2
fi

cargo build --release --locked

# Fail early instead of shipping a bundle that cannot resolve libmpv.
if otool -L "$BIN" | grep -q libmpv && ! otool -L "$BIN" | grep -qE '@(rpath|loader_path)'; then
  echo "warning: the binary links libmpv by absolute path ($(otool -L "$BIN" | grep libmpv | awk '{print $1}'))." >&2
  echo "warning: rewrite it to @rpath before distributing, or the app only runs on this machine:" >&2
  echo "warning:   install_name_tool -change <that path> @rpath/libmpv.dylib '$BIN'" >&2
fi

rm -rf "$STAGE"
mkdir -p "${APP}/Contents/MacOS" "${APP}/Contents/Resources/licenses"
install -m755 "$BIN" "${APP}/Contents/MacOS/torrent-video-player"
cp README.md LICENSE "${APP}/Contents/Resources/"
cp docs/PACKAGING.md docs/LICENSE-AUDIT.md "${APP}/Contents/Resources/"
cp assets/fonts/OFL.txt "${APP}/Contents/Resources/licenses/OFL-Geist.txt"
cp assets/licenses/gpui-icons-LICENSE.txt "${APP}/Contents/Resources/licenses/Lucide-ISC.txt"
cp assets/licenses/gpui-icons-MIT.txt "${APP}/Contents/Resources/licenses/Lucide-Feather-MIT.txt"

cat > "${APP}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Torrent Video Player</string>
  <key>CFBundleDisplayName</key>
  <string>Torrent Video Player</string>
  <key>CFBundleIdentifier</key>
  <string>dev.torrentvideoplayer.app</string>
  <key>CFBundleExecutable</key>
  <string>torrent-video-player</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSDocumentsFolderUsageDescription</key>
  <string>Torrent Video Player saves downloaded videos in your Downloads folder.</string>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key>
      <string>BitTorrent file</string>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>torrent</string>
      </array>
      <key>CFBundleTypeRole</key>
      <string>Viewer</string>
      <key>LSHandlerRank</key>
      <string>Alternate</string>
    </dict>
    <dict>
      <key>CFBundleTypeName</key>
      <string>Video</string>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>mp4</string>
        <string>m4v</string>
        <string>mkv</string>
        <string>webm</string>
        <string>mov</string>
      </array>
      <key>CFBundleTypeRole</key>
      <string>Viewer</string>
      <key>LSHandlerRank</key>
      <string>Alternate</string>
    </dict>
  </array>
</dict>
</plist>
EOF

# Ad-hoc signature so Gatekeeper lets a local build start. Distribution needs a
# Developer ID identity and notarization; replace the "-" below for that.
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "$APP" >/dev/null
  echo "signed $APP (ad-hoc)"
fi

tar -czf "dist/${NAME}.tar.gz" -C dist "$NAME"
echo "packaged dist/${NAME}.tar.gz"
echo "note: the bundle expects system libmpv; 'brew install mpv' on target machines."
