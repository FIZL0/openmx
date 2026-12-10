#!/bin/bash
# T46: today's original (T42) against openmx, all 11 Glamis poses.
#   bash journal/2026-12-10-T46-glamis-all-poses/compare.sh SHOTS WORK
# SHOTS holds NAME.openmx.png from shoot.sh. Prints whole-picture RMSE (0..1) and T35's align.py
# on a patch of bare ground per pose, clear of the HUD, plants and the rider (x y w h in 640x480;
# at least 12 px from every edge, as align.py shifts by up to 12 px).
D=$1
W=$2
O=/home/rycs/repos/openmx-mods/out/accuracy/nat03-2026-12-10
A=$(dirname "$0")/../2026-12-10-T35-glamis-side-by-side/align.py
crop() {
  case $1 in
    centre-n) echo "170 260 290 200" ;;
    centre-e) echo "170 300 220 130" ;;
    centre-s|centre-w) echo "160 150 320 140" ;;
    overview) echo "170 300 190 70" ;;
    ridge) echo "170 360 290 100" ;;
    lm-bleacher_small) echo "170 320 290 140" ;;
    lm-bleacher_long) echo "170 310 290 150" ;;
    lm-billboard_fullbore_05) echo "170 330 290 130" ;;
    start|live) echo "20 240 180 70" ;;
  esac
}
for f in "$D"/*.openmx.png; do
  name=$(basename "$f" .openmx.png)
  r=$(magick compare -metric RMSE \( "$O/$name.original.png" -resize 640x480! \) "$f" null: 2>&1)
  magick "$O/$name.original.png" -resize 640x480! -colorspace gray -depth 8 "gray:$W/$name.orig.gray"
  magick "$f" -colorspace gray -depth 8 "gray:$W/$name.port.gray"
  c=$(crop "$name")
  echo "$name rmse $r crop $c: $(python3 -I "$A" "$W/$name.orig.gray" "$W/$name.port.gray" $c | tr '\n' ' ')"
done
