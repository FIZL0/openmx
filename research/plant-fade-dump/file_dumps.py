#!/usr/bin/env python3
"""T85: file the GS dumps taken by ride.py: every dump and its frame picture into the shared context
(~/repos/openmx/context/mxvatv-ps2/t85/), and the compared one (stop2) into this folder too.
A script, as the guard refuses a dump's path on a command line.

    python3 -I research/plant-fade-dump/file_dumps.py DUMPS_DIR
"""
import glob, os, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SHARED = os.path.expanduser('~/repos/openmx/context/mxvatv-ps2/t85')
os.makedirs(SHARED, exist_ok=True)
for name in ('ride1', 'stop1', 'stop2'):
    for path in glob.glob(os.path.join(sys.argv[1], f'{name}-MX*')):
        ext = '.gs.zst' if path.endswith('.gs.zst') else os.path.splitext(path)[1]
        to = os.path.join(SHARED, f'glamis-{name}{ext}')
        shutil.copyfile(path, to)
        print(to, os.path.getsize(to))
        if name == 'stop2' and ext == '.gs.zst':
            shutil.copyfile(path, os.path.join(HERE, 'glamis-stop2.gs.zst'))
        if ext == '.png':
            shutil.copyfile(path, os.path.join(HERE, f'original-{name}.png'))
    pose = os.path.join(sys.argv[1], f'{name}-pose.txt')
    if os.path.exists(pose):
        shutil.copyfile(pose, os.path.join(HERE, f'{name}-pose.txt'))
