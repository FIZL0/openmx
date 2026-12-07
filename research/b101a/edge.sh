#!/bin/bash
# B101a: the sx24 upper seat edge's row profile. Box-resizes a shot to the PS2's 640x448 (as
# research/b93/measure.sh does), then prints the mean grey (Rec.709 luma, 0-255) of rows 62-75 over
# cols 250-390, at the start-line pose (research/b87/pose.py). Add `rgb` for each row's mean R,G,B.
#
# usage: research/b101a/edge.sh SHOT.png [rgb]
img="$1"
if [ "$2" = rgb ]; then
  magick "$img" -filter box -resize '640x448!' -crop 140x14+250+62 +repage -scale '1x14!' -depth 8 txt:- \
    | grep -o 'srgba\?([0-9,.]*' | sed 's/srgba\?(//'
else
  magick "$img" -filter box -resize '640x448!' -crop 140x14+250+62 +repage -scale '1x14!' \
    -colorspace gray -depth 8 -format '%[fx:round(255*p{0,0})] %[fx:round(255*p{0,1})] %[fx:round(255*p{0,2})] %[fx:round(255*p{0,3})] %[fx:round(255*p{0,4})] %[fx:round(255*p{0,5})] %[fx:round(255*p{0,6})] %[fx:round(255*p{0,7})] %[fx:round(255*p{0,8})] %[fx:round(255*p{0,9})] %[fx:round(255*p{0,10})] %[fx:round(255*p{0,11})] %[fx:round(255*p{0,12})] %[fx:round(255*p{0,13})]\n' info:
fi
