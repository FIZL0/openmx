#!/usr/bin/env python3
"""T88: hold.py on PCSX2's software renderer. Sets `Renderer = 13` (GSRendererType::SW) under
[EmuCore/GS] in this kit copy's PCSX2.ini, runs hold.py (T77's state in slot 8, up until OUT_DIR/stop
exists), and puts the ini back as it was at the end.

    ./kit display -- env KIT_PCSX2=2 ./kit pcsx2 with -- python3 research/plant-fade-dump/hold_software.py OUT_DIR
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
INI = f"/home/rycs/runs/openmx/pcsx2/s{os.environ['KIT_PCSX2']}/PCSX2/inis/PCSX2.ini"
kept = open(INI).read()
gs = kept.index('[EmuCore/GS]\n')
line = kept.index('\nRenderer = ', gs) + 1
end = kept.index('\n', line)
assert kept.find('\n[', gs, line) == -1, 'Renderer is not in [EmuCore/GS]'
print('was:', kept[line:end], flush=True)
try:
    open(INI, 'w').write(kept[:line] + 'Renderer = 13' + kept[end:])
    subprocess.run([sys.executable, os.path.join(HERE, 'hold.py'), sys.argv[1]], check=True)
finally:
    open(INI, 'w').write(kept)
    print('ini put back', flush=True)
