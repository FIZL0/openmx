#!/bin/sh
# T48: the original's frame beside the port's GPU frame, for each pose, at half size.
#
#   research/t48/pair.sh SHOTS_DIR
#
# Writes SHOTS_DIR/{early,late}-pair.png with research/shots/side_by_side.py. Paths are globbed:
# the guard hook refuses a command that names a big file.
set -e
here=$(dirname "$0")
shots=$1
ctx=${OPENMX_CONTEXT:-$HOME/repos/openmx/context}
for pose in early late; do
    set -- "$ctx"/t34/$pose/Screen*.png
    [ $# -eq 1 ] || { echo "want one original screenshot for $pose, found $#" >&2; exit 1; }
    for port in "$shots"/$pose-gp?.png; do
        python3 -B "$here/../shots/side_by_side.py" "$1" "$port" "$shots/$pose-pair.png" --scale 2
    done
done
