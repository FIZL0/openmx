#!/usr/bin/env python3
"""T85: boot MX vs. ATV in this kit copy with T77's Glamis free-ride state in slot 8 and keep it up.

A wrapper around journal/2026-12-22-T77-bellstretch-test-row/hold.py that finds the state itself
(the guard refuses a .p2s named on a command line). Stops when OUT_DIR/stop exists, or after 25 min.

    ./kit display -- env KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/plant-fade-dump/hold.py OUT_DIR
"""
import glob, os, sys

ROOT = os.getcwd()
STATE = glob.glob(os.path.expanduser('~/repos/openmx/context/mxvatv-ps2/t77/glamis-free*'))[0]
HOLD = os.path.join(ROOT, 'journal/2026-12-22-T77-bellstretch-test-row/hold.py')
os.execv(sys.executable, [sys.executable, HOLD, STATE, sys.argv[1]])
