#!/bin/bash
# B93/B94: screenshot a paused kit copy over AT-SPI (System > Screenshot), resume it so PCSX2 writes
# the file, pause again, and copy the newest snap to OUT.
#
# usage: KIT_PCSX2=N research/b93/shoot.sh PCSX2_PID OUT.png
pid="$1"; out="$2"
snaps="/home/rycs/runs/openmx/pcsx2/s${KIT_PCSX2}/PCSX2/snaps"
before=$(ls -t "$snaps" | head -1)
python3 -B research/journal/2026-10-20-c6-c6-recording2-capture/playback/press.py "$pid" System/Screenshot >/dev/null
python3 -B -c "
import sys,time; sys.path.insert(0,'.')
from ps2kit.pine import Pine
p=Pine(check=False,lock=False,timeout=5.0); p.resume(); time.sleep(2); p.pause(); time.sleep(2)" >/dev/null
after=$(ls -t "$snaps" | head -1)
[ "$after" = "$before" ] && { echo "no new snap"; exit 1; }
cp "$snaps/$after" "$out"
echo "$out"
