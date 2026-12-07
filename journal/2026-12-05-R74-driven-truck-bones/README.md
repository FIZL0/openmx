# R74: a driven monster truck, and its driver's bones

result: fixed

## What I did

- Booted free09 with `research/b71/boot.py free09 2 5 7 4 0 300` (truck parked, flag 0) in kit copy 2.
- Found why the pause menu's Switch To Machine was greyed: not the machine-racer flag.
  - The menu and the walk-up prompt (0x3a8330) offer a machine only when its type is unlocked or the cheat flag at `[0x004e2778]+0x5c` is set.
  - Writing 1 there over PINE turned the item white: "Switch To Machine: Monster Truck".
- Pause, down, down, cross: the truck's driver became player 0 (machine list: truck actor 0x7ccae0, driver 0xefc660, player 0).
  - Cross then drove it about 195 ft.
- Saved state 9 while it moved, unpacked it to `context/states/r74-truck-driven.ee.bin` (shared context).
- New test `a_driven_trucks_driver_bones_sit_at_the_pelvis_box_on_the_model_origin` in `car_driver_seat.rs`:
  - offset pointer = car +0x1010, the .phy's pelvis box (0.25, 4.25, 0.5)
  - base (+0xfe0) is the root node's origin
  - all 22 bones sit where the baja clip at phase 0.5 puts them about `origin_seat` (within 0.01 ft)
- B71's seat is now proved on a driven truck. No change to the seat code.

## Tried that failed

- Nothing new. The walk-up route was not needed.

## 12-06: shipped

- The person answered "Ship them" to the held change. It was held because research tasks change no product.
- The two earlier commits from wip/R74 (the test and the research/b71/boot.py note) were cherry-picked unchanged onto task/R74. Nothing on main had touched those files since.
- `cargo test -p openmx --test car_driver_seat` passes 4/4 on this branch.
  - The driven-truck image was present, so nothing was skipped.
  - 22 bones found at 0x6280a0, phase 0.5, root (0.25, 4.25, 0.5).

## Not verified

- Whether the walk-up prompt works with the truck once the flag is set (only the pause item was used).
- Which unlock the original wants in normal play (the cheat flag stands in for it).
- That a screenshot shows the truck's driver in the cab (several screenshots were rejected by the image reader).

Next: none.
