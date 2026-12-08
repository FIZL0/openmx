#!/usr/bin/env python3
"""R89: how much ground one repeat of the detail map covers, from a GS dump of an MX vs. ATV map.

The ground is drawn twice on the same points: an opaque 256x256 page (T8), then the blended detail
map (512x512 T4). A page's u is 1/32 + 15/16 * samples / 64 (terrain.rs), so on any two points drawn
by both, the samples between them over the detail map's u between them is the samples a repeat
covers. No camera is needed.

    PYTHONPATH=research/r89 python3 -B research/r89/repeat.py DUMP.gs.zst
"""
import collections, hashlib, statistics, sys
import gs

vertices, _ = gs.read(sys.argv[1])
pages = {}
for v in vertices:
    if v['psm'] == 19 and v['w'] == v['h'] == 256 and not v['abe'] and 0.03 < v['u'] < 0.97 and 0.03 < v['v'] < 0.97:
        pages[(v['x'], v['y'], v['z'])] = v
detail = [v for v in vertices if v['psm'] == 20 and v['w'] == v['h'] == 512 and v['abe']]
matched = [(d, pages[k]) for d in detail if (k := (d['x'], d['y'], d['z'])) in pages]
print(len(pages), 'page points,', len(detail), 'detail vertices,', len(matched), 'drawn by both')
print('detail textures (bytes, sha1):', collections.Counter(
    (len(d['texture'][3]), hashlib.sha1(d['texture'][3]).hexdigest()[:12]) for d, _ in matched if d['texture']).most_common(4))

found = collections.defaultdict(list)
for (d0, p0), (d1, p1) in zip(matched, matched[1:]):
    # One detail strip, and both points on one page (a page's u and v start again on the next).
    if d0['strip'] != d1['strip'] or p0['tex0'] != p1['tex0'] or p0['texture'] is not p1['texture']:
        continue
    for axis in 'uv':
        samples = (p1[axis] - p0[axis]) * 64 * 16 / 15
        repeats = d1[axis] - d0[axis]
        if abs(samples) >= 1 and repeats:
            found[axis].append(samples / repeats)
for axis, values in found.items():
    values.sort()
    n = len(values)
    print(f'{axis}: {n} edges, samples a repeat: median {statistics.median(values):.3f}, '
          f'5% {values[n // 20]:.3f}, 95% {values[n * 19 // 20]:.3f}')

# Where each repeat starts, against the samples: a page's first sample is a multiple of 64.
for axis in found:
    offsets = collections.Counter()
    for d, p in matched:
        samples = (p[axis] - 1 / 32) * 64 * 16 / 15
        offsets[round((d[axis] - samples / statistics.median(found[axis])) % 1, 2)] += 1
    print(f'{axis}: detail {axis} less samples / repeat, mod 1:', offsets.most_common(6))
    # The same, by the sample inside the page: where the detail map's u starts again.
    at = collections.defaultdict(collections.Counter)
    for d, p in matched:
        samples = (p[axis] - 1 / 32) * 64 * 16 / 15
        at[round(samples)][round((d[axis] - samples / statistics.median(found[axis])) % 1, 2) % 1] += 1
    print(f'{axis}: by sample in the page:', {k: dict(v) for k, v in sorted(at.items())})
