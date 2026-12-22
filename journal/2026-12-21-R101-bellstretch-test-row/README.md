# R101: BellStretch TEST row, and what the 0x5878d pass packet is

## Result

PARTIAL. The 0x5878d packet is identified. The BellStretch TEST row is still not obtained.

## What the 0x5878d pass packet is

It is the pass packet of `nat03eco.psm`, the plant material itself (alphaReferenceValue 120, no alphaTestOnOff). Evidence, from T58's dump (`testrows.py`, output in `testrows.out.txt`):

- The TEST write of 0x5878d (ATE 1, ATST 6, AREF 120, ZTE 1, ZTST 2) is followed at once by TEX0 `0x2007a9a625323aa2`: TBP 0x3aa2, PSM 0x13, CBP 0x3d4d.
- TBP 0x3aa2 is the plant texture base. CBP 0x3d4d holds the palette of upload 69, which equals `Nat03eco.pst`'s palette.
- Then TEST 0x5840d (AREF 64) is written, with no vertex kicked in between (138768 before and after). All 2109 plant vertices draw under AREF 64.
- So 0x5878d is nat03eco's own pass packet, `.psm` value 120 passed through unchanged. A later TEST write replaces it with AREF 64 before any plant vertex. This is what R100 found (the writer, pc 0x004735cc).
- It draws nothing because it is overwritten before the plant draw, not because it belongs to a different material.
- It also says: a material with ATE absent from its `.psm` (nat03eco) still gets ATE 1 in its pass packet. It does not give ATE 0. This weighs against R97's "default descriptor ATE 0" for the pass packet. The draw's final TEST (ATE 1, AREF 64) is what counts.

Other TEST values in the frame, in write order: 0x5801d (AREF 1), 0x5810d (AREF 16), then the above. Counts of writes in the first frame: 0x5800c 25, 0x5800d 21, 0x5840d 19.

## BellStretch TEST row

Not obtained.

- T58's dump has no BellStretch draw. Checked again here: no upload in its frame matches `BellStretch.pst` (BellBanner, BaleBell, BellNat and Nat03eco do match).
- `BellStretch.psm`: alphaBlendingOnOff 1, alphaReferenceValue 120, no alphaTestOnOff. Same as nat03eco's, so by the finding above its pass packet should read ATE 1 AREF 120 too. That is a guess from the packet, not a measured draw.
- BellStretch's place in the Glamis map is not known. In the nat03 RAM image (`extracted/mxvatv/ram/nat03-2026-12-10.bin`) the name only occurs in the file-name tables (0x7a4c69, 0x8c0d44), not next to a model or a position. Finding the model that uses it needs a trace from the material table to the placed prop, and then a camera pose or state at that prop.
- A new dump needs PCSX2 on the desktop (`dump.py` presses menu items over AT-SPI) with a state whose camera sees the prop. I had no such state and no position to put one at, so I did not start a dump. The existing T77 and T79 ask for the same dump; I filed nothing new.

## Files

- `testrows.py`: `plants.py` of T58 plus a log of TEST and TEX0 writes. Run: `python3 -I testrows.py <dump.gs.zst>`.
- `testrows.out.txt`: its output on `context/mxvatv-ps2/t58/glamis-bushes.gs.zst`.

## Next

Find the BellStretch prop's model and placement (search the nat03 world's model table for the material index of `BellStretch.psm`), make a state with the camera there, then run T58's `dump.py` and `testrows.py`.

## Not verified

- The TEST row of a BellStretch draw (needs a new GS dump with the prop in view; the prop's position is unknown, and no state shows it).
- That nat03eco's palette is what sits at CBP 0x3d4d at the 0x5878d write: inferred from upload 69 (the nearest palette upload, which matches `Nat03eco.pst`), not read from GS memory.
- Nothing was run in PCSX2.
