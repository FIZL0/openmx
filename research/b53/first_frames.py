"""B53: the original's first frames of a ride, shot one game frame at a time.

R52's scripted boot (research/r52/boot.py) onto TRACK (league 2, type 5: a free map), then, from the
moment the scene pointer is set, screenshot the Hyprland headless output the copy was started on
(`grim -o $SHOT_OUTPUT`, default B53) on every new frame counter value, as fast as grim goes (no
pause: pausing needs the copy's pad server, and /dev/uinput is root only here). Each line logs the
frame counter before and after its shot, so a shot is somewhere in that span. Writes OUT/f<frame>-<in_game>.png and prints one line per shot.

Run under `./kit pcsx2 with --` with KIT_PCSX2 set and HYPRLAND_INSTANCE_SIGNATURE in the env.

usage: first_frames.py TRACK OUT [SHOTS] [KIND]
  KIND: the session's machine slot as R52 pokes it (1 Biplane, 2 Helicopter, 3 Buggy, 4 Monster, 5 Baja);
  left out, the event's machine words are not touched.
"""
import os
import subprocess
import sys
import time

sys.path.insert(0, '.')
from ps2kit.pine import Pine  # noqa: E402

track, out = sys.argv[1], sys.argv[2]
shots = int(sys.argv[3]) if len(sys.argv) > 3 else 40
machine = int(sys.argv[4]) if len(sys.argv) > 4 else None
APP_START_MODE, SETTINGS, SCENE, ALL_AI, IN_GAME = 0x00479d98, 0x00479d64, 0x00479d5c, 0x004e06b8, 0x004e2650
os.makedirs(out, exist_ok=True)

p = None
t0 = time.time()
while p is None:
    try:
        p = Pine(check=False, lock=False, timeout=5.0)
    except SystemExit:
        if time.time() - t0 > 60:
            raise
        time.sleep(0.2)
print('pine up', round(time.time() - t0, 1), flush=True)

name = track.encode() + b'\0'
while True:
    if time.time() - t0 > 240:
        raise SystemExit('no scene in 240 s')
    try:
        s = p.read32(SETTINGS)
        if s:
            ev = p.read32(s + 0xc)
            p.write32(APP_START_MODE, 2)
            p.write32(s, 1)
            p.write32(ALL_AI, 0)
            if ev:
                p.write32(ev + 0, 2)
                p.write32(ev + 4, 5)
                for i, b in enumerate(name):
                    p.write8(ev + 8 + i, b)
                p.write8(ev + 0x114, 1)
                p.write32(ev + 0x10c, 2)
                p.write32(ev + 0x110, 0)
                if machine is not None:
                    p.write32(ev + 0x11c, machine)
                    p.write8(ev + 0x120, 1)
                    p.write32(ev + 0x124, 0)
        if p.read32(SCENE):
            break
    except (OSError, RuntimeError):
        pass
    time.sleep(0.01)
print('scene', round(time.time() - t0, 1), flush=True)

FRAME_COUNTER = 0x00479d04
last = p.read32(FRAME_COUNTER)
taken = 0
while taken < shots:
    if time.time() - t0 > 600:
        raise SystemExit('frames stalled')
    f = p.read32(FRAME_COUNTER)
    if f == last:
        time.sleep(0.002)
        continue
    g = p.read32(IN_GAME)
    path = os.path.join(out, f'f{f:06d}-{g}.png')
    subprocess.run(['grim', '-o', os.environ.get('SHOT_OUTPUT', 'B53'), '-s', '0.5', path], check=False,
                   capture_output=True)
    after = p.read32(FRAME_COUNTER)
    print('shot', f, 'to', after, 'in_game', g, round(time.time() - t0, 2), flush=True)
    taken += 1
    last = after
