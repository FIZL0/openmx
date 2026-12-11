"""List every GS TEST register write (A+D pair: data, then register 0x47) in an EE RAM image.

usage: python3 -I tests_in_ram.py <ee ram image> [aref ...]
Prints a tally of TEST values, then the addresses of the ones whose AREF is in the list.
"""
import collections, struct, sys
ram = open(sys.argv[1], 'rb').read()
want = {int(a, 0) for a in sys.argv[2:]}
tally = collections.Counter()
where = collections.defaultdict(list)
for o in range(0, len(ram) - 16, 16):
    data, reg = struct.unpack_from('<QQ', ram, o)
    if reg != 0x47 or data >> 19:
        continue
    tally[data] += 1
    aref = (data >> 4) & 0xff
    if aref in want:
        where[data].append(o)


def fields(t):
    return 'ATE %d ATST %d AREF %3d AFAIL %d DATE %d DATM %d ZTE %d ZTST %d' % (
        t & 1, (t >> 1) & 7, (t >> 4) & 0xff, (t >> 12) & 3, (t >> 14) & 1, (t >> 15) & 1,
        (t >> 16) & 1, (t >> 17) & 3)


for t, n in tally.most_common():
    print('%#08x  %5d  %s' % (t, n, fields(t)))
for t, os_ in where.items():
    print('%#08x at' % t, ' '.join('%#x' % o for o in os_[:40]), '...' if len(os_) > 40 else '')
