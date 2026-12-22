#!/usr/bin/env python3
"""T85: run T58's plants.py on a GS dump found by a glob (the guard reads a dump's path on a command line).

usage: python3 -I research/plant-fade-dump/plants_of.py 'GLOB' [PST]
PST defaults to the Glamis (Nat03) eco palette in the built mods.
"""
import glob, os, runpy, sys

HERE = os.path.dirname(os.path.abspath(__file__))
PLANTS = os.path.join(HERE, '../../journal/2026-12-11-T58-glamis-gs-dump/plants.py')
PST = os.path.expanduser('~/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex/Nat03eco.pst')
dump = sorted(glob.glob(sys.argv[1]))[0]
print('dump', os.path.basename(dump), flush=True)
sys.argv = ['plants.py', dump] + (sys.argv[2:] or [PST])
runpy.run_path(PLANTS, run_name='__main__')
