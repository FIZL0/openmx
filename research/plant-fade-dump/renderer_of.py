#!/usr/bin/env python3
"""T88: which PCSX2 renderer took a GS dump, read from the GS local memory in the dump's state.

A GS dump starts with a frozen GS state, whose 4 MB local memory follows a 4-byte version. On the
software renderer, local memory holds what was drawn, so the frame's render target (FBP 140, the
plant draws' frame, 640x448 32-bit) is full of pixels. On a hardware renderer the target lives on the
GPU and its pages in the state stay as they were last uploaded: mostly empty (see the memory note
"PCSX2 render targets: software renderer + GS.bin").

    python3 -I research/plant-fade-dump/renderer_of.py 'GLOB' ['GLOB' ...]
"""
import glob, os, struct, sys
from compression import zstd

FBP, W, H = 140, 640, 448
for pattern in sys.argv[1:]:
    for path in sorted(glob.glob(pattern)):
        data = zstd.decompress(open(path, 'rb').read())
        assert struct.unpack_from('<I', data)[0] == 0xFFFFFFFF, 'old dump format'
        header = struct.unpack_from('<I', data, 4)[0]
        state = 8 + header + 4  # as T58's plants.py: the state's size, then the state
        mem = data[state + 4:state + 4 + 4 * 1024 * 1024]
        fb = mem[FBP * 8192:FBP * 8192 + W * H * 4]
        nonzero = sum(1 for i in range(0, len(fb), 4) if fb[i:i + 3] != b'\0\0\0')
        colours = len({fb[i:i + 3] for i in range(0, len(fb), 4)})
        share = nonzero / (W * H)
        print('%s: frame pages %.1f%% non-black, %d colours -> %s' % (
            os.path.basename(path), 100 * share, colours,
            'software (drawn into local memory)' if share > 0.5 and colours > 1000 else 'hardware (target not in local memory)'))
