"""B101a: a small VU1 micro-mode disassembler for the disc's .vuo shader ELFs (res/shaders/Shaders).

Prints each 64-bit pair as `addr  upper | lower`, with the .vudata words as floats after. Enough of the
instruction set to follow a vertex's colour from its unpack to its XGKICK; written from the VU User's
Manual encodings, not checked against another disassembler.

usage: python3 -I research/b101a/vudis.py FILE.vuo
"""
import struct, sys

F = 'xyzw'


def dest(w):
    return ''.join(c for i, c in enumerate(F) if w >> (24 - i) & 1)


def sx(v, bits):
    return v - (1 << bits) if v >> (bits - 1) & 1 else v


UP = {}
for i, n in enumerate(['ADD', 'SUB', 'MADD', 'MSUB', 'MAX', 'MINI', 'MUL']):
    for b in range(4):
        UP[i * 4 + b] = n + F[b]
UP.update({0x1c: 'MULq', 0x1d: 'MAXi', 0x1e: 'MULi', 0x1f: 'MINIi', 0x20: 'ADDq', 0x21: 'MADDq', 0x22: 'ADDi',
           0x23: 'MADDi', 0x24: 'SUBq', 0x25: 'MSUBq', 0x26: 'SUBi', 0x27: 'MSUBi', 0x28: 'ADD', 0x29: 'MADD',
           0x2a: 'MUL', 0x2b: 'MAX', 0x2c: 'SUB', 0x2d: 'MSUB', 0x2e: 'OPMSUB', 0x2f: 'MINI'})
UPS = {}
for i, n in enumerate(['ADDA', 'SUBA', 'MADDA', 'MSUBA']):
    for b in range(4):
        UPS[i * 4 + b] = n + F[b]
for b in range(4):
    UPS[0x18 + b] = 'MULA' + F[b]
UPS.update({0x10: 'ITOF0', 0x11: 'ITOF4', 0x12: 'ITOF12', 0x13: 'ITOF15', 0x14: 'FTOI0', 0x15: 'FTOI4',
            0x16: 'FTOI12', 0x17: 'FTOI15', 0x1c: 'MULAq', 0x1d: 'ABS', 0x1e: 'MULAi', 0x1f: 'CLIP',
            0x20: 'ADDAq', 0x21: 'MADDAq', 0x22: 'ADDAi', 0x23: 'MADDAi', 0x24: 'SUBAq', 0x25: 'MSUBAq',
            0x26: 'SUBAi', 0x27: 'MSUBAi', 0x28: 'ADDA', 0x29: 'MADDA', 0x2a: 'MULA', 0x2c: 'SUBA',
            0x2d: 'MSUBA', 0x2e: 'OPMULA', 0x2f: 'NOP'})


def upper(w):
    d, ft, fs, fd, op = dest(w), w >> 16 & 31, w >> 11 & 31, w >> 6 & 31, w & 63
    if op >= 0x3c:
        n = UPS.get((w >> 6 & 31) << 2 | (w & 3), f'?up{w:08x}')
        if n == 'NOP':
            return 'nop'
        if n == 'CLIP':
            return f'clipw.xyz vf{fs}, vf{ft}'
        if n.startswith(('ITOF', 'FTOI', 'ABS')):
            return f'{n}.{d} vf{ft}, vf{fs}'
        return f'{n}.{d} ACC, vf{fs}, vf{ft}'
    n = UP.get(op, f'?up{w:08x}')
    return f'{n}.{d} vf{fd}, vf{fs}, vf{ft}'


LS = {0x30: 'MOVE', 0x31: 'MR32', 0x34: 'LQI', 0x35: 'SQI', 0x36: 'LQD', 0x37: 'SQD', 0x38: 'DIV', 0x39: 'SQRT',
      0x3a: 'RSQRT', 0x3b: 'WAITQ', 0x3c: 'MTIR', 0x3d: 'MFIR', 0x3e: 'ILWR', 0x3f: 'ISWR', 0x40: 'RNEXT',
      0x41: 'RGET', 0x42: 'RINIT', 0x43: 'RXOR', 0x64: 'MFP', 0x68: 'XTOP', 0x69: 'XITOP', 0x6c: 'XGKICK',
      0x70: 'ESADD', 0x71: 'ERSADD', 0x72: 'ELENG', 0x73: 'ERLENG', 0x76: 'ESUM', 0x78: 'ESQRT', 0x79: 'ERSQRT',
      0x7a: 'ERCPR', 0x7b: 'WAITP', 0x7c: 'ESIN', 0x7d: 'EATAN', 0x7e: 'EEXP'}
LO = {0x00: 'LQ', 0x01: 'SQ', 0x04: 'ILW', 0x05: 'ISW', 0x08: 'IADDIU', 0x09: 'ISUBIU', 0x10: 'FCEQ',
      0x11: 'FCSET', 0x12: 'FCAND', 0x13: 'FCOR', 0x14: 'FSEQ', 0x15: 'FSSET', 0x16: 'FSAND', 0x17: 'FSOR',
      0x18: 'FMEQ', 0x1a: 'FMAND', 0x1b: 'FMOR', 0x1c: 'FCGET', 0x20: 'B', 0x21: 'BAL', 0x24: 'JR',
      0x25: 'JALR', 0x28: 'IBEQ', 0x29: 'IBNE', 0x2c: 'IBLTZ', 0x2d: 'IBGTZ', 0x2e: 'IBLEZ', 0x2f: 'IBGEZ'}


def lower(w, pc):
    d, ft, fs = dest(w), w >> 16 & 31, w >> 11 & 31
    if w >> 25 == 0x40:
        op = w & 63
        if op == 0x30:
            return f'IADD vi{w >> 6 & 31}, vi{fs}, vi{ft}'
        if op == 0x31:
            return f'ISUB vi{w >> 6 & 31}, vi{fs}, vi{ft}'
        if op == 0x32:
            return f'IADDI vi{ft}, vi{fs}, {sx(w >> 6 & 31, 5)}'
        if op == 0x34:
            return f'IAND vi{w >> 6 & 31}, vi{fs}, vi{ft}'
        if op == 0x35:
            return f'IOR vi{w >> 6 & 31}, vi{fs}, vi{ft}'
        if op >= 0x3c:
            n = LS.get((w >> 6 & 31) << 2 | (w & 3), f'?lo{w:08x}')
            fsf, ftf = 'xyzw'[w >> 21 & 3], 'xyzw'[w >> 23 & 3]
            if n in ('MOVE', 'MR32', 'MFP', 'RNEXT', 'RGET'):
                return f'{n}.{d} vf{ft}, vf{fs}' if n in ('MOVE', 'MR32') else f'{n}.{d} vf{ft}'
            if n == 'LQI':
                return f'LQI.{d} vf{ft}, (vi{fs}++)'
            if n == 'SQI':
                return f'SQI.{d} vf{fs}, (vi{ft}++)'
            if n == 'LQD':
                return f'LQD.{d} vf{ft}, (--vi{fs})'
            if n == 'SQD':
                return f'SQD.{d} vf{fs}, (--vi{ft})'
            if n in ('DIV', 'RSQRT'):
                return f'{n} Q, vf{fs}{fsf}, vf{ft}{ftf}'
            if n == 'SQRT':
                return f'SQRT Q, vf{ft}{ftf}'
            if n == 'MTIR':
                return f'MTIR vi{ft}, vf{fs}{fsf}'
            if n == 'MFIR':
                return f'MFIR.{d} vf{ft}, vi{fs}'
            if n in ('ILWR', 'ISWR'):
                return f'{n}.{d} vi{ft}, (vi{fs})'
            if n in ('XTOP', 'XITOP'):
                return f'{n} vi{ft}'
            if n == 'XGKICK':
                return f'XGKICK vi{fs}'
            if n == 'WAITQ' or n == 'WAITP':
                return n
            if n.startswith('E'):
                return f'{n} P, vf{fs}{fsf if n in ("ESIN","EATAN","EEXP","ESQRT","ERSQRT","ERCPR") else ""}'
            return n
        return f'?lo{w:08x}'
    op = w >> 25
    n = LO.get(op, f'?lo{w:08x}')
    imm = sx(w & 0x7ff, 11)
    if n == 'LQ':
        return f'LQ.{d} vf{ft}, {imm}(vi{fs})'
    if n == 'SQ':
        return f'SQ.{d} vf{fs}, {imm}(vi{ft})'
    if n in ('ILW', 'ISW'):
        return f'{n}.{d} vi{ft}, {imm}(vi{fs})'
    if n in ('IADDIU', 'ISUBIU'):
        return f'{n} vi{ft}, vi{fs}, {(w >> 10 & 0x7800) | (w & 0x7ff)}'
    if n in ('B', 'BAL'):
        return f'{n} vi{ft}, 0x{(pc + 8 + imm * 8) & 0x3fff:04x}' if n == 'BAL' else f'B 0x{(pc + 8 + imm * 8) & 0x3fff:04x}'
    if n in ('IBEQ', 'IBNE'):
        return f'{n} vi{ft}, vi{fs}, 0x{(pc + 8 + imm * 8) & 0x3fff:04x}'
    if n.startswith('IB'):
        return f'{n} vi{fs}, 0x{(pc + 8 + imm * 8) & 0x3fff:04x}'
    if n in ('JR', 'JALR'):
        return f'{n} vi{fs}' if n == 'JR' else f'JALR vi{ft}, vi{fs}'
    if n in ('FCSET', 'FCEQ', 'FCAND', 'FCOR'):
        return f'{n} 0x{w & 0xffffff:06x}'
    if n in ('FCGET', 'FMAND', 'FMEQ', 'FMOR', 'FSAND', 'FSEQ', 'FSOR', 'FSSET'):
        return f'{n} vi{ft}, vi{fs}, 0x{w & 0xfff:03x}'
    return n


def sections(b):
    shoff, = struct.unpack_from('<I', b, 0x20)
    shentsize, shnum, shstrndx = struct.unpack_from('<HHH', b, 0x2e)
    hdr = [struct.unpack_from('<IIIIIIIIII', b, shoff + i * shentsize) for i in range(shnum)]
    strs = hdr[shstrndx]
    name = lambda o: b[strs[4] + o:b.index(b'\0', strs[4] + o)].decode()
    return {name(h[0]): (h[3], h[4], h[5]) for h in hdr}, hdr


def symbols(b, secs):
    out = {}
    if '.symtab' not in secs:
        return out
    _, off, size = secs['.symtab']
    _, soff, _ = secs['.strtab']
    for i in range(0, size, 16):
        nm, val, sz, info, oth, shn = struct.unpack_from('<IIIBBH', b, off + i)
        n = b[soff + nm:b.index(b'\0', soff + nm)].decode()
        if n:
            out.setdefault((shn, val), []).append(n)
    return out


def main():
    b = open(sys.argv[1], 'rb').read()
    secs, hdr = sections(b)
    syms = symbols(b, secs)
    names = [None] * len(hdr)
    for k, v in secs.items():
        for i, h in enumerate(hdr):
            if (h[3], h[4], h[5]) == v:
                names[i] = k
    for i, nm in enumerate(names):
        if nm == '.vutext':
            addr, off, size = secs[nm]
            for pc in range(0, size, 8):
                lo, up = struct.unpack_from('<II', b, off + pc)
                for s in syms.get((i, pc), []):
                    print(f'{s}:')
                flags = ''.join(c for bit, c in ((31, 'I'), (30, 'E'), (29, 'M'), (28, 'D'), (27, 'T')) if up >> bit & 1)
                lw = f'LOI {struct.unpack("<f", struct.pack("<I", lo))[0]!r}' if up >> 31 & 1 else lower(lo, pc)
                print(f'{pc:04x} {flags:2s} {upper(up & 0x07ffffff):38s} | {lw}')
    for i, nm in enumerate(names):
        if nm == '.vudata':
            addr, off, size = secs[nm]
            print('.vudata')
            for q in range(0, size, 16):
                for s in syms.get((i, q), []):
                    print(f'{s}:')
                w = struct.unpack_from('<4I', b, off + q)
                f = struct.unpack_from('<4f', b, off + q)
                print(f'  {q // 16:04x}  ' + ' '.join(f'{x:08x}' for x in w) + '   ' + ' '.join(f'{x:.6g}' for x in f))


main()
