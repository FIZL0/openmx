#!/usr/bin/env python3
"""R87: which of the terrain's live draw settings reach the ground near the rider?

The terrain's VU1 constants are DMA packets in EE memory, read every frame: GroundFogParameters at
0xf506e0, TerrainColor at 0xf50700, DetailReplacementColor at 0xf50720. This starts PCSX2 copy 2,
switches it to the software renderer, and for each case loads B113's slot 43, writes the case's
floats, runs 20 frames and saves a slot of its own. Run from the worktree:

    KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/r87/poke.py
"""
import os, struct, subprocess, sys, time

ROOT = os.getcwd()
sys.path.insert(0, ROOT)
from ps2kit.pine import Pine  # noqa: E402

PRESS = os.path.join(ROOT, 'research/journal/2026-10-20-c6-c6-recording2-capture/playback/press.py')
FOG, TERRAIN, DETAIL = 0xf506e0, 0xf50700, 0xf50720
CASES = [  # slot, name, writes
    (47, 'control', []),
    (48, 'TerrainColor 64', [(TERRAIN + 4 * k, 64.0) for k in range(3)]),
    (49, 'DetailReplacementColor 0', [(DETAIL + 4 * k, 0.0) for k in range(3)]),
    (50, 'fog end 1000 -> 100000', [(FOG, 100000.0)]),
    (51, 'TerrainColor 160', [(TERRAIN + 4 * k, 160.0) for k in range(3)]),
]
env = dict(os.environ, WAYLAND_DISPLAY='wayland-1', XDG_SESSION_TYPE='wayland',
           QT_LINUX_ACCESSIBILITY_ALWAYS_ON='1', QT_ACCESSIBILITY='1')
subprocess.run(['./kit', 'pcsx2', 'start'], env=env, check=True, timeout=300)
try:
    pid = int(open('/run/user/1000/pcsx22.pid').read().split()[0])
    time.sleep(10)
    p = Pine()
    r = subprocess.run([sys.executable, PRESS, str(pid), 'Tools/Toggle Software Rendering'], env=env,
                       capture_output=True, text=True, timeout=60)
    print('software', r.stdout.strip(), r.stderr.strip()[-300:], flush=True)
    time.sleep(3)
    for slot, name, writes in CASES:
        p.load_state(43)
        time.sleep(2)
        p.pause()
        for at, value in writes:
            p.write32(at, struct.unpack('<I', struct.pack('<f', value))[0])
        start = p.frame()
        p.resume()
        deadline = time.time() + 60
        while p.frame() < start + 20 and time.time() < deadline:
            time.sleep(0.05)
        p.pause()
        print(slot, name, 'frames', p.frame() - start, flush=True)
        p.save_state(slot)
        time.sleep(5)
finally:
    subprocess.run(['./kit', 'pcsx2', 'stop'], env=env, timeout=120)
print('done')
