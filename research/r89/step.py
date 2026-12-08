#!/usr/bin/env python3
"""R89: send pad commands, wait, screenshot, and move the new shot to SCRATCH/shot.png.

    python3 research/r89/step.py SCRATCH WAIT_SECONDS [PAD_COMMAND ...]

SCRATCH holds the kit-mxvatv.toml that dump.py writes; drive.py start has booted copy 1.
"""
import glob, os, shutil, subprocess, sys, time

S = sys.argv[1]
SNAPS = '/home/rycs/runs/openmx/pcsx2/s1/PCSX2/snaps'
env = dict(os.environ, KIT_PCSX2='1', KIT_CONFIG=f'{S}/kit-mxvatv.toml')
if sys.argv[3:]:
    subprocess.run(['./kit', 'pad', 'send', *sys.argv[3:]], env=env, check=True, timeout=60)
time.sleep(float(sys.argv[2]))
before = set(glob.glob(f'{SNAPS}/*.png'))
subprocess.run(['python3', 'research/r89/drive.py', 'menu', 'Screenshot'], env=env, check=True, timeout=60)
for _ in range(40):
    time.sleep(0.25)
    new = set(glob.glob(f'{SNAPS}/*.png')) - before
    if new:
        path, size = new.pop(), -1
        for _ in range(30):  # the png is still being written when it appears
            time.sleep(2)
            if os.path.getsize(path) == size:
                break
            size = os.path.getsize(path)
        shutil.move(path, f'{S}/shot.png')
        subprocess.run(['magick', f'{S}/shot.png', '-resize', '640x480', f'{S}/shot.jpg'], check=True, timeout=60)
        break
else:
    print('no screenshot')
