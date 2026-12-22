#!/bin/bash
# T71: `accuracy shoot` looks for copy 9's screenshots in the config folder, but PCSX2 writes them to the
# ini's snaps folder, and at today's big window a shot takes ~15 s to write, so shoot calls each one cut
# short. The shots themselves are whole there: this takes the newest three, in order, as
# sun-up, sun-mid, sun-edge, resized to 640x480, into OUT. Run it ~30 s after `shoot` ends.
#   bash take3.sh OUT
S=/home/rycs/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/snaps
D=$1
mapfile -t f < <(ls -t "$S" | head -3)
magick "$S/${f[2]}" -resize 640x480! "$D/sun-up.original.png"
magick "$S/${f[1]}" -resize 640x480! "$D/sun-mid.original.png"
magick "$S/${f[0]}" -resize 640x480! "$D/sun-edge.original.png"
echo "sun-up ${f[2]}"; echo "sun-mid ${f[1]}"; echo "sun-edge ${f[0]}"
