#!/usr/bin/env bash
# Regenerate the shipped icon set (assets/icons/hicolor/**.png and the Windows
# .ico files) from the master SVGs in assets/icons.
#
# 16/24 px render from the two-piece "simple" masters, larger sizes from the
# three-piece masters; the scalable hicolor entries are the master SVGs.
# Run this after editing any master SVG so the packaged icons stay in step.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v rsvg-convert >/dev/null || { echo "rsvg-convert (librsvg) is required" >&2; exit 1; }
command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 1; }

for theme in "" -dark; do
  name="swarmio${theme}"
  for size in 16 24; do
    rsvg-convert -w "$size" -h "$size" "assets/icons/app-icon-simple${theme}.svg" \
      -o "assets/icons/hicolor/${size}x${size}/apps/${name}.png"
  done
  for size in 32 48 64 128 256 512; do
    rsvg-convert -w "$size" -h "$size" "assets/icons/app-icon${theme}.svg" \
      -o "assets/icons/hicolor/${size}x${size}/apps/${name}.png"
  done
  cp "assets/icons/app-icon${theme}.svg" "assets/icons/hicolor/scalable/apps/${name}.svg"
done

# The .ico keeps one PNG entry per size (same layout the file has always had).
python3 - assets/icons <<'PY'
import struct, sys
root = sys.argv[1]
sizes = [16, 24, 32, 48, 64, 128, 256]
for theme in ("", "-dark"):
    entries = []
    for size in sizes:
        png = open(f"{root}/hicolor/{size}x{size}/apps/swarmio{theme}.png", "rb").read()
        entries.append((size, png))
    head = 6 + 16 * len(entries)
    out = [struct.pack("<HHH", 0, 1, len(entries))]
    offset = head
    for size, png in entries:
        side = 0 if size == 256 else size
        out.append(struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(png), offset))
        offset += len(png)
    out.extend(png for _, png in entries)
    open(f"{root}/swarmio{theme}.ico", "wb").write(b"".join(out))
PY

echo "Regenerated assets/icons/hicolor and assets/icons/swarmio*.ico"
