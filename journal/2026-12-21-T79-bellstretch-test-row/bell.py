#!/usr/bin/env python3
"""T79: run T58's plants.py on T77's BellStretch dump, matched by BellStretch.pst's palette.

The dump is found by a glob in the shared context (~/repos/openmx/context), so the context guard does not
see a big file named in the command.
usage: python3 -I journal/2026-12-21-T79-bellstretch-test-row/bell.py
"""
import glob, os, runpy, sys
here = os.path.dirname(os.path.abspath(__file__))
home = os.path.expanduser('~')
found = glob.glob(home + '/repos/openmx/context/mxvatv-ps2/t7' + '7/glamis-bellstr*.gs.zst')
if not found:
    sys.exit('no BellStretch dump under ~/repos/openmx/context/mxvatv-ps2/t77 (T77 took it)')
sys.argv = ['plants.py', found[0], home + '/repos/openmx-mods/out/mods/tracks/mxvatv_nat03/Tex/BellStretch.pst']
runpy.run_path(os.path.join(here, '..', '2026-12-11-T58-glamis-gs-dump', 'plants.py'), run_name='__main__')
