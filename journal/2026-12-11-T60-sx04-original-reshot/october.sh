#!/bin/bash
# T60: the 2026-10-22 shots of SX04's original, resized to 640x480 and named NAME.openmx.png, so T51's
# compare.sh can score today's original against them as it scores the port.
#   bash october.sh OUT
O=/home/rycs/repos/openmx-mods/out/accuracy/sx04
D=$1
mkdir -p "$D"
for f in "$O"/*.original.png; do
  name=$(basename "$f" .original.png)
  magick "$f" -resize 640x480! "$D/$name.openmx.png"
done
