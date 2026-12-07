#!/bin/bash
# B93/B94: mean and spread (sd) per channel of named patches of an sx24 race shot at the start-line
# pose (research/b87/pose.py). The shot is first box-resized to the PS2's 640x448, so a PCSX2 shot at
# display size and a port shot at any size are measured on the same grid. Patches are in 640x448 pixels.
#
# crowd_up_c reaches down into the upper tier's bright seat edge (rows 66-74), so its sd is mostly that
# edge, not speckle (B100); crowd_up_in is the same width over the crowd alone.
#
# usage: research/b93/measure.sh SHOT.png
img="$1"
small="${img%.png}.640.png"
magick "$img" -filter box -resize '640x448!' "$small"
while read -r name w h x y; do
  [ -z "$name" ] && continue
  printf '%-12s ' "$name"
  magick "$small" -crop "${w}x${h}+${x}+${y}" +repage -format '%[fx:round(255*mean.r)],%[fx:round(255*mean.g)],%[fx:round(255*mean.b)]  sd %[fx:round(255*standard_deviation.r)],%[fx:round(255*standard_deviation.g)],%[fx:round(255*standard_deviation.b)]\n' info:
done <<'EOF'
dirt_mid_l 100 25 60 170
dirt_mid_r 100 25 440 170
dirt_near_l 90 30 150 260
dirt_near_r 70 30 400 260
dirt_far 100 8 340 128
crowd_low_l 100 10 10 92
crowd_low_c 60 12 335 92
crowd_up_c 140 12 250 60
crowd_up_in 140 12 250 53
EOF
# R82: crowd_up_c's 140 columns at other heights, as red y:sd/mean. up_y is its 140x12 patch moved to
# start at row y (B93b's "rows y=64 and 68"); rows is one row at a time, across the seat edge.
strip() {
  printf '%-12s' "$1"
  h="$2"
  shift 2
  for y in "$@"; do
    magick "$small" -crop "140x${h}+250+${y}" +repage -format "%[fx:round(255*standard_deviation.r)]/%[fx:round(255*mean.r)]" info:- | { read -r v; printf ' %s:%s' "$y" "$v"; }
  done
  echo
}
strip up_y 12 52 56 60 64 68
strip rows 1 60 61 62 63 64 65 66 67 68 69 70 71 72
