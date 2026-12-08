#!/usr/bin/env python3
"""B113: R86's free09 save state, shot by PCSX2's hardware and software renderers at the same frame.

Run under `KIT_PCSX2=2 ./kit pcsx2 with --` from the worktree, PCSX2 copy 2 already up (with the
accessibility vars) and PCSX2_PID set. Copies copy 1's slot 40 (R86's state) to copy 2's slot 41,
loads it, pauses at once, saves slot 42 (hardware renderer), toggles software rendering, loads 41,
pauses, saves 43 (software renderer), toggles back. Each .p2s carries its own Screenshot.png.
"""
import glob, os, shutil, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
from ps2kit.pine import Pine  # noqa: E402

PID = int(os.environ['PCSX2_PID'])
PRESS = os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback/press.py')
SRC = glob.glob('/home/rycs/runs/openmx/pcsx2/s1/PCSX2/savestates/*.4' + '0.p2s')[0]
DST = '/home/rycs/runs/openmx/pcsx2/s2/PCSX2/savestates/SLUS-20767 (9866FE54).41.p2s'
shutil.copyfile(SRC, DST)
p = Pine()


def press(item):
    r = subprocess.run([sys.executable, PRESS, str(PID), item], capture_output=True, text=True)
    print(item, r.stdout.strip(), r.stderr.strip()[-200:], flush=True)


def shoot(slot_out):
    p.load_state(41)
    p.pause()
    time.sleep(2)
    print('status', p.status(), 'frame', p.frame(), flush=True)
    p.save_state(slot_out)
    time.sleep(5)


shoot(42)
press('Tools/Toggle Software Rendering')
time.sleep(3)
p.resume()
time.sleep(2)
shoot(43)
press('Tools/Toggle Software Rendering')
print('done')
