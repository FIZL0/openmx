"""B106: print the session event's player-count byte (+0x114) and machine slots from EE RAM images.

The original's machine placement picks skins 0/1 when that byte is 1, else 2/3 (the `_ss` models).

usage: python3 -I journal/2026-12-07-B106-split-screen-physics-model/event_byte.py context/states/r53/r53-boot ...
(image paths without `.ram`)
"""
import struct
import sys

for path in sys.argv[1:]:
    with open(path + '.ram', 'rb') as fh:
        ram = fh.read()
    u32 = lambda a: struct.unpack_from('<I', ram, a & 0x1ffffff)[0]
    b = lambda a: ram[a & 0x1ffffff]
    ev = u32(u32(u32(0x41f770) + 0x3d4) + 0xc)
    print(path, '+0x114', b(ev + 0x114), '+0x116', b(ev + 0x116), 'slot0 kind', u32(ev + 0x11c),
          'racer', b(ev + 0x120), 'pick', u32(ev + 0x124), 'slot1 kind', u32(ev + 0x128))
