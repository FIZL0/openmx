# R69: the truck is the split-screen model

Result: found. R53's parked truck uses the split-screen model. No game code changed.

## Asked

- Why R53's parked truck has a different inverse inertia from R48's.
- Whether a reset or a posed model causes it.

## Done

- Solved the truck's half extents back from R53's image inverse inertia.
- Compared the bounds of the two monster truck models on the disc.
- Ran a temporary test that loads the `_ss` model. The edit was undone and the probe test was deleted.
- Filed two follow-ups.

Nothing tried failed. The old guess, a posed model or a reset, is not the cause.

## Finding

- R53 booted two players (split screen).
- In split screen, the original builds the monster truck from `monstertruck\anim\monstertruck_ss.psg` in machine.res.
- R48 booted one player and used `monstertruck.psg`.
- The `_ss` model's tire box is a little smaller in y and z. That changes the inertia and the bounds centre.

## Evidence

- Half extents from R53's image inverse inertia: (7.24806, 6.32870, 9.46706).
- Half extents from R48's image: (7.24806, 6.35034, 9.48870).
- `monstertruck_ss.psg` bounds, unplaced: half (7.247997, 6.3287034, 9.467057), centre y 6.412238.
- `monstertruck.psg` bounds, unplaced: half (7.247997, 6.3503366, 9.48869), centre y 6.390605.
- y and z differ by 0.02163 in half (0.0433 full).
- The centre y difference, 0.021633, equals R53's higher spawn (141.4098 vs 141.38817).
- Inference from the numbers: the extreme nodes in the plain model (max z, min y) come from the tire meshes, so the tire box is the smaller one.
- Temporary test: `cargo test --release -p game-sim --test c16_fly r53`, with the `_ss` model loaded and `seat_truck` given own_inertia true, gave 7 passed, 0 failed, 2 ignored.
  - So the body inverse inertia, the collision object's copy and the tire mounts match the original to the bit.
- Other split-screen models in machine.res: monstertruck2_ss, buggy_ss, buggy2_ss, baja_ss, baja2_ss, biplane_ss, kiowa_ss.
  - buggy_ss bounds differ from buggy only in the last bits of x.
  - baja_ss bounds are identical to baja.
  - Tire node places differ in the last bits for all three cars.
- The shell (crates/openmx/src/vehicle.rs, `CarRide::new`) always loads the plain model by livery, also in split screen.
  - Comments there and in crates/game-render/src/car.rs say the port does not need the `_ss` models. That is true for looks only, not physics.
  - crates/openmx/src/main/split_contact_r53_tests.rs also loads monstertruck.psg.

## Not verified

- The original's code that picks `_ss` was not read. "Two players gives `_ss`" rests on R53 (two players) against R48 (one player) images.
- Whether driven (not parked) cars, the biplane and the helicopter take their physics from `_ss` models in split screen. Not checked. Out of R69's question.
- The c16_fly check (seat_truck with own_inertia true for R53) was run only with the temporary edit. It lands with follow-up T32, because R69 may not change code.

## Follow-ups

- T32: R53's lone-Sim test still loads `monstertruck.psg` and passes own_inertia false. Load `monstertruck_ss.psg`, make it true, and remove the old comment and the unused false path.
- B106: the shell loads the `_ss` model for physics when two or more players. The drawn model stays the same.

Next: T32 (fix the c16_fly test), then B106 (split-screen physics model in the shell).
