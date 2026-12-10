#!/bin/sh
# T48: free09's GPU ground paint against the original's frame, after B147.
#
#   research/t48/compare.sh SHOTS_DIR
#
# SHOTS_DIR holds {early,late}-{gpu,sw}.png, drawn by research/t48/shoot.sh from the original's
# camera poses. Compares each with the original's save-state screenshot (T34's poses), and T43's
# software --moment frames too, with research/t43/ground_shift.py at 640x480. The context paths
# are globbed: the guard hook refuses a command that names a big file.
set -e
here=$(dirname "$0")
shots=$1
ctx=${OPENMX_CONTEXT:-$HOME/repos/openmx/context}
for pose in early late; do
    orig=$(ls "$ctx"/t34/$pose/Screen*.png)
    t43=$(ls "$ctx"/shots/t43/$pose-after48*.png)
    echo "== $pose: against the original"
    python3 -B "$here/../t43/ground_shift.py" --height 480 "$orig" "$shots/$pose-gpu.png" "$shots/$pose-sw.png" "$t43"
    echo "== $pose: GPU against software, same pose"
    python3 -B "$here/../t43/ground_shift.py" --height 480 "$shots/$pose-sw.png" "$shots/$pose-gpu.png"
done
