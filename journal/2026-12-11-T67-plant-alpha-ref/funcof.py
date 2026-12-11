"""Map addresses (one hex per line on stdin) to their function in atv.funcs.tsv.

usage: python3 -I funcof.py < addresses.txt   (run from the worktree root)
Prints each function once with the count of addresses in it.
"""
import bisect, collections, sys
rows = []
for line in open('context/decomp/atv.funcs.tsv'):
    p = line.rstrip('\n').split('\t')
    rows.append((int(p[0], 16), p[1], int(p[2])))
rows.sort()
starts = [r[0] for r in rows]
hits = collections.Counter()
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    a = int(line, 16)
    i = bisect.bisect_right(starts, a) - 1
    s, n, z = rows[i] if i >= 0 else (0, '?', 0)
    hits[(s, n, z) if s <= a < s + z else (a, 'no function', 0)] += 1
for (s, n, z), c in sorted(hits.items()):
    print('%08x  %-24s %6d  %d' % (s, n, z, c))
