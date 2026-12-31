#!/usr/bin/env bash
# Export the full and short logos as transparent PNGs using Inkscape.

set -euo pipefail

logos=$(cd "$(dirname "${BASH_SOURCE[0]}")/../assets/logos" && pwd)

full="${logos}/stuff-logo"
inkscape "${full}.svg" \
    --export-area-page \
    --export-width=256 \
    --export-filename="${full}-256x108.png"

short="${logos}/stuff-logo-short"
for size in 256 64 32; do
    inkscape "${short}.svg" \
        --export-area-page \
        --export-width="${size}" \
        --export-height="${size}" \
        --export-filename="${short}-${size}x${size}.png"
done
