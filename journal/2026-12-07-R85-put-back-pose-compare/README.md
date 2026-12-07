# R85: the race put-back pose matches the original exactly

Result: fixed (the comparison is done; the poses match; no product change needed).

## What was checked

- Image: `context/states/s282c-sx01-race.ee.bin` (live sx01 race, 4 riders).
- The four cards and the race track were loaded into the port, as `crates/game-sim/tests/ai/race_sx01.rs` does for C31.
- For each card, `RaceRules::computer_aim` then `race::aim_back` ran.
- The output was compared with each bike's stored values:
  - `+0x3b0` (spot)
  - `+0x3c0` (facing)
  - `+0x3d0` (up)
- Manager's aim-ahead distance (`+0x104`) is 45. The port's supercross rules use the same value.
- World: sx01 terrain read off the disc (`world::Ground`). No props.

## Results

- All four bikes: spot 0 ft apart, facing 0, up 0.
- The printed f32 values are identical, including w.
- The task asked for within 0.01 ft. The match is exact.
- The aim spot the port computes equals the card's own stored aim on all four.
- The terrain alone was enough for all four spots. No prop was needed to get a match.

Spots (bike address, then x, y, z):

| Bike | x | y | z |
|---|---|---|---|
| 917cd0 | 487.637 | 90.867 | 715.486 |
| 980960 | 101.829 | 90.000 | 448.543 |
| 10d23e0 | 495.945 | 92.707 | 715.631 |
| 121d5e0 | 527.439 | 92.523 | 716.183 |

## What was done

- Test written and run: `cargo test -p game-sim --test ai r85 -- --nocapture`. It passed.
- The review found it only failed on a wrong spot. It now fails on facing or up too (w included), and passed again.
- Not landed. Research tasks may not change code.
- The whole change is saved as `test.patch` in this folder. Apply it with `git apply`.
- `race::aim_back` is crate-private, so the patch makes it `pub`.
- The task named `crates/game-sim/tests/ai.rs`. The real file is `crates/game-sim/tests/ai/main.rs`.
- T33 lands the test.

## What went wrong

- The first `git apply -R` left a stale index entry for the new file. It came from `git add -N`. Unstaged it.
- Nothing else failed.

## Not verified

- Only one image, one moment, one track (sx01). All four bikes were on the main path.
- Refused spots (steep ground, blocked ring) were not exercised.
- Spots lifted onto a prop were not exercised. The world had no props.
- The hand reset and the wreck reset in a race were not compared. Same as F109.

## Next

- T33 lands the test.
