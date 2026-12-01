"""B52: an idle shell tape of N ticks that switches into WORD at tick 3, for a seated shot of a machine.

usage: tape.py OUT N WORD     WORD: a tape switch word (helicopter, buggy, monster, baja, atv,
                              mxvatv_car, biplane@mxvatv_fliers/biplane3, helicopter@mxvatv_fliers/kiowa4)
"""
import sys

out, n, word = sys.argv[1], int(sys.argv[2]), sys.argv[3]
report = "0079ffff7f7f7f7f" + "00" * 24
lines = [f"# game-sim pad tape: {n} frames", "format 1", "tape b52"]
lines += [f"frame 0x3d08850a 0x{report} -"] * n
lines.append(f"switch 3 {word}")
with open(out, "w") as f:
    f.write("\n".join(lines) + "\n")
