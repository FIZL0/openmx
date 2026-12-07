# F104c — The golf cart's driver sits in the seat

Result: done. No code change. F110 already seats the driver in the shell with SLUS-21104's riding body. This task checked it in a headless shot and kept F104b's bone test green.

![The golf cart's driver seen from the side](golf-cart-driver-side.png)

## What I did

- Built the `mxvatv_cars` pack in this worktree's ignored `mods/` folder.
  - Used the existing `import-atv` binary from openmx-mods branch `openmx-F102`.
  - Command: `import-atv cars --disc "MX vs. ATV Unleashed (USA).iso" --out mods/machines`.
- Wrote a hand-written tape, `target/f104c/golf.tape`.
  - 150 ticks at 30 Hz.
  - `switch 30 mxvatv_car` to get into the cart.
  - Cross (gas) from tick 30.
  - Left stick right from tick 70.
- Ran a headless shot on free09 with `--mxvatv-car golfcart`, `--shot-frame 149` and `--size 640x448`.
- Ran F104b's bone tests.
- Removed the car pack from `mods/` after the checks.

## Checks

- Shot: the driver sits on the seat under the roof, both hands forward on the wheel.
- Log lines:
  - "the driver is the riding body in five boxes, on MX Unleashed's mrider.phy (the pack has no Rider\Anim\mrider.phy)".
  - "P1's driver is placed in the cart, drawn off the riding body".
- The cart ended 145 ft from where the tape took it, at 52.6 ft/s, on all four wheels.
- `mxvatv_car_driver_seat.rs` is green. The settle's worst bone is 7 at 0.0054 ft.
- `mxvatv_golf_driver.rs` is green.

## Decisions

- No code change. F110 already does the work: `MxvatvGolf` steps one `GolfDriver` per seat, and `mxvatv_car_drivers` draws the driver off the riding body's nodes.
- Left the car pack out of `mods/` after the shot.
  - With the pack in place, `mxvatv_cars_drawn` failed.
  - That test is stale: it still wants the seat-node rule. Filed as T28 (low).
- Shot setup:
  - `--vehicle mxvatv_car` failed. A ride starts on the bike or plane, so the tape's `switch` line is needed.
  - A close shot-pose at z+10 was in front of the cart and too close. The shot uses `--shot-pose 4353,150,3456,-90,-15,50`.

## Not verified

- The driver's look when the cart is wrecked or on its side.
- Split screen. There is one `GolfDriver` per seat, but only P1 was shot.
- The game still rides on MX Unleashed's `mrider.phy`, not SLUS-21104's. That waits on F111.

## Next

- F111: put SLUS-21104's `mrider.phy` into the car pack, so the golf driver rides on it.
