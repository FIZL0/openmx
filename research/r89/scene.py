#!/usr/bin/env python3
"""R89: what each MX vs. ATV map's scene says about its ground.

    python3 -I research/r89/scene.py ENV_DIR [MEMBER_SUFFIX]

ENV_DIR is the extracted disc's Env/. Without a suffix: one line a map with the scene's
DetailMapTilingMultiplier and the title it gives. With one: print that member of every archive.
"""
import glob, re, struct, sys, zlib


def members(path):
    """(name, bytes reader) for a version 3 .res: game-sim's archive.rs layout."""
    data = open(path, 'rb').read()
    table = struct.unpack_from('<I', data, 0x10)[0]
    packed = struct.unpack_from(f'<{table // 2 - 1}H', data, 0x14)
    at = 0x14 + table
    count = struct.unpack_from('<I', data, at)[0]
    at += 8
    entries = []
    for _ in range(count):
        length = struct.unpack_from('<I', data, at)[0]
        name = data[at + 4:at + 4 + length].decode()
        end = at + 4 + length
        offset = int.from_bytes(data[end + 1:end + 4], 'little') * 256
        size = struct.unpack_from('<I', data, end + 4)[0]
        entries.append((name, offset, size))
        at = end + 8
    stream = bytearray()
    for length in packed:
        stream += zlib.decompress(data[at:at + length])
        at += length + 1
    return {name: bytes(stream[offset:offset + size]) for name, offset, size in entries}


def main():
    one = sys.argv[1].endswith('.res')
    for path in [sys.argv[1]] if one else sorted(glob.glob(f'{sys.argv[1]}/*/*.res')):
        files = members(path)
        short = path.rsplit('/', 2)[-2] + '/' + path.rsplit('/', 1)[-1]
        if len(sys.argv) > 2:
            for name, body in files.items():
                if name.lower().endswith(sys.argv[2].lower()):
                    print(f'== {short}: {name}\n{body.decode("latin-1")}')
            continue
        for name, body in files.items():
            if name.lower().endswith('.scn'):
                text = body.decode('latin-1')
                keys = ('SceneName', 'DetailMapTilingMultiplier', 'TerrainWidthScale', 'TerrainBreadthScale')
                found = {k: re.findall(rf'(?im)^\s*{k}\s*=\s*(.*?)\s*$', text) for k in keys}
                print(short, *(f'{k}={",".join(v)}' for k, v in found.items()))


if __name__ == '__main__':
    main()
