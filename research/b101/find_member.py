"""B101: where a disc member's bytes sit in an EE RAM dump: for each FILE, every RAM offset that holds a
32-byte window of it (every 64th window), grouped by base (RAM offset minus file offset), so a model's
vertex data can be poked live. A base off the 16-byte grid is a load buffer, not what DMA draws from.

usage: python3 -I research/b101/find_member.py RAM.bin FILE...
"""
import sys
from collections import Counter
ram = open(sys.argv[1], 'rb').read()
for path in sys.argv[2:]:
    d = open(path, 'rb').read()
    bases = Counter()
    windows = range(0, len(d) - 32, 64)
    for at in windows:
        i = ram.find(d[at:at + 32])
        while i >= 0:
            bases[i - at] += 1
            i = ram.find(d[at:at + 32], i + 1)
    print(path.rsplit('/', 1)[-1], len(d), 'windows', len(windows),
          'bases', [(hex(b), n) for b, n in bases.most_common() if n >= len(windows) // 2])
