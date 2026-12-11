#!/usr/bin/env python3
"""T61: a probe file as the port's shader stood before B147 (turned by the sin and cos of Angle
itself, not the curve table's entry), so research/t61/compare.py's "gpu" column shows how far that
exact turn reads off the original's frame: the check's own control, which should come out feet off
where the table turn comes out at 0. Keeps each line's map name, if it has one.

usage: python3 -I research/t61/exact.py PROBE.txt > PROBE-exact.txt
"""
import json, math, sys

for line in open(sys.argv[1]):
    if line.startswith('PASSES '):
        at = line.index('[')
        passes = json.loads(line[at:])
        for p in passes:
            p['gpu'] = [math.sin(p['angle']), math.cos(p['angle'])]
        print(line[:at] + json.dumps(passes))
