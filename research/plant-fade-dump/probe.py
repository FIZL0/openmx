#!/usr/bin/env python3
"""T85: count the plant TEST words the running MX vs. ATV copy has in its draw buffers, by AREF.

Read only: no RAM write. The plant draw 0x004730a0 writes TEST = 0x5800d | AREF << 4 as an A+D pair
(data, then register 0x47), AREF 64 when solid and below 64 in the fade band (T67). In the Glamis
free-ride state these pairs sit in buffers near 0x6b5000 and 0x76b000, so this
reads three fixed ranges over PINE (all of RAM with PROBE_ALL=1) and prints a tally of the plant AREFs found, once per SECONDS.

    KIT_PCSX2=2 KIT_PCSX2_LOCKED=1 KIT_CONFIG=... python3 research/plant-fade-dump/probe.py [--load] [N] [SECONDS]
--load loads slot 8 and resumes first.
"""
import collections, os, struct, sys, time

sys.path.insert(0, os.getcwd())
sys.dont_write_bytecode = True
from ps2kit.pine import Pine  # noqa: E402

RANGES = [(0x6a0000, 0x40000), (0x760000, 0x40000), (0x1c80000, 0x80000)]
if os.environ.get('PROBE_ALL'):
    RANGES = [(0x100000, 0x1f00000)]
args = [a for a in sys.argv[1:] if a != '--load']
n = int(args[0]) if args else 1
gap = float(args[1]) if len(args) > 1 else 1.0
p = Pine()
if '--load' in sys.argv:
    p.load_state(8)
    time.sleep(3)
    p.resume()
    time.sleep(2)


def tally():
    found = collections.Counter()
    for base, size in RANGES:
        buf = p.read_block(base, size)
        for o in range(0, size - 16, 16):
            data, reg = struct.unpack_from('<QQ', buf, o)
            if reg == 0x47 and data >> 19 == 0 and data & 0xfff00f == 0x05800d:
                found[(data >> 4) & 0xff] += 1
    return found


for i in range(n):
    t = time.monotonic()
    found = tally()
    fading = sum(c for a, c in found.items() if a < 64)
    print('%.1fs frame %d fading %d  %s' % (time.monotonic() - t, p.frame(), fading, dict(sorted(found.items()))),
          flush=True)
    if i + 1 < n:
        time.sleep(gap)
