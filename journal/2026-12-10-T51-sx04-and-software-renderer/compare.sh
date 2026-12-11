#!/bin/bash
# T51: the original against openmx, one track and one renderer.
#   bash journal/2026-12-10-T51-sx04-and-software-renderer/compare.sh TRACK ORIG SHOTS WORK
# TRACK sx04 or nat03; ORIG holds NAME.original.png; SHOTS holds NAME.openmx.png from shoot.sh.
# Prints whole-picture RMSE (0..1) and align.py on a patch of bare ground per pose, clear of the
# HUD, props and the rider (x y w h in 640x480; at least 12 px from every edge). SX04's old-rule
# column is the port's patch scaled 0.25x (old 56 ft repeat against 14 ft); Glamis's 1.78x (T35).
T=$1
O=$2
D=$3
W=$4
A=$(dirname "$0")/align.py
mkdir -p "$W"
crop() {
  case $T-$1 in
    sx04-start|sx04-live) echo "20 340 200 120" ;;
    sx04-centre-n) echo "40 260 400 200" ;;
    sx04-centre-e|sx04-overview) echo "40 330 400 130" ;;
    sx04-centre-s) echo "160 340 300 120" ;;
    sx04-centre-w) echo "40 390 400 70" ;;
    sx04-ridge) echo "40 350 400 110" ;;
    sx04-lm-crowd01_sx04) echo "40 280 400 180" ;;
    sx04-lm-thqsxgate) echo "40 300 400 160" ;;
    sx04-lm-leaderlight1) echo "100 330 340 130" ;;
    nat03-centre-n) echo "170 260 290 200" ;;
    nat03-centre-e) echo "170 300 220 130" ;;
    nat03-centre-s|nat03-centre-w) echo "160 150 320 140" ;;
    nat03-overview) echo "170 300 190 70" ;;
    nat03-ridge) echo "170 360 290 100" ;;
    nat03-lm-bleacher_small) echo "170 320 290 140" ;;
    nat03-lm-bleacher_long) echo "170 310 290 150" ;;
    nat03-lm-billboard_fullbore_05) echo "170 330 290 130" ;;
    nat03-start|nat03-live) echo "20 240 180 70" ;;
  esac
}
case $T in
  sx04) s=0.25 ;;
  *) s=1.7777778 ;;
esac
for f in "$D"/*.openmx.png; do
  name=$(basename "$f" .openmx.png)
  r=$(magick compare -metric RMSE \( "$O/$name.original.png" -resize 640x480! \) "$f" null: 2>&1)
  magick "$O/$name.original.png" -resize 640x480! -colorspace gray -depth 8 "gray:$W/$name.orig.gray"
  magick "$f" -colorspace gray -depth 8 "gray:$W/$name.port.gray"
  c=$(crop "$name")
  echo "$name rmse $r crop $c: $(python3 -I "$A" "$W/$name.orig.gray" "$W/$name.port.gray" $c $s | tr '\n' ' ')"
done
