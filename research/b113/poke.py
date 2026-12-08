#!/usr/bin/env python3
"""B113: which terrain nodes get DetailReplacementColor (116) instead of TerrainColor (128)?

The terrain sets flag 0x200 (the VU picks DetailReplacementColor) on a node whose LOD metric is under
terrain+0x78c (360 on free09; FUN_001d3ef0). This loads copy 2's slot 43 (R86's pose; the
renderer is the emulator's setting, which was hardware for B113's run), writes that threshold as 360 (control), 0 (no node flagged) and 1e6 (every node flagged),
lets each run 20 frames and saves slots 44, 45, 46. Their Screenshot.png says which nodes near the
rider were flagged. Run under `KIT_PCSX2=2 ./kit pcsx2 with --` from the worktree, copy 2 up.
"""
import os, sys, time

sys.path.insert(0, os.getcwd())
from ps2kit.pine import Pine  # noqa: E402

TERRAIN = 0xBE1460
p = Pine()
for slot, value in [(44, 360), (45, 0), (46, 1000000)]:
    p.load_state(43)
    time.sleep(2)
    p.pause()
    print('was', p.read32(TERRAIN + 0x78C), flush=True)
    p.write32(TERRAIN + 0x78C, value)
    f = p.frame()
    p.resume()
    while p.frame() < f + 20:
        time.sleep(0.05)
    p.pause()
    print(slot, value, 'now', p.read32(TERRAIN + 0x78C), 'frame', p.frame(), flush=True)
    p.save_state(slot)
    time.sleep(5)
print('done')
