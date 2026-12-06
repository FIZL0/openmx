# B81b: R53 row 387, the truck held with the bones

reproduced: yes. Cause found; the bones were not it.

## Before

`before-held-426.txt` comes from `r53_bones_beside_the_original` with `R53_BONES_HELD=426` and `R53_BONES_TO=427`, on main's code (release build):

- Row 387: worst bone is 16, at 0.00049 ft. Bone 17 is off too.
- Rows 385, 392, 399, 405: 2e-5 each (bones 17, 11, 0 and 17).
- Rows 350 to 427, all others: 0.

## How it was found

- The doll's flags show stiff 0 on 385 to 387. So no joint torques act there. This is not B81a's cause.
- Bones 16 and 17 are off in place only. Their velocity matches.
- Collision 7 starts touching on 387.
- Added a probe, `probe.diff`, in `r53_ride_held`.
  - It prints the Sim's truck body and P2's wreck bike body.
  - It prints them beside the original's node update replay, after each tick.
  - Position, velocity, quat and rates, bit for bit.
- Output: `truck-and-wreck-bike-ticks-348-375.txt`.

## Finding

- The truck and the wreck bike match the original bit for bit after every tick from 348 to 372.
- The truck sleeps from 364 to 372 in both.
- On tick 373 (row 374) they touch a second time. Both part by about an ulp.
  - Wreck bike: v.x -1.214117 against -1.2141168. Rates differ by about 2e-7.
  - Truck: v.x -0.17697169 against -0.17696555. rates.y 0.032085806 against 0.03208504.
- The gap grows to about 1e-5 ft/s by tick 382.
- The bones match the original bit for bit by then.
- They strike the truck late, on 385. The truck is not the original's truck by then.
- That gives row 387's 0.00049 ft.

## Proof

- Seat the truck on the original's every held tick, with no other change (the test's `seat_truck`).
- Every row from 350 to 427 is then 0.
- Row 349 is the entered pose's known 2.3 ft. The hold starts there.

## Fix

- `r53_ride_held` in `crates/game-sim/tests/c16_fly.rs` seats the truck on the original's each tick it holds the bones.
- Docs of `R53_HELD` and `r53_ride_held` are updated.
- No product code changed.
- `ragdoll.rs` and `r53_doll.rs` are unchanged.
- The default hold (349) is unchanged.
  - The truck is asleep and bit-equal to the image there.
  - The `c16_fly` suite checks it.

## After

- `after-held-426.txt`: every row from 350 to 427 is 0, row 387 included.

## Filed

- B97: the wreck bike and truck's second touch on tick 373 parts by an ulp. Find its first differing input.

## Tests

- `cargo test -p game-sim --test c16_fly`: passes (22 tests).

## Not verified

- The whole gate `cargo test` is run by agent-runner done.
- Rows print at 5 decimals. "0" means under 5e-6 ft. Not checked bit for bit.
- The unheld drift (0.0055 ft by 410) is not re-measured. The default hold does not reach the truck's touch.

Next: B97, the tick 373 touch of wreck bike and truck.
