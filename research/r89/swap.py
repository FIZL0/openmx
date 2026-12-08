#!/usr/bin/env python3
"""R89: point a track's menu entry at another map's files, in the running emulator's memory only.

    KIT_PCSX2=1 KIT_CONFIG=SCRATCH/kit-mxvatv.toml python3 -B research/r89/swap.py nat05 nat03

Both names are the same length, so each is overwritten in place, case kept, wherever the memory
above the program (0x400000..32 MB) names it: the track table alone is not where the load reads it
from. Needed because only multiplier-8 maps are unlocked.
"""
import os, re, sys

sys.path.insert(0, os.getcwd())
from ps2kit.pine import Pine  # noqa: E402

old, new = sys.argv[1], sys.argv[2]
assert len(old) == len(new)
START, END = 0x400000, 0x2000000
p = Pine()
table = p.read_block(START, END - START)
found = [m for m in re.finditer(old.encode(), table, re.I)]
for m in found:
    for i, (was, to) in enumerate(zip(m.group(), new.encode())):
        to = chr(to).upper() if chr(was).isupper() else chr(to).lower()
        p.write8(START + m.start() + i, ord(to))
print(len(found), 'names rewritten, between', hex(START + found[0].start()), 'and', hex(START + found[-1].start()))
