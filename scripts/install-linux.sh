#!/usr/bin/env bash
# Install the latest Torrent Video Player release for Linux (x86_64 or aarch64).
#
# Usage:
#   ./install-linux.sh
#   TVP_VERSION=v0.1.0 ./install-linux.sh
#   TVP_INSTALL_DIR="$HOME/.local/bin" ./install-linux.sh
#
# The script downloads the release archive and SHA256SUMS from GitHub Releases,
# verifies the checksum, and installs a per-user copy without sudo.
set -euo pipefail

REPO="Its-Satyajit/torrent-video-player"
API="https://api.github.com/repos/${REPO}/releases/latest"
BIN_DIR="${TVP_INSTALL_DIR:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"

if [ "$(uname -s)" != "Linux" ]; then
  echo "error: this installer is for Linux; use install-windows.ps1 on Windows" >&2
  exit 1
fi

ARCH_RAW="$(uname -m)"
case "$ARCH_RAW" in
  x86_64|amd64) ARCH="x86_64" ;;
  aarch64|arm64) ARCH="aarch64" ;;
  *)
    echo "error: unsupported Linux architecture: $ARCH_RAW (supported: x86_64, aarch64)" >&2
    exit 1
    ;;
esac

for tool in curl tar sha256sum; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "error: required tool not found: $tool" >&2
    exit 1
  fi
done

TAG="${TVP_VERSION:-}"
if [ -z "$TAG" ]; then
  echo "Checking the latest GitHub release..."
  RELEASE_JSON="$(curl -fsSL -H 'Accept: application/vnd.github+json' -H "User-Agent: torrent-video-player-installer" "$API")"
  TAG="$(printf '%s' "$RELEASE_JSON" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
  if [ -z "$TAG" ]; then
    echo "error: could not read the latest release tag from GitHub" >&2
    exit 1
  fi
fi
case "$TAG" in
  v*) ;;
  *) TAG="v$TAG" ;;
esac
VERSION="${TAG#v}"
ASSET="torrent-video-player-${VERSION}-linux-${ARCH}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Downloading ${ASSET}..."
curl -fsSL "$BASE_URL/$ASSET" -o "$TMP/$ASSET"
curl -fsSL "$BASE_URL/SHA256SUMS" -o "$TMP/SHA256SUMS"

echo "Verifying checksum..."
if ! (cd "$TMP" && grep -E "[[:space:]]\*?${ASSET}$" SHA256SUMS | sha256sum -c - >/dev/null); then
  echo "error: checksum verification failed for $ASSET" >&2
  exit 1
fi

mkdir -p "$TMP/extract"
tar -xzf "$TMP/$ASSET" -C "$TMP/extract"
BIN_SOURCE="$(find "$TMP/extract" -type f -path '*/bin/torrent-video-player' -print -quit)"
if [ -z "$BIN_SOURCE" ]; then
  echo "error: release archive did not contain bin/torrent-video-player" >&2
  exit 1
fi
ROOT_SOURCE="$(cd "$(dirname "$BIN_SOURCE")/.." && pwd)"

if [ -x "$BIN_DIR/torrent-video-player" ]; then
  echo "Updating Torrent Video Player to ${VERSION}..."
else
  echo "Installing Torrent Video Player ${VERSION}..."
fi
mkdir -p "$BIN_DIR"
install -m755 "$BIN_SOURCE" "$BIN_DIR/.torrent-video-player.update"
mv -f "$BIN_DIR/.torrent-video-player.update" "$BIN_DIR/torrent-video-player"

if [ -d "$ROOT_SOURCE/share/icons/hicolor" ]; then
  mkdir -p "$DATA_DIR/icons"
  cp -R "$ROOT_SOURCE/share/icons/hicolor" "$DATA_DIR/icons/"
fi
if [ -d "$ROOT_SOURCE/share/applications" ]; then
  mkdir -p "$DATA_DIR/applications"
  DESKTOP_SOURCE="$ROOT_SOURCE/share/applications/torrent-video-player.desktop"
  if [ -f "$DESKTOP_SOURCE" ]; then
    sed "s|^Exec=torrent-video-player|Exec=$BIN_DIR/torrent-video-player|" \
      "$DESKTOP_SOURCE" > "$DATA_DIR/applications/torrent-video-player.desktop"
  fi
fi
if [ -d "$ROOT_SOURCE/share/licenses" ]; then
  mkdir -p "$DATA_DIR/doc/torrent-video-player/licenses"
  cp -R "$ROOT_SOURCE/share/licenses/." "$DATA_DIR/doc/torrent-video-player/licenses/"
fi
if [ -f "$ROOT_SOURCE/README.md" ]; then
  mkdir -p "$DATA_DIR/doc/torrent-video-player"
  cp "$ROOT_SOURCE/README.md" "$DATA_DIR/doc/torrent-video-player/README.md"
fi
if [ -f "$ROOT_SOURCE/LICENSE" ]; then
  cp "$ROOT_SOURCE/LICENSE" "$DATA_DIR/doc/torrent-video-player/LICENSE"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$DATA_DIR/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q "$DATA_DIR/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed torrent-video-player ${VERSION} to $BIN_DIR/torrent-video-player"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *)
    echo "Note: $BIN_DIR is not in your PATH."
    echo "      Add: export PATH=\"$BIN_DIR:\$PATH\""
    ;;
esac
echo "Run 'torrent-video-player' or launch it from your desktop menu."
