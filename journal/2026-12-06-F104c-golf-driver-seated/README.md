# F104c — The golf cart's driver is seated with the riding body

Result: done. The MX vs. ATV golf cart's driver now sits in the seat on SLUS-21104's five-box riding body. The code is in F110, commit `ff7f7089e` on this branch. See `journal/2026-12-06-F110-golf-driver-in-the-game/README.md`.

## What changed

- The driver steps in the cart each frame, with the five boxes.
- The driver is drawn from its nodes, not the held clip.
- F104c's own commit has no code change.

## Checks

- Headless shell shot, free09, `--mxvatv-car golfcart`:
  - Car pack built from openmx-mods branch `openmx-F102` into `target/f110/mods`.
  - Hand-written tape switches into the cart at tick 30.
  - Shot at tick 140, from the side, with `--shot-pose 4352,167,3399,-70.7,-12,50`.
  - The driver sits on the seat with hands on the wheel.
  - Log: "P1's driver is placed in the cart, drawn off the riding body".
- F104b's bone test (`mxvatv_car_driver_seat.rs`, `mxvatv_golf_driver_settles_in_the_cart_to_slus_21104s_bones`) stays green. Worst bone is 7, at 0.0054 ft.

## Not verified

- A player's installed car pack built before F102 lacks `Golf_steer`. There the driver keeps the held clip, not the riding body.
- The game still rides on MX Unleashed's `mrider.phy`, not SLUS-21104's, until F111.

## Next

- F111: SLUS-21104's `mrider.phy` in the car pack.
- F112: first tick on five boxes, and centres of mass from the rider model.
