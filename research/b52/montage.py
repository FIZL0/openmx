"""B52: lay shots side by side, two to a row, each scaled to WIDTH, into one small jpg.

usage: montage.py OUT.jpg WIDTH DIR NAME...    each NAME is DIR/NAME.png
"""
import os
import subprocess
import sys

out, width, folder = sys.argv[1], int(sys.argv[2]), sys.argv[3]
ins = [os.path.join(folder, n + '.png') for n in sys.argv[4:]]
cmd = ['ffmpeg', '-loglevel', 'error', '-y']
for p in ins:
    cmd += ['-i', p]
chains = ''.join(f'[{i}]scale={width}:{width * 448 // 640}[s{i}];' for i in range(len(ins)))
if len(ins) == 1:
    graph = chains + '[s0]null'
else:
    layout = '|'.join(f'{(i % 2) * width}_{(i // 2) * (width * 448 // 640)}' for i in range(len(ins)))
    if len(ins) % 2:
        chains += f'color=black:s={width}x{width * 448 // 640}[pad];'
        ins = ins + ['pad']
        layout += f'|{width}_{((len(ins) - 1) // 2) * (width * 448 // 640)}'
    names = ''.join(f'[s{i}]' if p != 'pad' else '[pad]' for i, p in enumerate(ins))
    graph = chains + f'{names}xstack=inputs={len(ins)}:layout={layout}'
subprocess.run(cmd + ['-filter_complex', graph, '-frames:v', '1', out], check=True)
