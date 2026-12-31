#!/usr/bin/env bash
# Draw the app's icon: one moment of its backdrop on a rounded square, laid
# out as macOS does it. Writes assets/icon.icns, icon-512.png and
# icon-256.png, which are checked in, so this is only for a new icon.
#
#   apps/morph-lab/scripts/make_icon.sh [SECONDS] [HUE]
#
# It needs ImageMagick, and iconutil (macOS) for the .icns.

set -euo pipefail
cd "$(dirname "$0")/.."

seconds="${1:-20}"
hue="${2:-0}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

command -v magick >/dev/null || { echo "make_icon: ImageMagick is needed" >&2; exit 1; }

cargo run --release --quiet --example icon -- 1500 "$seconds" "$hue" >"$work/scene.ppm"

# the square is 824 of 1024 pixels, with its corners at 185 and a soft shadow
magick "$work/scene.ppm" -gravity center -crop 1180x1180+0+10 +repage -resize 824x824 "$work/square.png"
magick -size 824x824 xc:black -fill white -draw "roundrectangle 0,0 823,823 185,185" "$work/mask.png"
magick "$work/square.png" "$work/mask.png" -alpha off -compose CopyOpacity -composite \
  -compose Over -fill none -stroke "rgba(255,255,255,0.22)" -strokewidth 3 \
  -draw "roundrectangle 1.5,1.5 821.5,821.5 184,184" "$work/tile.png"
magick "$work/tile.png" \( +clone -background black -shadow 45x14+0+12 \) +swap \
  -background none -layers merge +repage -gravity center -extent 1024x1024 "$work/icon.png"

for size in 512 256; do
  magick "$work/icon.png" -resize "${size}x${size}" -strip "assets/icon-$size.png"
done

if command -v iconutil >/dev/null; then
  set="$work/icon.iconset"
  mkdir "$set"
  for size in 16 32 128 256 512; do
    magick "$work/icon.png" -resize "${size}x${size}" -strip "$set/icon_${size}x${size}.png"
    twice=$((size * 2))
    magick "$work/icon.png" -resize "${twice}x${twice}" -strip "$set/icon_${size}x${size}@2x.png"
  done
  iconutil --convert icns --output assets/icon.icns "$set"
else
  echo "make_icon: no iconutil here, assets/icon.icns is left as it was" >&2
fi
ls -l assets
