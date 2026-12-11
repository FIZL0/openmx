"""Print the printable strings in a window of an ELF, with their addresses.

usage: python3 -I strings.py <elf name under context/elf> <file offset> [before] [after]
Address = offset - 0x100 + 0x100000 (atv.elf's first segment).
"""
import os, re, sys
path = os.path.join('context', 'elf', sys.argv[1])
o = int(sys.argv[2], 0)
lo = o - int(sys.argv[3] if len(sys.argv) > 3 else '400', 0)
hi = o + int(sys.argv[4] if len(sys.argv) > 4 else '400', 0)
f = open(path, 'rb').read()[lo:hi]
for m in re.finditer(rb'[\x20-\x7e]{3,}', f):
    print(hex(lo + m.start() - 0x100 + 0x100000), m.group().decode())
