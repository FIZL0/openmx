#!/usr/bin/env python3
"""T58: read a one-frame GS dump of MX vs. ATV at Glamis and print how its plants are drawn.

Every drawn vertex is filed under its draw settings (texture base, format, size, TEX1, MIPTBP1, TEST,
ALPHA, ABE, frame). A texture upload is matched to the disc's plant texture (Tex/Nat03eco.pst) by
searching a run of its bytes in the file, so the plant draws are named by their texture, not guessed.
For each setting it prints the vertex count, the screen box, and TEX1 (MXL, MMAG, MMIN, LCM, L, K) and
TEST (ATE, ATST, AREF, AFAIL, DATE, DATM, ZTE, ZTST) decoded.

usage: python3 -I plants.py DUMP.gs.zst [PST]
"""
import collections, struct, sys
from compression import zstd

PST = sys.argv[2] if len(sys.argv) > 2 else \
    '/home/rycs/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex/Nat03eco.pst'
PALETTE = open(PST, 'rb').read()[8:72]  # the plant file's palette starts 8 bytes in (found by this script)
data = zstd.decompress(open(sys.argv[1], 'rb').read())
assert struct.unpack_from('<I', data)[0] == 0xFFFFFFFF, 'old dump format'
header = struct.unpack_from('<I', data, 4)[0]
state_size = struct.unpack_from('<I', data, 12)[0]
at = 8 + header + state_size + 8192

regs = collections.defaultdict(int)
regs[0x1a] = struct.unpack_from('<Q', data, 8 + header + 12)[0]
tags = {}
uploads = []  # [DBP, bytes] of each host-to-GS upload of this frame, in order
draws = collections.OrderedDict()  # settings -> [vertices, xmin, ymin, xmax, ymax]
frames = 0
rgba = [128, 128, 128, 128]  # the vertex colour (RGBAQ) in force
plant_rgba = []  # the vertex colour of every drawn plant vertex


def bits(value, lo, n):
    return value >> lo & ((1 << n) - 1)


def kick(x, y, draw):
    if not draw or frames:
        return
    kicks[0] += 1
    prim = regs[0]
    if not regs[0x1a] & 1:
        prim = (prim & 7) | (regs[0x1b] & 0x7f8)
    ctx = (prim >> 9) & 1
    off = regs[0x18 + ctx]
    tex0 = regs[6 + ctx]
    tbp = bits(tex0, 0, 14)
    # The upload that last filled this texture's base (blocks are 256 bytes).
    def last(base):
        return next((n for n in range(len(uploads) - 1, -1, -1)
                     if uploads[n][0] <= base < uploads[n][0] + max(1, len(uploads[n][1]) // 256)), None)
    src = last(tbp)
    clut = last(bits(tex0, 37, 14))
    # A draw is filed under its palette's upload when that upload is the plant file's palette.
    if clut is not None and bytes(uploads[clut][1][:64]) == PALETTE:
        src = clut
        plant_rgba.append(tuple(rgba))
    key = (tbp if prim & 16 else None, bits(tex0, 20, 6), bits(tex0, 26, 4), bits(tex0, 30, 4),
           bits(tex0, 34, 1), bits(tex0, 35, 2), regs[0x14 + ctx], regs[0x34 + ctx], regs[0x47 + ctx],
           regs[0x42 + ctx], (prim >> 6) & 1, bits(regs[0x4c + ctx], 0, 9), bits(regs[0x4e + ctx], 32, 1),
           src if prim & 16 else None)
    sx, sy = x / 16 - (off & 0xffff) / 16, y / 16 - (off >> 32 & 0xffff) / 16
    d = draws.setdefault(key, [0, sx, sy, sx, sy])
    d[0] += 1
    d[1], d[2], d[3], d[4] = min(d[1], sx), min(d[2], sy), max(d[3], sx), max(d[4], sy)


def write(addr, value):
    if addr in (4, 0x0c, 5, 0x0d):
        kick(value & 0xffff, value >> 16 & 0xffff, addr in (4, 5))
    elif addr in (0x16, 0x17):  # TEX2: PSM and the palette fields into TEX0
        mask = (0x3f << 20) | (((1 << 27) - 1) << 37)
        regs[addr - 0x10] = (regs[addr - 0x10] & ~mask) | (value & mask)
    elif addr == 1:
        rgba[:] = [value >> s & 255 for s in (0, 8, 16, 24)]
    else:
        regs[addr] = value
        if not frames and addr in (0x47, 0x48):
            events.append(('TEST', value, kicks[0], len(uploads)))
        elif not frames and addr in (6, 7):
            events.append(('TEX0', value, kicks[0], len(uploads)))


events = []
kicks = [0]


def packed(reg, chunk):
    w = struct.unpack('<4I', chunk)
    if reg == 0:
        regs[0] = w[0] & 0x7ff
    elif reg in (4, 5):
        kick(w[0] & 0xffff, w[1] & 0xffff, not w[3] & 0x8000)
    elif reg == 0x0e:
        write(w[2] & 255, w[0] | w[1] << 32)
    elif reg == 1:
        rgba[:] = [v & 255 for v in w]
    elif reg not in (2, 3, 0x0a, 0x0f):
        write(reg, w[0] | w[1] << 32)


def transfer(path, buf):
    i = 0
    while i < len(buf):
        tag = tags.get(path)
        if tag is None:
            if i + 16 > len(buf):
                return
            lo, hi = struct.unpack_from('<2Q', buf, i)
            i += 16
            nloop, flg, nreg = lo & 0x7fff, lo >> 58 & 3, (lo >> 60) or 16
            if lo >> 46 & 1 and flg == 0 and nloop:
                regs[0] = lo >> 47 & 0x7ff
            if nloop:
                tags[path] = [nloop, flg, [hi >> 4 * k & 15 for k in range(nreg)], 0]
                if flg == 2 and not frames:
                    uploads.append([bits(regs[0x50], 32, 14), bytearray()])
            continue
        loops, flg, order, k = tag
        if flg == 0:
            packed(order[k], buf[i:i + 16])
            i += 16
        elif flg == 1:
            value = struct.unpack_from('<Q', buf, i)[0]
            if order[k] not in (0x0e, 0x0f):
                write(order[k], value)
            i += 8
        else:
            take = min(loops, (len(buf) - i) // 16)
            if not frames:
                uploads[-1][1].extend(buf[i:i + 16 * take])
            i += 16 * take
            tag[0] -= take
            if tag[0] == 0:
                del tags[path]
            continue
        tag[3] += 1
        if tag[3] == len(order):
            tag[3] = 0
            tag[0] -= 1
            if tag[0] == 0:
                del tags[path]
                if flg == 1 and i % 16:
                    i += 8


while at < len(data):
    kind = data[at]
    at += 1
    if kind == 0:
        path, size = data[at], struct.unpack_from('<I', data, at + 1)[0]
        at += 5
        transfer(path, data[at:at + size])
        at += size
    elif kind == 1:
        frames += bool(draws)
        at += 1
    elif kind == 2:
        at += 4
    elif kind == 3:
        at += 8192
    else:
        raise SystemExit(f'packet kind {kind} at {at}')

pst = open(PST, 'rb').read()
plant = {}  # upload index -> where its bytes sit in the plant file
for n, (dbp, buf) in enumerate(uploads):
    for start in range(0, max(1, len(buf) - 64), max(64, len(buf) // 8)):
        run = bytes(buf[start:start + 64])
        if len(run) == 64 and len(set(run)) > 4 and (where := pst.find(run)) >= 0:
            plant[n] = where - start
            break
print('uploads this frame:', len(uploads), '; found in', PST.rsplit('/', 1)[1], ':',
      [(n, hex(uploads[n][0]), len(uploads[n][1]), off) for n, off in plant.items()])


def tex1(v):
    return (f'LCM {bits(v, 0, 1)} MXL {bits(v, 2, 3)} MMAG {bits(v, 5, 1)} MMIN {bits(v, 6, 3)} '
            f'MTBA {bits(v, 9, 1)} L {bits(v, 19, 2)} K {struct.unpack("<h", struct.pack("<H", bits(v, 32, 12) << 4))[0] / 256:.3f}')


def test(v):
    return (f'ATE {bits(v, 0, 1)} ATST {bits(v, 1, 3)} AREF {bits(v, 4, 8)} AFAIL {bits(v, 12, 2)} '
            f'DATE {bits(v, 14, 1)} DATM {bits(v, 15, 1)} ZTE {bits(v, 16, 1)} ZTST {bits(v, 17, 2)}')


print('textured draw settings by vertices (top 25); * = texture found in the plant file:')
for key, (n, x0, y0, x1, y1) in sorted(draws.items(), key=lambda kv: -kv[1][0])[:25]:
    tbp, psm, tw, th, tcc, tfx, t1, mip, tst, alpha, abe, fbp, zmsk, src = key
    if tbp is None:
        continue
    mark = '*' if src in plant else ' '
    print(f'{mark} TBP {tbp:#06x} PSM {psm:#x} {1 << tw}x{1 << th} TCC {tcc} TFX {tfx} ABE {abe} FBP {fbp} ZMSK {zmsk}'
          f' n {n} box {x0:.0f},{y0:.0f}-{x1:.0f},{y1:.0f}\n    TEX1 {tex1(t1)} | MIPTBP1 {mip:#x}\n    TEST {test(tst)} | ALPHA {alpha:#x}')
print()
print('every draw of a plant texture:')
for key, (n, x0, y0, x1, y1) in draws.items():
    if key[13] in plant:
        print(f'  TBP {key[0]:#06x} PSM {key[1]:#x} {1 << key[2]}x{1 << key[3]} upload {key[13]} n {n} box {x0:.0f},{y0:.0f}-{x1:.0f},{y1:.0f} | TEX1 {tex1(key[6])} | TEST {test(key[8])}'
              f' | ALPHA {key[9]:#x} ABE {key[10]} ZMSK {key[12]}')
if plant_rgba:
    print('plant vertex colour (0..128 = 0..1): min', [min(c[k] for c in plant_rgba) for k in range(4)],
          'max', [max(c[k] for c in plant_rgba) for k in range(4)])
    for k, name in enumerate('rgb'):
        values = sorted(c[k] for c in plant_rgba)
        print(f'  {name}: 5% {values[len(values) // 20]}  median {values[len(values) // 2]}  95% {values[len(values) * 19 // 20]}')
    print('  distinct colours:', collections.Counter(plant_rgba).most_common(6))
print()
print('R101: register events around each TEST 0x5878d (kind, value, vertices kicked so far, uploads so far):')
for n, ev in enumerate(events):
    if ev[0] == 'TEST' and ev[1] == 0x5878d:
        for e in events[max(0, n - 4):n + 8]:
            extra = f' TBP {bits(e[1], 0, 14):#x} PSM {bits(e[1], 20, 6):#x} CBP {bits(e[1], 37, 14):#x}' if e[0] == 'TEX0' else \
                f' {test(e[1])}'
            print(f'  {e[0]} {e[1]:#x} kicked {e[2]} uploads {e[3]}{extra}')
        print('  --')
print('TEST values in order (value: count of writes):', collections.Counter(e[1] for e in events if e[0] == 'TEST').most_common(12))
