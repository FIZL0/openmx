# F110 — The golf cart's driver rides in the game

Result: done. In the game, the MX vs. ATV golf cart's driver now runs on SLUS-21104's riding body (`GolfDriver`, from F104b). It sits in the seat with hands on the wheel. The game still rides on MX Unleashed's `mrider.phy`, not SLUS-21104's (see Next).

## What I did

- `crates/game-render/src/car.rs`:
  - `GolfDriver` no longer keeps its own rng. It draws on the riding body's rng through a new `Riding::stepped_with_rng` in game-sim's `ragdoll_riding.rs`, so after the riding entry it continues the same stream.
  - `GolfDriver` runs the look clocks each tick (`Look::tick`, now public in `ragdoll_body.rs`).
  - `GolfDriver` skips the mode machine when the request is not live (body unplaced), as `Actor::tick` does.
  - `GolfDriver` sets the tail's impact each tick.
  - `GolfDriver` keeps the last tick's main rest. Before, it used this tick's (F104b review, B42).
  - New `GOLF_BOXES` and `golf_boxes(phy)`: reads the cart's five `[Animation]` boxes from its `.phy`.
  - New `GOLF_HOLDS` and `golf_holds(model)`: reads `Dummy_Hand_L`, `Dummy_Hand_R`, `Dummy_Foot_L` and `Dummy_Foot_R` off the cart model.
  - New `GolfCart {frame, velocity, rates, phase}` and `golf_request(cart, holds)`: builds the riding request each tick from the live cart.
- `crates/openmx/src/main.rs`:
  - New `MxvatvGolf`: holds the kit, the `Golf_steer` clip, the five boxes, the holds and one `GolfDriver` per seat.
  - `mxvatv_golf()` builds it for the golf cart only. It prints which `mrider.phy` it rides on.
  - `MxvatvGolf::step` runs each simulated tick, after the pilot's lean.
  - The request's pitch and pose use the pilot lean's phase (car `+0x8d0`), the phase the driver is drawn at. Before, the raw steer phase fed the request.
  - `mxvatv_car_drivers` draws the driver off the body's nodes once it is placed. Until then it keeps the held path.
  - One-time log line: "P1's driver is placed in the cart, drawn off the riding body".
- `crates/openmx/src/main/ride.rs`: three hooks. Build, step each tick, and pass to the draw.
- New test `crates/openmx/tests/mxvatv_golf_driver.rs`.

## Decisions

- The drivers live on the shell's draw side, not in the sim snapshot.
  - MX vs. ATV cars ride offline only. There is no rewind.
  - The driver writes nothing back into the cart.
  - `GolfDriver` needs game_render's skeleton and clips.
  - So there is no snapshot or MAGIC change.
- The rider file is the car pack's `Rider\Anim\mrider.phy` if it is there. Otherwise it is MX Unleashed's `mrider.phy` off the disc.
  - The pack does not carry SLUS-21104's `mrider.phy` yet.
  - MX Unleashed's joint springs differ, so the driver moves a little differently.
- The floor is a flat world far below, at y = -10000, as in F104b's settle test. The cart's boxes hold the driver.

## Checks

- Request from the golf image (MD39a, cart as left in the golf image):
  - Rows, centre, velocity, rates and phase match SLUS-21104's request at car `+0x730` bit for bit.
  - Speed and quat are within 1e-5.
  - Hands and feet are within 0.0009 ft: Dummy_Hand_L 0.00090, Dummy_Hand_R 0.00070, Dummy_Foot_L 0.00035, Dummy_Foot_R 0.00055.
  - The five boxes match the cart's own copy at `+0x1640` within 1e-6.
- Moving and steering cart (360 ticks, 30 ft/s, steer swinging, yaw rate 0.6 × steer):
  - Pelvis is at most 0.001 ft out of its box.
  - Each limb is checked against its own hold. Bone 11 holds Dummy_Hand_L, bone 15 Dummy_Hand_R, bone 18 Dummy_Foot_L, bone 21 Dummy_Foot_R.
  - Worst is still 0.371 ft. The image at rest has them up to 0.33 ft off.
  - Limits: 0.05 ft for the pelvis, 0.45 ft for the hands and feet.
- `mxvatv_car_driver_seat.rs` stays green. F104b's settle is still 0.0054 ft worst (bone 7) at ticks 60–240, with the rng and main-rest change.
- Headless shell shot:
  - Built the `mxvatv_cars` pack with import-atv from openmx-mods branch `openmx-F102`, which carries `Golf_steer`. It went into `target/f110/mods`.
  - Rode free09 with `--mxvatv-car golfcart` on a hand-written tape. The tape switches into the cart at tick 30, gasses, and steers right after tick 70.
  - Shot at tick 140, from beside. The driver sits in the seat with hands on the wheel. The cart is mid-air while steering.
  - The log said the driver was placed and drawn off the riding body.

## Tried that failed

- First box check compared PelvisBox to the decimal literal 4.15 bit for bit. The `.phy` parse is one bit off the literal. The test now compares to the cart's own copy within 1e-6.
- `--camera` with track preset names does not move the car's camera. I used `--shot-pose` instead.

## Still open

- Look clocks, live and the tail now run.
- Still left:
  - The first tick runs `Riding::step` with the pelvis box alone. Filed as F112.
  - The 18 centres of mass come off the golf image, not SLUS-21104's rider model. Filed as F112.
  - SLUS-21104's `mrider.phy` in the pack is filed as F111.

## Review

- The spec review asked for the sim side (snapshot, MAGIC). I kept the driver on the draw side on purpose: cars are offline only, and the driver writes nothing back.
- Fixed from review:
  - The rng.
  - The look clocks.
  - `live`.
  - The tail.
  - One phase.
  - The per-limb check.
  - A doc line that wrongly said the centres of mass were SLUS-21104's.

## Not verified

- Online: not checked. Cars are offline only.
- The game with SLUS-21104's own `mrider.phy`: the pack does not carry it yet.
- Players' installed `mxvatv_cars` packs built before F102 have no `Golf_steer`. There the driver keeps the held path. The log says why.
- Split-screen with two golf carts: not ridden.

## Next

- import-atv carries SLUS-21104's `mrider.phy` in the car pack, so the game rides on it. File this as a follow-up for import-atv.
