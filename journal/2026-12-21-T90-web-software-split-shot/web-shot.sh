#!/bin/bash
# T90: one shot of the web build (tools/web.sh --check's module) in headless chromium, two players, Glamis
# (nat03) at B165's pose, the API given (software or webgl2). Run from the worktree root under ./kit display:
# The size is 640x448 (SIZE=w,h to change it): the web's software frame is held to 640*448 pixels
# (web_host.rs's PIXELS), so a bigger page is drawn smaller and stretched by the browser.
#   bash journal/2026-12-21-T90-web-software-split-shot/web-shot.sh OUT.png software|webgl2 PKG_DIR [more shell args]
O=$1
API=$2
PKG=$3
shift 3
M=/home/rycs/repos/openmx-mods/out/mods/tracks/mxvatv_nat03
ISO="/home/rycs/repos/openmx/MX Unleashed (USA).iso"
S=/tmp/openmx-t90-$API-$$
mkdir -p "$S"
A="--ride --mods mods --track mxvatv_nat03 --players 2 --overlay none --graphics original --plants original --foliage original --shot-pose 2880,459.7345,2880,-90,-8,85 $*"
OPENMX_SHOT_SIZE=${SIZE:-640,448} OPENMX_SHOT_SECONDS=${SECONDS_WAIT:-20} TMPDIR=$S timeout 900 node crates/openmx/tests/web/world.mjs web "$PKG" "$ISO" "$M" tracks/mxvatv_nat03 "$S/profile" "$O" "$API" "$A" \
  --enable-unsafe-webgpu --enable-features=Vulkan --use-angle=vulkan --ignore-gpu-blocklist > "$O.log" 2>&1
echo "exit $?"
