#!/usr/bin/env python3
"""T58: say which track each of copy 9's slot-8 states holds (track names counted in its EE RAM)."""
import glob, re, zipfile
for path in sorted(glob.glob('/home/rycs/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/savestates/*08.p2s*')):
    z = zipfile.ZipFile(path)
    ee = z.read('eeMemory.bin')
    names = {}
    for m in re.finditer(rb'(nat|sx|mc)\d\d[a-z_]*', ee, re.I):
        k = m.group(0).lower()[:12]
        names[k] = names.get(k, 0) + 1
    top = sorted(names.items(), key=lambda kv: -kv[1])[:6]
    print(path.rsplit('/', 1)[1], top)
