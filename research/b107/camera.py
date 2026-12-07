"""R86: the paint camera of a free-ride save state (research/journal/2026-10-27-v97-ground-blend).

usage: python3 -I research/b107/camera.py eeMemory.bin
"""
import struct, sys

ee = open(sys.argv[1], 'rb').read()
u32 = lambda a: struct.unpack_from('<I', ee, a)[0]
f32 = lambda a, n=1: struct.unpack_from(f'<{n}f', ee, a)
terrain = u32(0x49F518)
camera = u32(terrain + 0x924)
print('render eye', f32(0x46A540 + 0x30, 3))
for row in range(4):
    print('render view-projection', f32(0x46A580 + 16 * row, 4))
print(f'terrain {terrain:#x} camera {camera:#x}')
print('eye', f32(camera + 0x140, 3), 'fwd', f32(camera + 0x150, 3), 'fov', f32(camera + 0x170), 'far', f32(camera + 0x1A0))
for at in range(0, 0x1C0, 16):
    print(f'+{at:03x}', ' '.join(f'{v:12.5g}' for v in f32(camera + at, 4)))
