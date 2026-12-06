#!/bin/sh
# S516: landings on an uphill in the original. A fresh free09 image (research/r53/boot.py 3 1, the human on
# the bike, no AI riders) in slot 3 of the kit copy, the bike teleported to the foot of a slope into slot 4
# (`research/s516/land.sh tele X Y Z`, research/s516/tele.py), then per landing: thrown UP ft/s up and FWD
# along its heading (research/s144_tail.py, state into slot 8 once airborne), and the flight and landing
# recorded from slot 8 into context/capture/s516/NAME.csv, states into slots 5..7 on its first ticks
# (research/s138_hits.py). The test reads a state's eeMemory.bin as NAME-<frame>.ee.bin (`./kit state ram`).
# Run under `KIT_PCSX2=N ./kit pcsx2 with --`, PCSX2 started with QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1
# QT_ACCESSIBILITY=1, the game not paused.
# usage: research/s516/land.sh tele X Y Z | research/s516/land.sh NAME UP FWD PAD [FRAMES]
#   the 13 degree slope: tele 4370 156.5 3690 · the 27 degree one: tele 4260 148 3705
set -e
cd "$(dirname "$0")/../.."
pid=$(./kit pcsx2 status | sed -n 's/.*pid \([0-9]*\).*/\1/p' | head -1)
if [ "$1" = tele ]; then
    ./kit pine load 3
    python3 -B -c "import time; time.sleep(4)"
    python3 -B research/s516/tele.py "$pid" "$2" "$3" "$4" 8 4
    exit 0
fi
python3 -B research/s144_tail.py "$pid" 4 "$2" 0 8 "$3" 0.3 0 > /dev/null
python3 -B research/s138_hits.py "../s516/$1" --pad "$4" --state 8 --when 1 --frames "${5:-120}"
