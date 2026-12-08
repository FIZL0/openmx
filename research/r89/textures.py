#!/usr/bin/env python3
"""R89: the textures a GS dump draws with, most vertices first.

    PYTHONPATH=research/r89 python3 -B research/r89/textures.py DUMP.gs.zst
"""
import collections, sys
import gs

vertices, _ = gs.read(sys.argv[1])
groups = collections.defaultdict(list)
for v in vertices:
    groups[(v['fbp'], v['tbp'], v['psm'], v['w'], v['h'], v['abe'], hex(v['alpha']), v['fst'])].append(v)
print(len(vertices), 'textured vertices;  (FBP, TBP, PSM, W, H, ABE, ALPHA, FST): n, u range, v range, mean alpha')
for key, vs in sorted(groups.items(), key=lambda kv: -len(kv[1]))[:30]:
    texture, palette = vs[0]['texture'], vs[0]['palette']
    mean = ''
    if key[2] == 19 and texture and palette and palette[0] == 0 and len(texture[3]) == key[3] * key[4]:
        colour = [palette[3][4 * ((i & 0xe7) | (i & 8) << 1 | (i & 16) >> 1):][:4] for i in range(256)]
        used = collections.Counter(texture[3])
        mean = [round(sum(colour[i][k] * n for i, n in used.items()) / (key[3] * key[4]), 1) for k in range(4)]
    print(key, len(vs), 'u %.2f..%.2f v %.2f..%.2f' % (min(v['u'] for v in vs), max(v['u'] for v in vs),
                                                  min(v['v'] for v in vs), max(v['v'] for v in vs)), mean)
