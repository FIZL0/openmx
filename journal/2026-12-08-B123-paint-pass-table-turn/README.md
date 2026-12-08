# B123: free09's paint passes turn by the curve table's entry, as the original's do

- R88 (journal/2026-12-08-R88-free09-layer-shift) found the original takes each paint pass's cos and sin of `Angle` off its 6000-entry table, uncorrected.
- The port now does the same (`CurveTable::coarse` via `atv_plant::coarse`), masks included.
- The splat.rs module docs no longer speak of a fixed shift of about 4 feet.

## Before and after

- Test: `splat::tests::each_pass_turns_by_the_tables_entry_below_its_angle`, Angle 30, 45 and 0.
- On main's code it failed at Angle 30 (`before.txt`): exact sine/cosine, not the table's.
- After the fix it passes. It also checks the table turn trails the exact one by R88's 0.644, 0.181 and 0.524 mrad.

## Not verified

- No new free09 GS-dump comparison or screenshot: R88 already measured the remaining offset (0.42 ft) with this turn.
