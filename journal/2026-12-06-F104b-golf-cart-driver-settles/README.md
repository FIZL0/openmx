# F104b — The golf cart's driver settles to SLUS-21104's bones

Result: done. The golf cart's driver is now SLUS-21104's riding body in the port. At rest it settles within 0.0054 ft of the original's bones. The game does not use it yet (F110).

## What I did

- `crates/game-render/src/car.rs`: new `GolfDriver`.
  - It wraps MX Unleashed's riding body (`game_sim::ragdoll_riding::Riding`).
  - It uses SLUS-21104's foot offsets (`GOLF_FOOT_POINTS`, from the golf actor at `+0x400` and `+0x410` in MD39a `golf.ee.bin`).
  - It uses SLUS-21104's riding world (`GOLF_RIDE_WORLD`): 3 passes, rate 27, world at actor `+0x27c`.
  - It has the five `golfcart.phy` boxes, each on its own part (`GOLF_BOX_PARTS`, built on F104a's `ragdoll::PartBox` list).
  - It steps through `Riding::stepped`. The ragdoll step is done in `car.rs`.
- The actor was not given a list. The snapshot wire is unchanged.
- The ride kit is built from SLUS-21104's `mrider.phy` (shared context `mxvatv-ps2/md37a`) over the thq1 body.
  - It uses SLUS-21104's 18 centres of mass (`MXVATV_RIDER_COFG`, read from each part's body `+0x1a0` in the image). This is `mxvatv_rider_rig`.
  - MXU's thq1 model gives other centres for the DefaultCG parts (head, shoulders, arms, hands, feet). They differ by up to 0.37 ft.
- The request is the cart's own. It holds: rows, frame `+0x60`, velocity, rates, hands `+0xc0` and `+0xd0` (that is car `+0x7f0..`), feet, centre, quat and phase.
- The skeleton for the spring (`Golf_steer` at the phase, `golf_driver_posed`) hangs at the request's own frame.
  - SLUS-21104 places a ridden request at its base (`+0x1b0`, zero on the cart).
  - Hanging it at the pelvis box instead missed by about 1 ft.
- Test `mxvatv_golf_driver_settles_in_the_cart_to_slus_21104s_bones` in `crates/openmx/tests/mxvatv_car_driver_seat.rs`:
  - 240 ticks.
  - The worst of the 22 bones is 0.0054 ft (bone 7), from tick 60 on.
  - Asserted under 0.01 ft.
- `mxvatv_steer_unheld` doc: updated, since the golf cart's driver is still on the plane's held clips in the game.
- Filed F110: drive the golf cart's driver in the game with `GolfDriver`.

## Dead ends

- Pelvis-box hang: about 1 ft off.
- thq1 centres of mass: 0.021 ft off. Over the bar.

## Not verified

- The game does not use `GolfDriver` yet (F110). Nothing is seen on screen.
- Only the one golf image at rest, wheel centred, was proved. A moving or steering cart was not.
- The feet holds are kept on with the request's `looking = true`. This stands in for SLUS-21104's `rec+0x12c` switch. The port's mode machine reads that switch differently.

## Next

- F110: drive the golf cart's driver with `GolfDriver` in the game.
