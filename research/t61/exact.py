#!/usr/bin/env python3
"""T61: a probe file as the port stood before B123/B147, so research/t34/compare.py's "gpu" column
shows how far the exact turn (sin, cos of Angle itself) reads off the original's frame: the check's
own control, which should come out feet off where the table turn comes out at 0.

usage: python3 -I research/t61/exact.py PROBE.txt > PROBE-exact.txt
"""
import json, math, sys

for line in open(sys.argv[1]):
    if line.startswith('PASSES '):
        passes = json.loads(line[len('PASSES '):])
        for p in passes:
            p['gpu'] = [math.sin(p['angle']), math.cos(p['angle'])]
        print('PASSES ' + json.dumps(passes))
