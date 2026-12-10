#!/bin/bash
# B137: how sharp a 1600x720 shot is: the mean |Laplacian| (x1000) of its grey picture, over the
# 3D picture below the HUD, the road band near the bottom, and the rider's box. Higher is sharper.
# usage: research/b137/sharp.sh <png>...
for f in "$@"; do
  lap() { magick "$f" -crop "$1" +repage -colorspace gray -define convolve:scale='!' -morphology Convolve Laplacian:0 -evaluate abs 0 -format "%[fx:mean*1000]" info:; }
  echo "$(basename "$f"): whole $(lap 1200x560+200+80) road $(lap 1600x200+0+500) rider $(lap 260x420+670+260)"
done
