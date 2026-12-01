#!/usr/bin/env bash
# Renders the v4.7 verification screenshots from the merged v4.7.0 code: Xvfb + software GL, no Windows needed.
# Usage: scripts/render-v47.sh   (from the repo root; builds tools/qs-preview first)
# CI: .github/workflows/render-v47.yml runs this on ubuntu-latest and commits the result to the branch.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=screenshots
TMP=$(mktemp -d)
mkdir -p "$OUT"
( cd tools/qs-preview && cargo build --release -j1 )
BIN=tools/qs-preview/target/release/qs-preview
if ! pgrep -x Xvfb >/dev/null; then
  Xvfb :99 -screen 0 1440x900x24 >/dev/null 2>&1 &
  sleep 2
fi
export DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1
shot() {
  if ! timeout 120 "$BIN" --scene "$1" --out "$TMP/$1.png" > "$TMP/$1.log" 2>&1; then
    echo "scene $1 failed; output:"
    tail -12 "$TMP/$1.log"
    exit 1
  fi
}
for s in settings settings-island hud island-idle island-charging island-aurora island-wifi island-bt island-expanded desktop; do
  shot "$s"
done
jpg() { convert "$TMP/$1.png" -quality 92 "$OUT/$2"; }
jpg desktop v47-02-bottom-bar-and-quick-settings.jpg
jpg settings v47-03-whirlpool-settings-app.jpg

label() { # file text out
  convert "$1" -fill white -font DejaVu-Sans -pointsize 15 -gravity south \
    -undercolor '#00000088' -annotate +0+6 " $2 " "$3"
}
# The 228x38 volume and brightness pill at 1:1 from the top-centre slot, enlarged 1.6x to read.
convert "$TMP/hud.png" -crop 560x120+440+0 +repage -filter Lanczos -resize 160% "$TMP/hud-crop.png"
label "$TMP/hud-crop.png" "volume + brightness pill HUD 228x38 (auto-closes after 1.5 s)" "$TMP/c-hud.png"
i=0
for s in island-idle island-charging island-aurora island-wifi island-bt island-expanded; do
  convert "$TMP/$s.png" -crop 760x370+340+60 +repage "$TMP/raw$i.png"
  label "$TMP/raw$i.png" "${s#island-}" "$TMP/c$i.png"
  i=$((i+1))
done
convert -background '#141118' \
  "$TMP/c-hud.png" \
  \( "$TMP/c0.png" "$TMP/c1.png" +append \) \
  \( "$TMP/c2.png" "$TMP/c3.png" +append \) \
  \( "$TMP/c4.png" "$TMP/c5.png" +append \) \
  -gravity center -append -quality 92 "$OUT/v47-01-unified-notch-island-states.jpg"
echo done

# v4.7.0 render, Linux only; exercises the island Now Playing card among the scenes. (render diagnostics v5)
