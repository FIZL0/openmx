#!/bin/bash
# R80: mean and spread (sd) per channel of ground patches of a nat01 race shot at the start-line pose
# (research/b87/pose.py), after research/b93/measure.sh. The shot is box-resized to the PS2's 640x448;
# patches are in those pixels and miss the HUD, rider, shadows and start gate (up or down).
#
# usage: bash research/r80/measure.sh SHOT.png
img="$1"
small="${img%.png}.640.png"
magick "$img" -filter box -resize '640x448!' "$small"
while read -r name w h x y; do
  [ -z "$name" ] && continue
  printf '%-12s ' "$name"
  magick "$small" -crop "${w}x${h}+${x}+${y}" +repage -format '%[fx:round(255*mean.r)],%[fx:round(255*mean.g)],%[fx:round(255*mean.b)]  sd %[fx:round(255*standard_deviation.r)],%[fx:round(255*standard_deviation.g)],%[fx:round(255*standard_deviation.b)]\n' info:
done <<'EOF'
dirt_far 100 8 390 145
dirt_mid_l 90 20 160 160
dirt_mid_r 100 20 420 160
dirt_near_l 80 18 50 245
dirt_near_r 90 30 440 265
EOF
