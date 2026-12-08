#!/bin/bash
# K89: mean RGB of B107's free09 ground patches (640x448 boxes) in a shot at B107's pose, box-resized
# to 640x448 first, as research/b93/measure.sh does for sx24.
# usage: measure_free09.sh SHOT.png
img="$1"
small="${img%.png}.640.png"
magick "$img" -filter box -resize '640x448!' "$small"
while read -r name w h x y; do
  [ -z "$name" ] && continue
  printf '%-8s ' "$name"
  magick "$small" -crop "${w}x${h}+${x}+${y}" +repage -format '%[fx:round(255*mean.r)],%[fx:round(255*mean.g)],%[fx:round(255*mean.b)]\n' info:
done <<'EOF'
near_l 60 40 20 260
near_r 80 30 460 260
mid_r 100 20 420 190
mid_l 80 20 120 215
bank_l 60 15 40 165
EOF
