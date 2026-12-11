#!/bin/bash
# F119a: the kit for copy 9 on MX vs. ATV Unleashed (T60's k.sh), on a display named by $WL (default
# wayland-1). With the desktop locked, run a private GL weston and set WL to its socket:
#   weston --backend=headless --renderer=gl --shell=kiosk --socket=f119a --width=1280 --height=960 &
#   WL=f119a bash k.sh pcsx2 start
cd /home/rycs/repos/openmx-mods || exit 1
export KIT_CONFIG=/home/rycs/runs/openmx/s3/journal/2026-12-11-F119a-mxvatv-flashes-vs-original/kit.toml KIT_PCSX2=9 WAYLAND_DISPLAY=${WL:-wayland-1}
exec timeout 120 /home/rycs/repos/ps2-decomp-kit/kit "$@"
