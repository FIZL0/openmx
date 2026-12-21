"""Print an ELF's program headers and map file offsets to addresses.

usage: python3 -I phdr.py <elf name under context/elf> [offset ...]
"""
import os, struct, sys
path = os.path.join('context', 'elf', sys.argv[1])
f = open(path, 'rb').read()
phoff, = struct.unpack_from('<I', f, 0x1c)
phnum, = struct.unpack_from('<H', f, 0x2c)
segs = [struct.unpack_from('<8I', f, phoff + 32 * i) for i in range(phnum)]
for t, off, va, pa, fsz, msz, fl, al in segs:
    print(hex(t), hex(off), hex(va), hex(fsz), hex(msz))
for o in sys.argv[2:]:
    o = int(o, 0)
    for t, off, va, pa, fsz, msz, fl, al in segs:
        if off <= o < off + fsz:
            print(hex(o), '->', hex(va + o - off))
