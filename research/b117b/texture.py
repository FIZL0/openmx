#!/usr/bin/env python3
"""B117b: which disc texture is free09's near-ground detail pass?

Runs research/b117/passes.py on the GS dump, takes the texture and palette uploads in place when the
pass (TBP 15010, CLUT 15693) drew, and compares their colour histogram (order-free, so the GS's
swizzle does not matter) with every 256x256 .pst the probe wrote (B117B_DIR/*.rgba, RGBA with the
decoder's doubled alpha). Prints the nearest few, and the pass's mean alpha and colour.

usage: python3 -I research/b117b/texture.py DUMP.gs.zst PST_DIR
"""
import collections, glob, os, runpy, sys
import numpy as np

dump, pst_dir = sys.argv[1], sys.argv[2]
here = os.path.dirname(os.path.abspath(__file__))
sys.argv = [sys.argv[0], dump]
g = runpy.run_path(os.path.join(here, '..', 'b117', 'passes.py'))
seen = g['seen']
hit = [(t, v) for t, v in seen.items() if t & 0x3fff == 15010]
assert hit, 'no draw from TBP 15010'
tex0, (texture, palette) = hit[0]
print('TEX0', hex(tex0), 'texture upload', texture and (texture[:3], len(texture[3])), 'palette', palette and (palette[:3], len(palette[3])))
idx = np.frombuffer(bytes(texture[3][:65536]), np.uint8)
pal = np.frombuffer(bytes(palette[3][:1024]), np.uint8).reshape(256, 4).astype(int)
# CSM1: entry i sits at i with bits 3 and 4 swapped.
order = [(i & 0xe7) | (i & 8) << 1 | (i & 16) >> 1 for i in range(256)]
colour = pal[order]
px = colour[idx]
print('GS: mean rgba', px.mean(0).round(2), 'alpha/128', round(px[:, 3].mean() / 128, 4))


def hist(rgba):
    # Colours to 4 bits a channel, alpha in GS units to 4 bits.
    q = (rgba[:, 0] >> 4) << 12 | (rgba[:, 1] >> 4) << 8 | (rgba[:, 2] >> 4) << 4 | np.minimum(rgba[:, 3] >> 3, 15)
    return np.bincount(q, minlength=1 << 16) / len(q)


want = hist(px)
scores = []
for f in glob.glob(f'{pst_dir}/*.rgba'):
    t = np.frombuffer(open(f, 'rb').read(), np.uint8).reshape(-1, 4).astype(int)
    t[:, 3] = (t[:, 3] + 1) // 2
    scores.append((np.abs(hist(t) - want).sum() / 2, os.path.basename(f), t.mean(0).round(2)))
for s, name, mean in sorted(scores)[:8]:
    print(f'{s:.4f} {name} mean {mean}')
