#!/bin/sh
# T48: draw free09 on the GPU and in software from the original's camera at T34's two poses.
#
#   research/t48/shoot.sh OUT_DIR
#
# Needs a Wayland display. With none in the session, start a private one first:
#   weston --backend=headless --shell=kiosk --idle-time=0 --socket=t48w --renderer=gl &
#   WAYLAND_DISPLAY=t48w research/t48/shoot.sh OUT_DIR
#
# The poses are the moments' cameras (research/t43/early.txt, late.txt): yaw atan2(look.x, look.z),
# pitch asin(look.y), fov 85 across (69 up a 4:3 view). The ride starts where the moments' bike sits,
# so the port's bike is in the frame too, about 3 ft nearer the camera than the original's.
set -e
out=$1
bin=${OPENMX:-target/release/openmx}
shoot() { # name pose renderer tag
    "$bin" --track free09 --headless --frames 40 --shot-frame 30 --renderer "$3" --overlay none \
        --size 640x480 --shot-pose "$2" --shot "$out/$1-$4.png"
}
early=4309.7930,215.0564,3306.1292,0.0101,-18.5650,85
late=4309.6431,214.9976,3308.8032,-0.1150,-18.2021,85
for r in gpu software; do
    tag=$r
    [ "$r" = software ] && tag=sw
    shoot early "$early" "$r" "$tag"
    shoot late "$late" "$r" "$tag"
done
