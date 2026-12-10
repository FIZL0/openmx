#!/bin/bash
# T42: today's shots of the original against another set (the 2026-10-22 originals, or openmx's).
#   bash journal/2026-12-10-T42-glamis-original-reshot/compare.sh NEW_DIR OLD_DIR OLD_SUFFIX WORK
# NEW_DIR/NAME.original.png against OLD_DIR/NAME.OLD_SUFFIX.png for every pose: whole-picture RMSE
# (magick compare, 0..1), and for centre-s and centre-w T35's align.py on the dune face.
N=$1
O=$2
S=$3
W=$4
J=$(dirname "$0")
A=$J/../2026-12-10-T35-glamis-side-by-side/align.py
for f in "$N"/*.original.png; do
  name=$(basename "$f" .original.png)
  [ -f "$O/$name.$S.png" ] || continue
  r=$(magick compare -metric RMSE \( "$f" -resize 640x480! \) \( "$O/$name.$S.png" -resize 640x480! \) null: 2>&1)
  echo "$name rmse $r"
done
for name in centre-s centre-w; do
  magick "$N/$name.original.png" -resize 640x480! -colorspace gray -depth 8 "gray:$W/$name.new.gray"
  magick "$O/$name.$S.png" -resize 640x480! -colorspace gray -depth 8 "gray:$W/$name.old.gray"
  # The dune face under the horizon, above the HUD's compass and speedometer (openmx shoots no HUD).
  for crop in "160 150 320 140" "160 150 160 140" "320 150 160 140"; do
    echo "$name crop $crop: $(python3 -I "$A" "$W/$name.new.gray" "$W/$name.old.gray" $crop | tr '\n' ' ')"
  done
done
