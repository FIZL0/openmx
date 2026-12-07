"""B101a: a .pst's (or an .atm's first frame's) own mip levels against box-filtered ones made from its
largest level, as the port makes them. Prints, per level, the mean RGB and alpha of the disc's level
and of the box filter's, both alpha-weighted (the colour the GS blends in) and plain. With --png DIR,
writes each disc level as DIR/NAME-L.png (needs magick).

Layout from crates/game-render/src/pst.rs: 8 bytes, a 256 x RGBA palette in the GS's swizzled order,
u32 mip count, then the mips smallest first, each a 16-byte head (height, width, bytes, 0) and pixels.

usage: python3 -I research/b101a/pst_mips.py FILE.pst|FILE.atm [--png DIR]
"""
import os, struct, subprocess, sys


def unswizzle(i):
    return (i & ~0x18) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)


def levels(d):
    pal = []
    for i in range(256):
        at = 8 + 4 * unswizzle(i)
        r, g, b, a = d[at:at + 4]
        pal.append((r, g, b, min(a * 2, 255)))
    n, = struct.unpack_from('<I', d, 1032)
    at, out = 1036, []
    for _ in range(n):
        h, w, size, _z = struct.unpack_from('<4I', d, at)
        px = d[at + 16:at + 16 + w * h]
        out.append((w, h, [pal[p] for p in px]))
        at += 16 + size
    return out[::-1]


def box(w, h, px):
    nw, nh = max(w // 2, 1), max(h // 2, 1)
    out = []
    for y in range(nh):
        for x in range(nw):
            q = [px[(2 * y + dy) * w + 2 * x + dx] for dy in (0, 1) for dx in (0, 1)]
            out.append(tuple(round(sum(t[c] for t in q) / 4) for c in range(4)))
    return nw, nh, out


def means(px):
    a = sum(t[3] for t in px) or 1
    weighted = [sum(t[c] * t[3] for t in px) / a for c in range(3)]
    plain = [sum(t[c] for t in px) / len(px) for c in range(4)]
    return weighted, plain


def main():
    path = sys.argv[1]
    d = open(path, 'rb').read()
    if path.lower().endswith('.atm'):
        frames, = struct.unpack_from('<I', d, 4)
        d = d[12:12 + (len(d) - 12) // frames]
    lv = levels(d)
    w, h, px = lv[0]
    made = (w, h, px)
    for i, (lw, lh, lpx) in enumerate(lv):
        if i:
            made = box(*made)
        dw, dp = means(lpx)
        bw, bp = means(made[2])
        f = lambda v: ','.join(f'{x:.1f}' for x in v)
        print(f'L{i} {lw}x{lh}  disc a-weighted {f(dw)} plain {f(dp)}   box a-weighted {f(bw)} plain {f(bp)}')
    if '--png' in sys.argv:
        out = sys.argv[sys.argv.index('--png') + 1]
        name = os.path.splitext(os.path.basename(path))[0]
        for i, (lw, lh, lpx) in enumerate(lv):
            raw = bytes(c for t in lpx for c in t)
            subprocess.run(['magick', '-size', f'{lw}x{lh}', '-depth', '8', 'rgba:-', f'{out}/{name}-{i}.png'],
                           input=raw, check=True)


main()
