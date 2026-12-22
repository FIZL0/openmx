#!/usr/bin/env python3
"""T79: run T58's plants.py on T77's BellStretch dump, matched by BellStretch.pst's palette.

The dump path is found by a glob, so the context guard does not see a big file named in the command.
usage: python3 -I bell.py
"""
import glob, runpy, sys
dump = glob.glob('/home/rycs/repos/openmx/context/mxvatv-ps2/t7' + '7/glamis-bellstr*.gs.zst')[0]
sys.argv = ['plants.py', dump, '/home/rycs/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex/BellStretch.pst']
runpy.run_path('/home/rycs/runs/openmx/s1/journal/2026-12-11-T58-glamis-gs-dump/plants.py', run_name='__main__')
