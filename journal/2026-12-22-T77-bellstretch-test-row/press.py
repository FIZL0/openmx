#!/usr/bin/env python3
"""T77: press one pad button COUNT times, GAP seconds apart, in this kit copy (`./kit pad send`).

    python3 press.py BUTTON COUNT [GAP] [FRAMES]
Run from the worktree with KIT_PCSX2, KIT_CONFIG (and KIT_PCSX2_LOCKED=1) set. T42 drove the Free Ride
track list this way: 20 Downs 1.3 s apart from St. Paul FMX reach Glamis.
"""
import subprocess, sys, time

button, count = sys.argv[1], int(sys.argv[2])
gap = float(sys.argv[3]) if len(sys.argv) > 3 else 1.3
frames = sys.argv[4] if len(sys.argv) > 4 else '8'
for _ in range(count):
    subprocess.run(['./kit', 'pad', 'send', f'press {button} {frames}'], check=True, timeout=60,
                   stdout=subprocess.DEVNULL)
    time.sleep(gap)
