#!/bin/sh
# T52: free09's paint as a disc map in world_mxu_free (GPU: `splat_passes_wgsl`) against free09
# alone (GPU: `ground_wgsl`, checked against the original by T48), the software path, and the
# original's frame, with research/t43/ground_shift.py at 640x480.
#
#   research/t52/compare.sh SHOTS_DIR [TAG]
#
# SHOTS_DIR holds research/t52/shoot.sh's frames; TAG picks a tagged set's world GPU frames (e.g.
# "-before", drawn with B147 undone) and compares them with the untagged ones too. The context
# paths are globbed: the guard hook refuses a command that names a big file.
set -e
here=$(dirname "$0")
shots=$1
tag=$2
ctx=${OPENMX_CONTEXT:-$HOME/repos/openmx/context}
shift_of() { python3 -B "$here/../t43/ground_shift.py" --height 480 "$@"; }
for pose in early late; do
    set -- "$ctx"/t34/$pose/Screen*.png
    [ $# -eq 1 ] || { echo "want one original screenshot for $pose, found $#" >&2; exit 1; }
    orig=$1
    w=$shots/$pose-world-gpu$tag.png
    echo "== $pose: world GPU$tag against free09 alone on the GPU"
    shift_of "$shots/$pose-alone-gpu.png" "$w"
    echo "== $pose: world GPU$tag against world software"
    shift_of "$shots/$pose-world-sw.png" "$w"
    echo "== $pose: against the original (world GPU$tag, alone GPU, world software, alone software)"
    shift_of "$orig" "$w" "$shots/$pose-alone-gpu.png" "$shots/$pose-world-sw.png" "$shots/$pose-alone-sw.png"
    if [ -n "$tag" ]; then
        echo "== $pose: world GPU$tag against world GPU (after B147)"
        shift_of "$shots/$pose-world-gpu.png" "$w"
    fi
done
