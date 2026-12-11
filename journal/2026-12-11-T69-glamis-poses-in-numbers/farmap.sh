#!/bin/bash
# T69: where the port's GPU shot (original plant flags) is far off the original, per pose.
# One row per pose: the original | GPU original plants | white where a channel is off by more than
# 40 (posestat.py's "far off", on the same 160x75 shrink of the top band, shown at 320x150).
# usage: bash farmap.sh ORIGINAL_DIR SHOT_DIR OUT.jpg
O=$1
S=$2
OUT=$3
T=$(mktemp -d)
trap 'rm -r "$T"' EXIT
for p in start centre-n centre-s centre-w overview ridge lm-bleacher_small lm-bleacher_long lm-billboard_fullbore_05 live; do
  magick "$O/$p.original.png" -resize '640x480!' -crop 640x300+0+0 +repage -resize '160x75!' "$T/$p.o.png"
  magick "$S/$p.gpu-orig.png" -crop 640x300+0+0 +repage -resize '160x75!' "$T/$p.g.png"
  magick "$T/$p.o.png" "$T/$p.g.png" -compose difference -composite -separate -evaluate-sequence max \
    -threshold 15.7% "$T/$p.m.png"
  magick "$T/$p.o.png" "$T/$p.g.png" "$T/$p.m.png" -filter point -resize 320x150 +append \
    -background black -gravity west -splice 150x0 -font /usr/share/fonts/noto/NotoSans-Regular.ttf -pointsize 16 -fill white -annotate +4+0 "$p" "$T/$p.row.png"
done
magick "$T"/start.row.png "$T"/centre-n.row.png "$T"/centre-s.row.png "$T"/centre-w.row.png \
  "$T"/overview.row.png "$T"/ridge.row.png "$T"/lm-bleacher_small.row.png \
  "$T"/lm-bleacher_long.row.png "$T"/lm-billboard_fullbore_05.row.png "$T"/live.row.png \
  -background black -append -quality 80 "$OUT"
