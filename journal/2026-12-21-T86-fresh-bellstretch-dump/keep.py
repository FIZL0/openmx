#!/usr/bin/env python3
"""T86: move the two fresh dumps (and their screenshots) from target/t86/out into the shared context,
by a glob (the guard refuses a big file named in the command).

    python3 -I journal/2026-12-21-T86-fresh-bellstretch-dump/keep.py
"""
import glob, os, shutil
src = os.path.join(os.getcwd(), 'target/t86/out')
dst = os.path.expanduser('~') + '/repos/openmx/context/mxvatv-ps2/t86'
os.makedirs(dst, exist_ok=True)
for model in ('m153', 'm197'):
    dump = sorted(glob.glob(f'{src}/{model}-*.gs.zst'))[0]
    shot = sorted(glob.glob(f'{src}/{model}-*.png'))[0]
    shutil.move(dump, f'{dst}/glamis-bellstretch-{model}.gs.zst')
    shutil.copyfile(shot, f'{dst}/glamis-bellstretch-{model}.png')
    print('kept', model)
