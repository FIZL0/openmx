# T76: AREF of MX vs. ATV plants in the fade band, from a GS dump

Result: PASS. The plant draws in the fade band have AREF 10 to 52, all below 64.

## Answer

- 13 plant draws in the dump have AREF 10 to 52. All are below 64, so the port's assumption holds.
- Every plant draw has the same TEST word, except for AREF. `TEST = ((int)(k*0.5)) << 4 | 0x5800d`, as T67 wrote.
- Vertex alpha agrees. Model alpha and AREF fade together.

## Task

- Run the check T67 left by hand: read the alpha test reference from a GS dump.
- T67 (`journal/2026-12-11-T67-plant-alpha-ref`) read AREF from code only. B158 built the port's fade on that reading.
- Check: the TEST register of a fading plant draw, quoted here, has AREF below 64.

## Findings

- Each plant draw is `TEST = 0x5800d | AREF<<4`. For example, AREF 52 gives TEST_1 `0x5834d`, and AREF 10 gives `0x580ad`.
- TEST fields: ATE 1, ATST 6 (greater), AFAIL 0 (keep), DATE 0, DATM 1, ZTE 1, ZTST 2.
- ALPHA `0x8000000044`, ABE 1, ZMSK 0.
- The only field that differs from T58's `0x5840d` is AREF.
- Vertex alpha, on the 0..128 scale, seen most: 73, 28, 104, 25, 40, 22.
  - These are k for AREF 36, 14, 52, 12, 20, 11, with AREF = (int)(k/2).
- Plant vertex alpha overall ranges 21 to 105.

## Plant draws

Quoted from `plants.out.txt`. Texture TBP 0x3d51, PSMT8 512x256, nat10 palette upload 47. Each box is the screen box.

- AREF 12, box 196,52-245,165
- AREF 15, box 300,150-332,186
- AREF 21, box 260,73-356,182
- AREF 20, box 195,6-254,158
- AREF 11, box 531,59-596,199
- AREF 10, box 538,55-612,202
- AREF 14, box 486,67-640,204
- AREF 35, box 358,151-399,182
- AREF 36, box 263,0-334,188
- AREF 40, box 399,171-420,188
- AREF 41, box 366,43-537,193
- AREF 42, box 474,152-516,183
- AREF 52, box 429,0-531,220

Full line for AREF 52, verbatim:

`TBP 0x3d51 PSM 0x13 512x256 upload 47 n 280 box 429,-0-531,220 | TEX1 LCM 0 MXL 0 MMAG 1 MMIN 4 MTBA 0 L 0 K -6.250 | TEST ATE 1 ATST 6 AREF 52 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0`

- Other AREF values in the file (0, 1, 16) are on other pages (0x3aa2, 0x3480). They are not plant draws.

## How

- No natural pose had plants in the band. T58's dump had all plant draws at AREF 64.
- So `dump.py` writes the plant system's fade distances smaller, after the state loads.
  - Eco object +0xa0 (far) stays 300.
  - Eco object +0xa4 (near) goes from 200 to 0.
- The eco update 0x004702a0 reads both every frame (T67). On-screen plants therefore get fade bytes above 32.
- The plant draw 0x004730a0 builds TEST itself, as the game does. Only the distances change, not the draw code.
- The eco object was found in the state's RAM (`./kit state ram`) by `find_eco.py`.
  - Address 0x19bae00: far 300, near 200, scale 11.38.
  - Read back over PINE before the write: 300, 200, 11.38.
  - After the write: 300, 0.
- One-frame GS dump in PCSX2 copy 3, "Save Single Frame GS Dump" over AT-SPI, as in T58.
- Command, from the worktree:
  `KIT_PCSX2=3 ./kit pcsx2 with -- python3 journal/2026-12-22-T76-plant-fade-aref-gs-dump/dump.py <state.p2s> <out dir>`
  - Optional NEAR FAR args. Default 0 300.
- Reader, T58's `plants.py`:
  `python3 -I journal/2026-12-11-T58-glamis-gs-dump/plants.py <dump> ~/repos/openmx-mods/out/mods/tracks/mxvatv_nat10/Tex/Nat10eco.pst`
  - Output is in `plants.out.txt`.
- The dump is in the shared context, not in git: `~/repos/openmx/context/mxvatv-ps2/t76/nat10-fade-band.gs.zst` (5.8 MB).

## Track

- The state is not Glamis. It is nat10.
- It was copy 9's `SLUS-21104 (95BB1901).08.p2s.backup` in `~/repos/ps2-decomp-kit-slots/pcsx2/s9/PCSX2/savestates/`. T58 used the same file as Glamis.
- Both slot-8 files there were re-saved on 12-21 (18:43 and 18:52) by someone else.
- The backup now holds nat10. Only `Nat10eco.pst`'s palette matched an upload, out of every `mxvatv_nat*/Tex` eco `.pst`.
- The plant draw code is the same for every track, so the check stands.
- T58's Glamis recipe no longer gets Glamis from that file.

## Files

- `dump.py`: takes the one-frame GS dump with the distances changed (see How).
- `find_eco.py`: finds the eco object in the state's RAM.
- `plants.out.txt`: output of `plants.py` on this dump.
- `dump-frame.jpg`: the frame. A rider on a dirt track in woods, trees and bushes ahead.

## What failed first

- `plants.py` with the default `Nat03eco.pst` found no plant draws.
- That is how the track change showed.

## Not verified

- No dump of plants in the fade band at their own distances. The band was made by writing near 200 to 0.
  - The draw path is the game's. Only where the band falls is changed.
- Glamis was not dumped again. Its state is gone from copy 9's slot 8.
- The fade byte of each plant was not read from RAM.
  - That the draws are in the band rests on AREF below 64 and on the paired vertex alpha.
- Pairing vertex alpha to AREF is by value, not per draw. The reader collects plant colours over all draws.
- The species branch with record byte +0x40 == 4 (fixed fade) is not checked.
