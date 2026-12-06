"""F103's software-path picture: a pad tape that drives the car, puts a marker down while it moves
(Down held on slot 1) and drives on, so the ghost car stands behind it.

    python3 research/f103/tape.py research/f103/f103.tape
"""
import sys

DT = "0x3d08850a"  # one 30 Hz tick


def report(down=False, gas=False):
    b = bytearray.fromhex("0079ffff7f7f7f7f" + "00" * 24)
    if down:
        b[2] &= ~0x40 & 0xFF  # Down, active low
        b[11] = 0xFF  # its pressure
    if gas:
        b[3] &= ~0x40 & 0xFF  # Cross, the gas
        b[14] = 0xFF
    return b.hex()


lines = [report(gas=True)] * 45 + [report(gas=True, down=True)] * 35 + [report(gas=True)] * 25 + [report()] * 60
out = ["# game-sim pad tape: %d frames" % len(lines), "format 1", "tape f103"]
out += ["frame %s 0x%s -" % (DT, r) for r in lines]
out += ["switch 30 buggy"]  # free09's buggy, before the marker goes down
open(sys.argv[1], "w").write("\n".join(out) + "\n")
