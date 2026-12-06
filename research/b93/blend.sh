#!/bin/bash
# B100: try the original's display blend on a shot without building it. The original's GS shows both
# read circuits at 50% with DISPLAY1 one pixel right and down (journal/2026-12-06-B93-supercross-crowd),
# so the screen is 0.5*fb(x,y) + 0.5*fb(x-1,y-1) in PS2 pixels. This box-resizes the shot to 640x448
# (as measure.sh does), blends it with itself rolled +1+1, and writes SHOT.blend.png beside it, ready
# for measure.sh. Rolling wraps the edges; the measured patches are far from them.
#
# usage: research/b93/blend.sh SHOT.png
img="$1"
out="${img%.png}.blend.png"
magick "$img" -filter box -resize '640x448!' \( +clone -roll +1+1 \) \
  -compose blend -define compose:args=50 -composite "$out"
echo "$out"
