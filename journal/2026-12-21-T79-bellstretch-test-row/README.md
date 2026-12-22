# T79: BellStretch TEST row from a GS dump (R100's skipped check)

## Result

PASS. A BellStretch.psm draw at Glamis (nat03) draws with TEST_1 0x5878d:

- ATE 1, ATST 6 (greater), AREF 120, AFAIL 0 (keep)
- DATE 0, DATM 1
- ZTE 1, ZTST 2
- ALPHA 0x8000000044, ABE 1, ZMSK 0

What this means:

- BellStretch keeps its .psm alphaReferenceValue 120.
- The alpha test is on, even with no alphaTestOnOff in its .psm.
- In this frame, only the plant draw (0x004730a0) swaps in its own AREF: 64 at full fade (R100/T67).

## How

- I did not take a dump myself. The dump is new: T77 (same check, for R98) took it in the same run, at 19:50 on 12-21, with BellStretch in view.
  - It is in the shared context, not in git, so it stays whether or not T77 lands: `~/repos/openmx/context/mxvatv-ps2/t77/glamis-bellstretch.gs.zst`
  - T77's journal is in the merge queue.
  - Its state `glamis-freeride.p2s` sits beside it.
  - Its own result: TEST 0x5878d.
- I read that dump with T58's reader. I matched it by BellStretch.pst's palette.
  - Command: `python3 -I journal/2026-12-21-T79-bellstretch-test-row/bell.py`
  - bell.py finds the dump by a glob. The context guard refuses a command that names a big context file.
  - bell.py runs `journal/2026-12-11-T58-glamis-gs-dump/plants.py` with `BellStretch.pst`.
- Uploads that match BellStretch.pst:
  - Upload 39 (0x3ea6, 64 bytes, from file offset 1052).
  - Upload 40 (0x3ffc, 1024 bytes, the palette at offset 8).
- The match is by bytes, not by address. BellNat used the same CBP 0x3ffc in T58's frame, but its palette bytes differ from BellStretch's (its first 64 bytes are not BellStretch's), so upload 40 is BellStretch's.
- The draw line, verbatim:
  `TBP 0x3d51 PSM 0x13 256x256 upload 40 n 106 box 55,-31-722,292 | TEX1 LCM 0 MXL 5 MMAG 1 MMIN 5 MTBA 0 L 0 K -6.250 | TEST ATE 1 ATST 6 AREF 120 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0`
- Where BellStretch stands: three Billboard_Bell_Stretch models in `Env/nat03/Nat03.scn` of the mxvatv_nat03 mod.
  - Model153 at 2819.9, 419.8, 2434.4
  - Model197 at 1899.7, 402.4, 3097.0
  - Model223 at 2937.4, 432.4, 2553.5
- T58's old frame's Bell billboard is BellNat (TEST ATE 1, ATST 5, AREF 80, AFAIL 1). It is not BellStretch.

## Side notes (not asked, not acted on)

- BellStretch's draw has MXL 5 with K -6.25. Its .psm says MipMap_1 = 2 and K = -100.0.
- T77 is the same check. When both land, the journals say the same.

## Not verified

- One frame, one pose, one dump (T77's).
  - The dump was not retaken here. T77's is minutes old and from the same game build.
- That the matched upload is BellStretch rests on the palette bytes and T77's own match.
  - It does not rest on the vertex positions against the .scn places.
