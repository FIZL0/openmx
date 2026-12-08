#!/usr/bin/env python3
"""R87: pull the members this research reads out of a .p2s (zstd zip: Python 3.14's zipfile).

usage: python3 -I research/r87/extract.py STATE.p2s OUTDIR
"""
import os, sys, zipfile

z = zipfile.ZipFile(sys.argv[1])
os.makedirs(sys.argv[2], exist_ok=True)
for name in ['eeMemory.bin', 'GS.bin', 'vu1Memory.bin', 'vu1MicroMem.bin', 'Screenshot.png']:
    open(os.path.join(sys.argv[2], name), 'wb').write(z.read(name))
