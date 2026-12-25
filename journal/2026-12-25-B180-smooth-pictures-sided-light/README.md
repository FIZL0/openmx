# B180: MX vs. ATV's smooth plant pictures are lit from every side alike

## What it was
- Under the default smooth plant setting, the far plants' pictures were lit evenly from every direction.
- The side the sun is on was not lit more than the shaded side.
- B179 fixed this light for the `--plants original` setting. The smooth setting's pictures still had the flat light.

## Reproduced (before the fix)
- Check failing on main before the fix: R106's shoot.sh and T104's bushes.py read lm-bleacher_long "on the dune, right" at 1.16 (`--foliage original`) and 1.15 (default cut-out leaves), outside 0.90 to 1.10.
- Built from main's code at 963d6d600.
- The new test `a_smooth_picture_is_lit_by_the_side_the_sun_is_on` fails on main's eco.rs. It finds 2 columns with one light, and wants 3.
- Tables are in numbers.md.

## Fix
- `crates/game-render/src/eco.rs`: Grove::load now lights the pictures before match_billboards.
- match_billboards makes the matched picture from the plain one as it stands, columns and light included.
- A sided picture takes SIDED_PAINT_SHARE = 0.5 of the paint, as a power.
- MX Unleashed's pictures have no sided light. They keep the full paint and one light.
  - Test: `a_plain_smooth_picture_keeps_one_light`.

## Tried
Far rows, from the table in numbers.md. Each cell is the original's leaves / the default cut-out leaves.

- Full paint: 1.00 to 1.15 / 0.99 to 1.14. Fails.
  - centre-s "right of the board" reads 1.15 / 1.14, above 1.10.
  - With cut-out, lm-bleacher_small "left of the stand" also reads 1.12.
- No paint: 0.95 to 1.09 / 0.94 to 1.08. Passes.
- Half paint (chosen): 0.97 to 1.10 / 0.95 to 1.08. Passes all 10 in both.
  - Highest is the ridge "left of the dip". The unrounded 1.0953 comes from the trial build of the same formula.
  - Dune row: 1.04 / 1.02.
- Far mean, original / cut-out:
  - Before: 1.02 / 1.02.
  - Full paint: 1.06 / 1.06.
  - No paint: 1.02 / 1.01.
  - Half paint: 1.04 / 1.03.
- Near rows do not change with the fix.

## Hand-over check
- Probe: handover.rs, on the software renderer.
  - One bush of each of Glamis' 9 species, 8 sides.
  - Ride through the 200 to 300 ft band at 2 ft a frame.
  - Measure the largest frame-to-frame change in the bush's mean brightness.
- Cut-out leaves, largest change:
  - Main 3.9%.
  - Full paint 3.2%.
  - No paint 4.1%.
  - Half paint 3.5%.
  - Model or picture alone 3.8%.
  - So there is no jump.
- Picture and model brightness, mean of 8 sides, range over species:
  - Main 0.89 to 1.08.
  - Full paint 0.87 to 1.05.
  - No paint 0.77 to 1.15.
  - Half paint 0.82 to 1.07.
- By side, the spread is wider now. Half paint: 0.70 to 1.31. Main: 0.76 to 1.22.
  - The picture has a lit side and a shaded side.
- With `--foliage original`, worst frame change:
  - Main 10.0%. Half paint 11.6% (nat03_bushf).
  - bushg: 3.2% to 5.3%.
  - Both were measured against a black background. See-through edges mix with it, so the numbers run higher.
  - This is a little worse in that setting. It is not the players' default.

## Decisions
- Half paint.
  - It passes the brightness check in both leaf modes.
  - It keeps the hand-over steps no bigger than they are today.
- No paint would be nearest the original. But a species' picture would be up to 23% darker than its model on average.
- Pictures are not committed. They show the original.

## By eye
- The dune crop now looks like the original's. Before, it was pale.

## Tests
- game-render's whole test suite passes: `./kit display cargo test -p game-render`.

## Reproduce
Run from the worktree root.

1. Follow R106's README steps for shoot.sh and the no-plants shots.
2. Measure the bushes with T104's bushes.py. The tables are in numbers.md.
3. For the hand-over, copy handover.rs to `crates/game-render/examples/`.
   - Run `cargo run --release -p game-render --example handover -- TRACK_DIR cut` (or `original`).
   - Then remove the copy from `examples/`.

## Not verified
- The hand-over on the GPU. It was measured on the software renderer only. The GPU was checked with still shots.
- A phone or other GPUs.
- MX vs. ATV maps other than Glamis. All maps with the Eco scales should take this light, but none were checked.
- Shots were not taken on the software renderer.
