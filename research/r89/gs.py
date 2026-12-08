"""R89: the textured vertices of a one-frame GS dump (.gs.zst), the parser of research/r87/gsdump.py
cut down to what a texture's mapping needs.

`read(path)` gives (vertices, uploads): each drawn or queued textured vertex with its screen place,
S/Q, T/Q, texture, blend and the upload that last filled its texture and palette.
"""
import struct
from compression import zstd


def bits(value, lo, n):
    return value >> lo & ((1 << n) - 1)


def read(path):
    data = zstd.decompress(open(path, 'rb').read())
    assert struct.unpack_from('<I', data)[0] == 0xFFFFFFFF, 'old dump format'
    header = struct.unpack_from('<I', data, 4)[0]
    state_size = struct.unpack_from('<I', data, 12)[0]
    at = 8 + header + state_size + 8192
    regs = {a: 0 for a in range(256)}
    regs[0x1a] = struct.unpack_from('<Q', data, 8 + header + 12)[0]
    q = [1.0]
    st = [0.0, 0.0, 1.0]
    tags, vertices, uploads = {}, [], {}
    strip = [0, 0]  # strip number, vertices in it

    def kick(x, y, z, draw):
        prim = regs[0]
        if not regs[0x1a] & 1:
            prim = (prim & 7) | (regs[0x1b] & 0x7f8)
        ctx = (prim >> 9) & 1
        strip[1] += 1
        if not prim & 16 or not q[0]:
            return
        tex0, frame, off = regs[6 + ctx], regs[0x4c + ctx], regs[0x18 + ctx]
        tbp, cbp = tex0 & 0x3fff, bits(tex0, 37, 14)
        vertices.append(dict(
            x=x - (off & 0xffff), y=y - (off >> 32 & 0xffff), z=z, u=st[0] / q[0], v=st[1] / q[0], fst=bits(prim, 8, 1),
            tex0=tex0, tbp=tbp, psm=bits(tex0, 20, 6), w=1 << bits(tex0, 26, 4), h=1 << bits(tex0, 30, 4),
            abe=bits(prim, 6, 1), alpha=regs[0x42 + ctx], fbp=frame & 0x1ff, draw=draw, kind=prim & 7, strip=strip[0],
            texture=uploads.get(tbp), palette=uploads.get(cbp)))

    def restart():
        strip[0] += 1
        strip[1] = 0

    def write(addr, value):
        if addr == 1:
            q[0] = struct.unpack('<f', struct.pack('<I', value >> 32))[0]
        elif addr == 2:
            st[0], st[1] = struct.unpack('<2f', struct.pack('<Q', value))
        elif addr in (4, 0x0c):
            kick(value & 0xffff, value >> 16 & 0xffff, value >> 32 & 0xffffff, addr == 4)
        elif addr in (5, 0x0d):
            kick(value & 0xffff, value >> 16 & 0xffff, value >> 32, addr == 5)
        else:
            if addr == 0:
                restart()
            regs[addr] = value

    def packed(reg, chunk):
        w = struct.unpack('<4I', chunk)
        if reg == 0:
            restart()
            regs[0] = w[0] & 0x7ff
        elif reg == 1:
            q[0] = st[2]
        elif reg == 2:
            st[:] = struct.unpack('<3f', chunk[:12])
        elif reg == 4:
            kick(w[0] & 0xffff, w[1] & 0xffff, w[2] >> 4 & 0xffffff, not w[3] & 0x8000)
        elif reg == 5:
            kick(w[0] & 0xffff, w[1] & 0xffff, w[2], not w[3] & 0x8000)
        elif reg == 0x0e:
            write(w[2] & 255, w[0] | w[1] << 32)
        elif reg not in (3, 0x0a, 0x0f):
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
                    restart()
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
                    old = uploads[dbp] = (dpsm, width, height, bytearray(),
                                          width * height * {0: 32, 19: 8, 20: 4}.get(dpsm, 32) // 8)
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
            path_, size = data[at], struct.unpack_from('<I', data, at + 1)[0]
            at += 5
            transfer(path_, data[at:at + size])
            at += size
        elif kind == 1:
            at += 1
        elif kind == 2:
            at += 4
        elif kind == 3:
            at += 8192
        else:
            raise SystemExit(f'packet kind {kind} at {at}')
    return vertices, uploads
