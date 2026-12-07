# F112 — The golf cart driver's first tick and centres of mass

Result: done. The golf cart's driver now holds all five boxes from its first tick, as SLUS-21104 does. Its 18 centres of mass match SLUS-21104's rider model bit for bit.

## What I did

- Traced SLUS-21104's riding entry, `atv 0x004eef40` (MX Unleashed's is boot `0x0024c490`).
  - It writes its world from actor `+0x544` and `+0x54c`, 27 times a second.
  - It enables the pelvis box (actor `+0x578`) with 1.
  - If actor `+0x4f0` is set, it enables the other four boxes (`+0x57c`, `+0x580`, `+0x584`, `+0x588`). Otherwise it turns them off.
  - In MD39a's golf image, `+0x4f0` is 1.
  - So SLUS-21104's first physics step already holds all five boxes, at rate 27.
- `crates/game-render/src/car.rs`:
  - `GolfDriver::step` no longer runs `Riding::step` on the first tick. That call held only the pelvis box, at MX Unleashed's rate 25.
  - Every tick, the first included, now runs the same path: look clocks, mode machine, five-box physics at `GOLF_RIDE_WORLD`.
  - New private outside `GolfEntry` does the first tick's riding entry pose. It poses every bone still at the skeleton under the request's frame, and resets there. `Riding::step`'s entry does the same for a body with no drawn matrices.
  - The actor's clip is set to 0 on the first tick, as `Riding::step` does.
- Centres of mass:
  - SLUS-21104's rider model is `Rider\Anim\mrider.psg`. Its name is in `golf.ee.bin`'s strings.
  - Pulled it off the MX vs. ATV iso with `bsdtar -xf` on `MXVSATV.PSR`. Read the PSR directory: entry `Rider\Anim\mrider.psg`, 59927 bytes, sector 574002.
  - The disc's `mrider.phy` is byte-identical to the shared context's `mxvatv-ps2/md37a/mrider.phy`.
  - Copied `mrider.psg` to the shared context as `mxvatv-ps2/md37a/mrider.psg`.
- `Body::ragdoll_rig` over SLUS-21104's `mrider.psg` and `mrider.phy` gives all 18 `MXVATV_RIDER_COFG` values bit for bit.
  - MX Unleashed's thq1 model is up to 0.424 ft off. The doc said 0.37. Fixed to 0.42.
- Kept `MXVATV_RIDER_COFG` as numbers in `car.rs`. The car pack has no `mrider.psg`, so the numbers stay. The doc now names `mrider.psg` as their source.
- New test `mxvatv_rider_centres_of_mass_are_slus_21104s_mrider_model` in `crates/openmx/tests/mxvatv_car_driver_seat.rs`.
  - It proves the numbers equal the model's.
  - It proves the game's kit (`mxvatv_rider_rig` over thq1) carries them.

## Checks

- `mxvatv_car_driver_seat.rs`: 6 passed, including the new test.
- Settle: worst bone is still 7, at 0.0054 ft over ticks 60–240. Under the 0.01 ft limit.
- `mxvatv_golf_driver.rs`: 2 passed.
  - Pelvis is at most 0.001 ft out of its box.
  - Limbs are at most 0.371 ft off.

## Tried that failed

- A helper script written to the session scratchpad was refused by the worktree fence. I used `target/f112` instead.

## Not verified

- The first tick itself was not compared with SLUS-21104 running its riding entry in the interpreter. The image's body is already placed. Unplacing it needs the actor's placed and prev-mode fields at SLUS offsets.
- Only the settled result, from tick 60 on, is checked.
- The game's free09 golf cart ride was not re-shot for F112. F104c, next on this branch, shoots it.

## Next

- F111: SLUS-21104's `mrider.phy` in the car pack could also carry `mrider.psg`. Then the game reads the centres off the file.
