#!/usr/bin/env python3
"""R87: read a PCSX2 one-frame GS dump (.gs.zst) and say how the ground reaches the screen.

The scene is drawn into a 32-bit buffer (page 70, 512 wide) and copied, stretched and dithered, to
the shown 16-bit frame (page 0). Prints that copy's settings, the settings of the ground's draws
(texture = the paint target, page 238), the second pass drawn on the same points near the rider, and
that pass's texture's mean alpha and colour. Writes DUMP.tris.json, one frame's ground triangles
(x, y in the scene buffer, Z, S, T, Q, fog F, vertex red) for buffers.py.

usage: python3 -I research/r87/gsdump.py DUMP.gs.zst
"""
import collections, struct, sys
from compression import zstd

data = zstd.decompress(open(sys.argv[1], 'rb').read())
assert struct.unpack_from('<I', data)[0] == 0xFFFFFFFF, 'old dump format'
header = struct.unpack_from('<I', data, 4)[0]
state_size = struct.unpack_from('<I', data, 12)[0]
at = 8 + header + state_size + 8192

regs = collections.defaultdict(int)  # A+D address -> value
# GSState::Freeze: u32 version, PRIM, PRMODECONT.
regs[0x1a] = struct.unpack_from('<Q', data, 8 + header + 12)[0]
rgbaq, st, fog = [128, 128, 128, 128, 1.0], (0.0, 0.0, 1.0), 255
tags = {}  # path -> [loops left, flg, registers, index]
vertices, runs, copies = [], [], []
queue, triangles = [], []  # the GS vertex queue, and the ground's triangles of one frame
everything = []  # one frame's vertices into the scene buffer: (position, state...)
uploads = {}  # destination block pointer -> (DPSM, width, height, bytes) of the last host upload
seen = {}  # TEX0 of a blended textured draw into the scene buffer -> (texture upload, palette upload)
frames = 0
extra = []  # B117: every textured vertex into the paint target, and the detail pass's on the ground


def bits(value, lo, n):
    return value >> lo & ((1 << n) - 1)


def kick(x, y, f, z, draw):
    prim = regs[0]
    if not regs[0x1a] & 1:  # PRMODECONT 0: the attributes come from PRMODE
        prim = (prim & 7) | (regs[0x1b] & 0x7f8)
    ctx = (prim >> 9) & 1
    tex0, frame, off = regs[6 + ctx], regs[0x4c + ctx], regs[0x18 + ctx]
    fbp, tbp = frame & 0x1ff, tex0 & 0x3fff
    q = rgbaq[4]
    queue.append((x / 16 - (off & 0xffff) / 16, y / 16 - (off >> 32 & 0xffff) / 16, z, st[0], st[1], q,
                  f if prim & 32 else 255, rgbaq[0]))
    kind = prim & 7
    if kind in (4, 5) and len(queue) >= 3:  # strip, fan
        if draw and frames == 0 and fbp == 70 and prim & 16 and tbp == 238 * 32 and bits(tex0, 26, 4) == 9:
            triangles.append(queue[-3:])
        del queue[0 if kind == 4 else 1:-2 if kind == 4 else -1]
    elif kind == 3 and len(queue) == 3:
        queue.clear()
    if frames == 0 and prim & 16 and (fbp == 238 or (fbp == 70 and tbp == 15010)):
        extra.append(dict(fbp=fbp, tbp=tbp, tex0=tex0, tex1=regs[0x14 + ctx], clamp=regs[8 + ctx], alpha=regs[0x42 + ctx],
                          rgba=tuple(rgbaq[:4]), s=st[0], t=st[1], q=rgbaq[4], f=f if prim & 32 else None, prim=prim,
                          x=x / 16 - (off & 0xffff) / 16, y=y / 16 - (off >> 32 & 0xffff) / 16, z=z, draw=draw))
    if not draw:
        return
    if frames == 0 and fbp == 70:
        if prim & 64 and prim & 16 and tbp != 238 * 32:
            seen[tex0] = (uploads.get(tbp), uploads.get(bits(tex0, 37, 14)))
        everything.append(((x, y, z), tbp if prim & 16 else None, (prim >> 6) & 1, regs[0x42 + ctx], tuple(rgbaq[:4]),
                           f if prim & 32 else None, regs[0x47 + ctx], bits(tex0, 35, 2), bits(tex0, 34, 1), bits(tex0, 20, 6)))
    key = (fbp, (frame >> 24) & 0x3f, tbp if prim & 16 else None)
    if not runs or runs[-1][0] != key:
        runs.append([key, 0])
    runs[-1][1] += 1
    if fbp == 0:  # the copy of the scene buffer to the shown frame
        copies.append(dict(prim=prim, tex0=hex(tex0), tex1=hex(regs[0x14 + ctx]), alpha=hex(regs[0x42 + ctx]),
                           rgba=tuple(rgbaq[:4]), dthe=regs[0x45] & 1, dimx=hex(regs[0x44]),
                           psm=(frame >> 24) & 0x3f, uv=(regs[3] & 0x3fff, regs[3] >> 16 & 0x3fff),
                           x=x / 16 - (off & 0xffff) / 16, y=y / 16 - (off >> 32 & 0xffff) / 16))
    # The ground: into the 32-bit scene buffer (page 70), from the paint target (page 238).
    if fbp == 70 and prim & 16 and tbp == 238 * 32:
        vertices.append(dict(prim=prim, tex0=tex0, tex1=regs[0x14 + ctx], frame=frame, test=regs[0x47 + ctx],
                             alpha=regs[0x42 + ctx], fogcol=regs[0x3d], dthe=regs[0x45], dimx=regs[0x44],
                             rgba=tuple(rgbaq[:4]), f=f, st=st[:2], q=rgbaq[4],
                             x=x / 16 - (off & 0xffff) / 16, y=y / 16 - (off >> 32 & 0xffff) / 16))


def write(addr, value):
    global fog
    if addr == 1:
        rgbaq[:4] = [value >> s & 255 for s in (0, 8, 16, 24)]
        rgbaq[4] = struct.unpack('<f', struct.pack('<I', value >> 32))[0]
    elif addr == 2:
        regs['st'] = value
        globals()['st'] = (*struct.unpack('<2f', struct.pack('<Q', value)), 1.0)
    elif addr == 0x0a:
        fog = value >> 56
    elif addr in (4, 0x0c):
        kick(value & 0xffff, value >> 16 & 0xffff, value >> 56, value >> 32 & 0xffffff, addr == 4)
    elif addr in (5, 0x0d):
        kick(value & 0xffff, value >> 16 & 0xffff, fog, value >> 32, addr == 5)
    else:
        if addr == 0:
            queue.clear()
        regs[addr] = value


def packed(reg, chunk):
    global st, fog
    w = struct.unpack('<4I', chunk)
    if reg == 0:
        queue.clear()
        regs[0] = w[0] & 0x7ff
    elif reg == 1:
        rgbaq[:4] = [v & 255 for v in w]
        rgbaq[4] = st[2]
    elif reg == 2:
        st = struct.unpack('<3f', chunk[:12])
    elif reg == 3:
        regs[3] = (w[0] & 0x3fff) | (w[1] & 0x3fff) << 16
    elif reg in (4, 5):
        f = w[3] >> 4 & 255 if reg == 4 else fog
        z = w[2] >> 4 & 0xffffff if reg == 4 else w[2]
        kick(w[0] & 0xffff, w[1] & 0xffff, f, z, not w[3] & 0x8000)
    elif reg == 0x0a:
        fog = w[3] >> 4 & 255
    elif reg == 0x0e:
        write(w[2] & 255, w[0] | w[1] << 32)
    elif reg != 0x0f:
        regs[reg] = w[0] | w[1] << 32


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
                queue.clear()
                regs[0] = lo >> 47 & 0x7ff
            if nloop:
                tags[path] = [nloop, flg, [hi >> 4 * k & 15 for k in range(nreg)], 0]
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
            blit, size = regs[0x50], regs[0x52]
            dbp = bits(blit, 32, 14)
            old = uploads.get(dbp)
            if old is None or len(old[3]) >= old[4]:
                width, height, dpsm = bits(size, 0, 12), bits(size, 32, 12), bits(blit, 56, 6)
                old = uploads[dbp] = (dpsm, width, height, bytearray(), width * height * {0: 32, 19: 8, 20: 4}.get(dpsm, 32) // 8)
            old[3].extend(buf[i:i + 16 * take])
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
        runs.append([('vsync',), 0])
        frames += bool(triangles)
        at += 1
    elif kind == 2:
        at += 4
    elif kind == 3:
        at += 8192
    else:
        raise SystemExit(f'packet kind {kind} at {at}')

totals = collections.Counter()
for key, n in runs:
    totals[key] += n
print('vertices by (FBP, PSM, TBP0):', totals.most_common(10))
print('the copy to the shown frame:', len(copies), 'vertices')
for c in copies[:4]:
    print(' ', c)
print(len(vertices), 'ground vertices (page 238 into page 70)')
count = lambda f: collections.Counter(f(v) for v in vertices).most_common(8)
print('PRIM (type, IIP, TME, FGE, ABE)', count(lambda v: (v['prim'] & 7, *(bits(v['prim'], b, 1) for b in (3, 4, 5, 6)))))
print('TEX0 (TBW, PSM, TW, TH, TCC, TFX)', count(lambda v: tuple(bits(v['tex0'], lo, n) for lo, n in ((14, 6), (20, 6), (26, 4), (30, 4), (34, 1), (35, 2)))))
print('TEX1 (LCM, MXL, MMAG, MMIN)', count(lambda v: tuple(bits(v['tex1'], lo, n) for lo, n in ((0, 1), (2, 3), (5, 1), (6, 3)))))
print('FRAME FBW', count(lambda v: bits(v['frame'], 16, 6)), 'PSM', count(lambda v: bits(v['frame'], 24, 6)),'FBMSK', count(lambda v: v['frame'] >> 32))
print('DTHE', count(lambda v: v['dthe'] & 1), 'DIMX', count(lambda v: hex(v['dimx'])))
print('FOGCOL', count(lambda v: tuple(bits(v['fogcol'], s, 8) for s in (0, 8, 16))))
print('vertex rgba', count(lambda v: v['rgba']))
print('fog F', count(lambda v: v['f']))
near = [v for v in vertices if 0 <= v['x'] < 640 and 190 <= v['y'] < 448]
print('near the rider (screen y 190..448):', len(near), 'F', collections.Counter(v['f'] for v in near).most_common(6),
      'rgb', collections.Counter(v['rgba'][:3] for v in near).most_common(4))

# The ground itself samples the target as a 512x1024 texture (the other draws are small decals).
mine = [v for v in near if bits(v['tex0'], 26, 4) == 9 and v['q'] > 0]
print('the ground near the rider:', len(mine), 'vertices')
print('  vertex rgba', collections.Counter(v['rgba'] for v in mine).most_common(4))
print('  fog F min/median/max', min(v['f'] for v in mine), sorted(v['f'] for v in mine)[len(mine) // 2], max(v['f'] for v in mine))

# The other passes on the ground's own vertex positions (the detail layer), near the rider.
near_at = {(round((v['x']) * 16), round(v['y'] * 16)) for v in mine}
off = regs[0x18]
passes = collections.Counter()
for position, tbp, abe, alpha, rgba, f, test, tfx, tcc, psm in everything:
    x, y = position[0] - (off & 0xffff), position[1] - (off >> 32 & 0xffff)
    if tbp != 238 * 32 and (x, y) in near_at:
        passes[(tbp, psm, abe, 'ALPHA %x' % alpha, rgba[:3], 'TEST %x' % test, 'TFX %d TCC %d' % (tfx, tcc), f is not None)] += 1
print('other draws on the same screen points near the rider (TBP, PSM, ABE, ..., fogged):')
for key, n in passes.most_common(8):
    print(' ', n, key)
for tex0, (texture, palette) in seen.items():
    if tex0 & 0x3fff not in {key[0] for key in passes}:
        continue
    w, h, psm = 1 << bits(tex0, 26, 4), 1 << bits(tex0, 30, 4), bits(tex0, 20, 6)
    describe = lambda u: None if u is None else (u[0], u[1], u[2], len(u[3]))
    print(f'detail TEX0: {w}x{h} PSM {psm}, uploads (DPSM, w, h, bytes): texture {describe(texture)}, palette {describe(palette)}')
    # An 8-bit texture sent as 32-bit pixels is only reordered, so the means need no unswizzling.
    if texture and palette and psm == 19 and palette[0] == 0 and len(texture[3]) == w * h:
        # CSM1: palette entry i sits at i with bits 3 and 4 swapped.
        colour = [palette[3][4 * ((i & 0xe7) | (i & 8) << 1 | (i & 16) >> 1):][:4] for i in range(256)]
        used = collections.Counter(texture[3][:w * h])
        alpha = sum(colour[i][3] * n for i, n in used.items()) / (w * h) / 128
        rgb = [sum(colour[i][k] * colour[i][3] / 128 * n for i, n in used.items()) / (w * h) for k in range(3)]
        print(f'  mean alpha {alpha:.4f}, mean colour x alpha {[round(c, 2) for c in rgb]}: '
              f'the pass leaves ground x {1 - alpha:.3f} + {[round(c, 1) for c in rgb]}')
import json
json.dump(extra, open(sys.argv[1] + '.passes.json', 'w'))
print(len(extra), 'vertices into the paint target or of the detail pass, in', sys.argv[1] + '.passes.json')
print(len(triangles), 'ground triangles in the first frame')
json.dump(triangles, open(sys.argv[1] + '.tris.json', 'w'))
