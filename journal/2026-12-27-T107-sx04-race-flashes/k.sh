#!/bin/bash
# T107: the kit for copy 9 on MX vs. ATV Unleashed (F119a's k.sh), on the display named by $WL.
#   weston --backend=headless --renderer=gl --shell=kiosk --socket=t107 --width=1280 --height=960 &
cd /home/rycs/repos/openmx-mods || exit 1
export KIT_CONFIG=/home/rycs/runs/openmx/s2/journal/2026-12-27-T107-sx04-race-flashes/kit.toml KIT_PCSX2=9 WAYLAND_DISPLAY=${WL:-t107}
exec timeout 120 /home/rycs/repos/ps2-decomp-kit/kit "$@"
