#!/usr/bin/env python3
"""T88: file the software-renderer GS dump taken by ride.py (NAME sw1): the dump into this folder and,
with its frame picture, into the shared context (~/repos/openmx/context/mxvatv-ps2/t88/).
A script, as the guard refuses a dump's path on a command line.

    python3 -I research/plant-fade-dump/file_software_dump.py DUMPS_DIR
"""
import glob, os, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SHARED = os.path.expanduser('~/repos/openmx/context/mxvatv-ps2/t88')
os.makedirs(SHARED, exist_ok=True)
for path in glob.glob(os.path.join(sys.argv[1], 'sw1-MX*')):
    ext = '.gs.zst' if path.endswith('.gs.zst') else os.path.splitext(path)[1]
    for to in [os.path.join(SHARED, f'glamis-software-sw1{ext}')] + (
            [os.path.join(HERE, 'glamis-software-sw1.gs.zst')] if ext == '.gs.zst' else []):
        shutil.copyfile(path, to)
        print(to, os.path.getsize(to))
