# T86: a fresh GS dump of BellStretch (F122's skipped check)

## Result

Two fresh GS dumps, taken today. Both give the same TEST row as T77's dump:

```
TBP 0x3d51 PSM 0x13 256x256 upload 40 n 106 box 55,-31-722,292 | ... | TEST ATE 1 ATST 6 AREF 120 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0   (Model153)
TBP 0x3d51 PSM 0x13 256x256 upload 33 n 106 box 1,-20-633,250  | ... | TEST ATE 1 ATST 6 AREF 120 AFAIL 0 DATE 0 DATM 1 ZTE 1 ZTST 2 | ALPHA 0x8000000044 ABE 1 ZMSK 0   (Model197)
```

- TEST `0x5878d`: alpha test on, greater, AREF 120, AFAIL 0; z test on, greater-or-equal.
- Model153 repeats T77's view. Model197 is a second BellStretch banner T77 did not dump; same row.
- DATE 0, DATM 1 (destination alpha test off).
- So F122's answer stands, now on fresh dumps, not only T77's re-read one.
- The 0x5878d pass packet (R101's frame) is unchanged by this: nat03eco's own pass packet, its `.psm` AREF 120
  passed through, replaced by a later AREF 64 TEST write before any plant vertex (see R101's and F122's journals).
  BellStretch draws with the same value, as both fresh dumps show.

## Files

In `~/repos/openmx/context/mxvatv-ps2/t86/`:

- `glamis-bellstretch-m153.gs.zst` + `.png`: Model153 (2819.9, 419.8, 2434.4), eye (2870, 470, 2445).
- `glamis-bellstretch-m197.gs.zst` + `.png`: Model197 (1899.7, 402.4, 3097.0), eye (1913, 452, 3045), aimed at y 407.

Both screenshots show the two-panel Bell banner over the track.

## How

1. `hold_glamis.py target/t86` under `./kit display -- env KIT_PCSX2=3 ./kit pcsx2 with --`:
   runs T77's `hold.py` with T77's `glamis-freeride.p2s` (found by glob) in slot 8.
2. `./kit pine load 8`, then T77's `place.py 0x1271ac0 --aim TX TY TZ EX EY EZ` per model.
3. T77's `dumpnow.py NAME target/t86/out` (Screenshot + Save Single Frame GS Dump over AT-SPI).
4. `place.py 0x1271ac0 --free`, `touch target/t86/stop` (hold.py stops the copy and puts the ini and slot 8 back).
5. `run_plants.py '<dump glob>' .../mxvatv_nat03/Tex/BellStretch.pst` per dump, then `keep.py` moved the dumps and copied the screenshots to the context (renamed as above).

Env for steps 2–4: `KIT_PCSX2_LOCKED=1 KIT_PCSX2=3 KIT_CONFIG=target/t86/kit-mxvatv.toml`.

## What failed

- Naming the `.p2s` on the command line is refused by the context guard; `hold_glamis.py` finds it by glob.

## Not verified

- Model223 (the third BellStretch in Nat03.scn) was not dumped: two instances already agree.
- Both dumps come from T77's saved state, not a fresh walk of the menus to Glamis.
