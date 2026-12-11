#!/bin/sh
# T52: free09 as a disc map inside world_mxu_free (drawn by the world shader's splat passes,
# `splat_passes_wgsl`) beside free09 alone (the single map shader, `ground_wgsl`), from T48's two
# camera poses, on the GPU and in software.
#
#   research/t52/shoot.sh OUT_DIR [TAG]
#
# Writes OUT_DIR/{early,late}-{world,alone}-{gpu,sw}.png. With TAG it writes only the world GPU
# frames, as OUT_DIR/{early,late}-world-gpuTAG.png: T52's "-before" set was drawn so, with
# `splat_passes_wgsl` set back to `pass.angle.sin_cos()` by hand and the release rebuilt (then
# undone). Needs a Wayland display; with none, start a private one first:
#   weston --backend=headless --shell=kiosk --idle-time=0 --socket=t52w --renderer=gl --width=1600 --height=720 &
#   WAYLAND_DISPLAY=t52w research/t52/shoot.sh OUT_DIR
#
# world_mxu_free puts mxu_free09 at (15840, -720) ft (its mod.json), so a world pose is T48's free09
# pose plus that. The bike is put 10 ft behind the camera in both (--trace-at), out of the frame,
# so the world streams the same ground in around it.
set -e
out=$1
tag=$2
bin=${OPENMX:-target/release/openmx}
mods=${OPENMX_MODS:-$HOME/repos/openmx/mods}
dx=15840
dz=-720
add() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.4f", a + b }'; }
shoot() { # name track x y z yaw pitch renderer suffix
    "$bin" --track "$2" --mods "$mods" --no-sound --headless --frames 40 --shot-frame 30 --renderer "$8" \
        --overlay none --size 640x480 --trace-at "$3,$(add "$5" -10),0" \
        --shot-pose "$3,$4,$5,$6,$7,85" --shot "$out/$1-$9$tag.png"
}
pose() { # name x y z yaw pitch
    if [ -n "$tag" ]; then
        shoot "$1-world" world_mxu_free "$(add "$2" $dx)" "$3" "$(add "$4" $dz)" "$5" "$6" gpu gpu
        return
    fi
    for r in gpu software; do
        s=gpu
        [ "$r" = software ] && s=sw
        shoot "$1-alone" free09 "$2" "$3" "$4" "$5" "$6" "$r" "$s"
        shoot "$1-world" world_mxu_free "$(add "$2" $dx)" "$3" "$(add "$4" $dz)" "$5" "$6" "$r" "$s"
    done
}
pose early 4309.7930 215.0564 3306.1292 0.0101 -18.5650
pose late 4309.6431 214.9976 3308.8032 -0.1150 -18.2021
