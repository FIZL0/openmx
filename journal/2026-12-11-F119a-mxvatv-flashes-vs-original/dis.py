# F119a: disassemble a range of an EE RAM image with llvm-mc (plain MIPS; R5900-only ops come out
# wrong or as errors). Prints address, word and the instruction.
#   python3 -I dis.py RAM.bin START END
import struct, subprocess, sys
ram = open(sys.argv[1], 'rb').read()
start, end = int(sys.argv[2], 16), int(sys.argv[3], 16)
words = [struct.unpack_from('<I', ram, a)[0] for a in range(start, end, 4)]
text = '\n'.join(' '.join('0x%02x' % b for b in struct.pack('<I', w)) for w in words)
out = subprocess.run(['llvm-mc', '--disassemble', '-triple=mips64el', '-mcpu=mips3'], input=text, capture_output=True, text=True)
lines = [l.strip() for l in out.stdout.splitlines() if l.strip() and not l.strip().startswith('.text')]
for k, w in enumerate(words):
    print('%#08x %08x  %s' % (start + 4 * k, w, lines[k] if k < len(lines) else '?'))
if out.stderr:
    print(out.stderr[:2000], file=sys.stderr)
