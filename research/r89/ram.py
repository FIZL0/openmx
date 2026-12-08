#!/usr/bin/env python3
"""R89: which map the running game holds: save to slot 7, search its memory, delete the state.

    KIT_PCSX2=1 KIT_CONFIG=SCRATCH/kit-mxvatv.toml python3 -B research/r89/ram.py
"""
import collections, os, re, sys, time, zipfile

sys.path.insert(0, os.getcwd())
from ps2kit.pine import Pine  # noqa: E402

N = os.environ['KIT_PCSX2']
SLOT = f'/home/rycs/runs/openmx/pcsx2/s{N}/PCSX2/savestates/SLUS-21104 (95BB1901).07.p2s'
assert not os.path.exists(SLOT), 'slot 7 is taken'
Pine().save_state(7)
for _ in range(60):
    time.sleep(1)
    if os.path.exists(SLOT) and zipfile.is_zipfile(SLOT):
        break
ram = zipfile.ZipFile(SLOT).read('eeMemory.bin')
os.remove(SLOT)
for pattern in (rb'SceneName=[^\r\n\0]{1,60}', rb'DetailMapTilingMultiplier=[0-9.]+', rb'TerrainWidthScale=[0-9.]+',
                rb'(?i)Env\\[a-z]{2,3}[0-9]{2}\\[A-Za-z0-9_.]{3,30}'):
    print(collections.Counter(m.group().decode('latin-1') for m in re.finditer(pattern, ram)).most_common(6))
# The loaded scene's own files, and what stands around the menu's name for it.
print(collections.Counter(m.group().decode('latin-1') for m in re.finditer(rb'(?i)(nat|mc)[0-9]{2}(\.trn|\.scn|\.esb|\.ps2\.trn|_d\b|\.res)', ram)).most_common(10))
for m in list(re.finditer(rb'Lago', ram))[:8]:
    print(hex(m.start()), ram[max(0, m.start() - 80):m.start() + 80])
# The menu's track table: each track's name and event stand just before its Env\ files.
print(sorted({(m.group(3).decode().lower(), m.group(1).decode('latin-1'), m.group(2).decode('latin-1'))
              for m in re.finditer(rb'\0([A-Za-z0-9 \'.]{3,30})\0+([A-Za-z0-9 ]{3,30})\0+Env\\[a-z]+\.aty\0+Env\\([A-Za-z0-9]+)\\', ram)}))
