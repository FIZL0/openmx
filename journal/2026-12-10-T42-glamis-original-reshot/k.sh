#!/bin/bash
# Runs the kit for copy 9 on MX vs. ATV Unleashed: k.sh shot FILE | k.sh pad send "press cross 100" | k.sh pine ...
cd /home/rycs/repos/openmx-mods || exit 1
export KIT_CONFIG=/home/rycs/repos/openmx-mods/extracted/mxvatv/kit.toml KIT_PCSX2=9 WAYLAND_DISPLAY=wayland-1
exec timeout 120 /home/rycs/repos/ps2-decomp-kit/kit "$@"
