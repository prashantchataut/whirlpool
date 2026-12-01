#!/usr/bin/env bash
# Renders the v4.5 verification screenshots on any Linux box: Xvfb + software GL, no Windows needed.
# Usage: scripts/render-v45.sh   (from the repo root; builds tools/qs-preview first)
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=screenshots
TMP=$(mktemp -d)
mkdir -p "$OUT"
( cd tools/qs-preview && cargo build --release )
BIN=tools/qs-preview/target/release/qs-preview
if ! pgrep -x Xvfb >/dev/null; then
  Xvfb :99 -screen 0 1440x900x24 >/dev/null 2>&1 &
  sleep 2
fi
export DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1
shot() { timeout 120 "$BIN" --scene "$1" --out "$TMP/$1.png" >/dev/null 2>&1 || { echo "scene $1 failed"; exit 1; }; }
for s in settings settings-island hud island-idle island-charging island-aurora island-wifi island-bt island-expanded desktop; do
  shot "$s"
done
jpg() { convert "$TMP/$1.png" -quality 92 "$OUT/$2"; }
jpg settings v45-01-settings-wallpapers-live.jpg
jpg settings-island v45-02-settings-dynamic-island.jpg
jpg hud v45-03-adaptive-volume-brightness-hud.jpg
jpg desktop v45-05-bottom-bar-and-quick-settings.jpg
# Island states: crop the island out of each 1440x900 frame and stack them on the wallpaper.
i=0
for s in island-idle island-charging island-wifi island-bt island-expanded; do
  convert "$TMP/$s.png" -crop 760x370+340+60 +repage -fill white -font DejaVu-Sans -pointsize 15 \
    -gravity south -undercolor '#00000088' -annotate +0+6 " ${s#island-} " "$TMP/c$i.png"
  i=$((i+1))
done
convert "$TMP/island-aurora.png" -crop 760x370+340+60 +repage -fill white -font DejaVu-Sans -pointsize 15 \
    -gravity south -undercolor '#00000088' -annotate +0+6 " charging · aurora " "$TMP/c5.png"
convert -background '#141118' \( "$TMP"/c0.png "$TMP"/c1.png +append \) \( "$TMP"/c5.png "$TMP"/c2.png +append \) \
  \( "$TMP"/c3.png "$TMP"/c4.png +append \) -append -quality 92 "$OUT/v45-04-dynamic-island-states.jpg"
echo done
