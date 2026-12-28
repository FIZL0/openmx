#!/bin/bash
# T107: a private weston, then copy 9 of PCSX2 and its pad on it.
weston --backend=headless --renderer=gl --shell=kiosk --socket=t107 --width=1280 --height=960 >/dev/null 2>&1 &
echo "weston $!"
sleep 3
bash /home/rycs/runs/openmx/s2/journal/2026-12-27-T107-sx04-race-flashes/k.sh pcsx2 start
