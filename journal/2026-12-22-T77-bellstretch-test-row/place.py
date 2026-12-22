#!/usr/bin/env python3
"""T77: hold MX vs. ATV's ride camera and write a pose of poses.txt into its viewport, or let it go.

    python3 place.py VIEWPORT NAME     hold, then write pose NAME
    python3 place.py VIEWPORT --free   let the camera go
Run from the worktree with KIT_PCSX2, KIT_CONFIG (and KIT_PCSX2_LOCKED=1 under `kit pcsx2 with`) set.
The camera's update slot, update and stub and the viewport offsets are tools/accuracy's (openmx-mods,
source.rs, MXVATV).
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
CAM_SLOT, CAM_UPDATE, CAM_STUB = 0x003cc730, 0x0048b490, 0x001288a0
EYE, FORWARD, UP, FOV = 0x140, 0x150, 0x160, 0x170
vp, name = int(sys.argv[1], 16), sys.argv[2]


def write(at, value, kind):
    subprocess.run(['./kit', 'pine', 'write', f'{at:#x}', value, '--as', kind], check=True, timeout=60,
                   stdout=subprocess.DEVNULL)


if name == '--free':
    write(CAM_SLOT, f'{CAM_UPDATE:#x}', 'u32')
    raise SystemExit
if name == '--aim':
    # --aim TX TY TZ EX EY EZ: the eye at E, looking at T (up is +y), fov 85.
    import math
    t, e = [float(x) for x in sys.argv[3:6]], [float(x) for x in sys.argv[6:9]]
    f = [a - b for a, b in zip(t, e)]
    n = math.sqrt(sum(c * c for c in f))
    f = [c / n for c in f]
    h = math.sqrt(f[0] ** 2 + f[2] ** 2)
    up = [-f[1] * f[0] / h, h, -f[1] * f[2] / h]
    pose = e + f + up + [85.0]
    print('pose', ' '.join(f'{v:.6g}' for v in pose))
else:
    pose = next([float(x) for x in line.split()[1:]] for line in open(f'{HERE}/poses.txt')
                if line.split() and line.split()[0] == name)
write(CAM_SLOT, f'{CAM_STUB:#x}', 'u32')
for off, xs in ((FORWARD, pose[3:6]), (UP, pose[6:9]), (EYE, pose[0:3])):
    for i, x in enumerate(xs):
        write(vp + off + 4 * i, repr(x), 'f32')
write(vp + FOV, repr(pose[9]), 'f32')
print('held at', name)
