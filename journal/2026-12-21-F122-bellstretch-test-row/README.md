# F122: BellStretch TEST row, and the 0x5878d pass packet (next try after R101)

## Result

Done already by tasks on main, re-checked here. No new dump taken.

- **TEST row of a BellStretch draw:** `0x5878d`: ATE 1, ATST 6 (greater), AREF 120, AFAIL 0, ZTE 1, ZTST 2.
  - From T77's dump `~/repos/openmx/context/mxvatv-ps2/t77/glamis-bellstretch.gs.zst` (state `glamis-freeride.p2s` beside it).
  - Camera aimed at Billboard_Bell_Stretch Model153 (2819.9, 419.8, 2434.4 in `Env/nat03/Nat03.scn`). See T77's journal.
  - Re-run here: `python3 -I journal/2026-12-21-T79-bellstretch-test-row/bell.py`. It prints the same line as T77 and T79:
    `TBP 0x3d51 PSM 0x13 256x256 upload 40 n 106 ... | TEST ATE 1 ATST 6 AREF 120 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0`
- **What the 0x5878d pass packet is (R101's frame):** nat03eco's own pass packet, its `.psm` AREF 120 passed through.
  A later TEST write (AREF 64) replaces it before any plant vertex. See R101's journal.
  BellStretch draws with the same value, so in a frame with BellStretch in view, 0x5878d also draws.

## Why no new work

- The brief said the prop's place was unknown and no camera state existed. T77 found both (the `.scn` places, the ride camera at 0x1271ac0) and took the dump. T79 read it again.
- Taking another dump would only repeat T77.

## Not verified

- Models 197 and 223 and the stadium (sm02) BellStretch: not dumped (same gaps as T77). Not asked.
- Nothing was run in PCSX2 here; only the existing dump was read again.
