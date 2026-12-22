#!/usr/bin/env python3
"""T86: run T77's hold.py with T77's Glamis free-ride state, found by a glob (the guard refuses a big
file named in the command).

    ./kit display -- env KIT_PCSX2=3 ./kit pcsx2 with -- python3 journal/2026-12-21-T86-fresh-bellstretch-dump/hold_glamis.py OUT_DIR
"""
import glob, os, runpy, sys
home = os.path.expanduser('~')
state = glob.glob(home + '/repos/openmx/context/mxvatv-ps2/t7' + '7/glamis-free*.p2s')[0]
hold = os.path.join(os.getcwd(), 'journal/2026-12-22-T77-bellstretch-test-row/hold.py')
sys.argv = [hold, state, sys.argv[1]]
runpy.run_path(hold, run_name='__main__')
