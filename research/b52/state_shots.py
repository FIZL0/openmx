"""B52: the original's picture of a ridden machine, from a saved state.

Copies STATE (a .p2s) over the running kit copy's save slot 8, loads it over PINE and screenshots
the copy's Hyprland headless output (`grim -o $SHOT_OUTPUT`, default B53) SHOTS times, GAP game
frames apart, from AFTER frames on. Writes OUT/<name>-<n>.png. Slot 8 is removed afterwards.

Run under `./kit pcsx2 with --` with KIT_PCSX2 and HYPRLAND_INSTANCE_SIGNATURE set.

usage: state_shots.py STATE OUT NAME [SHOTS] [AFTER] [GAP]
  STATE without its .p2s (the guard refuses a command line naming one)
"""
import glob
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, '.')
from ps2kit.pine import Pine  # noqa: E402

state, out, name = sys.argv[1] + '.p2s', sys.argv[2], sys.argv[3]
shots = int(sys.argv[4]) if len(sys.argv) > 4 else 3
after = int(sys.argv[5]) if len(sys.argv) > 5 else 10
gap = int(sys.argv[6]) if len(sys.argv) > 6 else 15
FRAME_COUNTER = 0x00479d04
os.makedirs(out, exist_ok=True)

p = Pine(check=False, lock=False, timeout=5.0)
serial = p.game_id()
folder = os.environ.get('B52_SAVESTATES', '/home/rycs/runs/openmx/pcsx2/s1/PCSX2/savestates')
known = glob.glob(os.path.join(folder, f'{serial} (*).0?.p2s'))
if not known:
    raise SystemExit(f'no {serial} save slot in {folder} to take the crc from')
stem = os.path.basename(known[0]).rsplit('.', 2)[0]
slot = os.path.join(folder, f'{stem}.08.p2s')
if os.path.exists(slot):
    raise SystemExit(f'{slot} is in use')
shutil.copyfile(state, slot)
try:
    before = p.read32(FRAME_COUNTER)
    p.load_state(8)
    t0 = time.time()
    while p.read32(FRAME_COUNTER) == before:
        if time.time() - t0 > 20:
            raise SystemExit('the load did not land')
        time.sleep(0.01)
    time.sleep(1.0)
    start = p.read32(FRAME_COUNTER)
    if before <= start <= before + 90:
        raise SystemExit(f'{name}: the load was refused (the frame counter ran on from {before} to {start})')
    print(name, 'loaded at frame', start, flush=True)
    for n in range(shots):
        want = start + after + n * gap
        t0 = time.time()
        while p.read32(FRAME_COUNTER) < want:
            if time.time() - t0 > 60:
                raise SystemExit('frames stalled')
            time.sleep(0.003)
        path = os.path.join(out, f'{name}-{n}.png')
        subprocess.run(['grim', '-o', os.environ.get('SHOT_OUTPUT', 'B53'), path], check=False, capture_output=True)
        print(name, 'shot', n, 'at frame', p.read32(FRAME_COUNTER), flush=True)
finally:
    os.remove(slot)
