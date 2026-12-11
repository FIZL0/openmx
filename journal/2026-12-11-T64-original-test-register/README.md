# T64: the original's TEST register from a GS dump

Result: fixed (checked). The check R97 skipped is done. MX vs. ATV draws the Glamis plants with the alpha test ON: TEST is ATE 1, ATST 6 (greater), AREF 64, AFAIL 0 (keep), ZTE 1, ZTST 2. R97's "test off" reading is wrong for this draw.

## What I did

- Took no new dump. T58 had already dumped the original at Glamis: `~/repos/openmx/context/mxvatv-ps2/t58/glamis-bushes.gs.zst` (6.3 MB).
- Ran T58's reader on it again myself:
  `python3 -I journal/2026-12-11-T58-glamis-gs-dump/plants.py ~/repos/openmx/context/mxvatv-ps2/t58/glamis-bushes.gs.zst`
- The output matches T58's `plants.out.txt` byte for byte.
- The plant draw (nat03eco palette, TBP 0x3aa2, PSMT8 512x256, 2109 vertices, box 93,106 to 604,235) reads:
  `TEST ATE 1 ATST 6 AREF 64 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044`
- B153 (plant test at greater than 64) already landed on that finding. Nothing new to file.

## Not verified

- One frame, one pose (Glamis' hill). Other tracks, plant kinds and poses were not dumped. T58 lists the same limit.
- Where the 64 comes from (the `.psm` says 120) is not traced in the ELF. Not in this check's scope.
