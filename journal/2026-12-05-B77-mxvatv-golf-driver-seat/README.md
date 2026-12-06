# B77 — the MX vs. ATV golf cart's driver sits as SLUS-21104 seats it

Partly done. The golf cart's driver is still not seated as SLUS-21104 does it. The cause is now traced. The port is filed as F104.

## What was done

- Reproduced the miss. The golf cart is in the bone proof in crates/openmx/tests/mxvatv_car_driver_seat.rs (bones 0x76be40 on MD39a golf.ee.bin).
- Golf_steer, unheld at the pelvis box, is 3.6536 ft off. F102 saw the same number.
- The same clip at the model origin, with no box, is 1.11 ft off. No placement of the clip fits.
- Traced the rule. The golf cart's request (atv 0x004cf7f0) differs from the other cars':
  - mode word car+0x738 = 1. The others are 0.
  - car+0x830..+0x854 point at five boxes (position and size) at car+0x1640 on. They are pelvis, head, upper torso, right shoulder, left shoulder. The values come from golfcart.phy [Animation]. The others use the pelvis box only.
  - Limb targets at car+0x7f0..+0x820 come from the cart's Dummy_Hand_* and Dummy_Foot_* nodes (+0x1630..+0x163c). The others read +0x13f0 on.
  - Its two matrices come from the cart's own nodes, not car+0x370.
- SLUS-21104's rider update (atv 0x004ef320) plays the clip unheld at the box only when the mode word is 0.
- Otherwise it copies all five boxes into the rider (actor +0x430..+0x4c0, set up at 0x4ecc80..0x4ece90) and the limb targets.
- Then the rider body poses with holds and box clamps. That explains the pelvis at the box bottom and the limbs near the nodes.
- New test `mxvatv_golf_cart_asks_for_a_held_driver_in_five_boxes_as_slus_21104_does` proves:
  - the mode word on all five images;
  - the five box pointers and their values against golfcart.phy;
  - the driver's wrists and ankles (bones 11, 15, 18, 21) are within 0.12 to 0.33 ft of the limb targets.
- No code change to the seat. The golf cart keeps its current held path.

## Tried that failed

- A bit-exact port of the rider update. It is about 1184 instructions plus callees. That was too big for this task.
- SLUS-21104's rider code is not a byte copy of MX Unleashed's riding ragdoll (game-sim ragdoll_body.rs). It has five boxes, not one.

## Not verified

- The golf cart's 22 bones to 0.01 ft. This needs the rider body port (F104).
- Whether SLUS-21104's body is the same physics as MX Unleashed's, with more boxes. Not checked.
- Which limb target is which hand or foot. The test takes the nearest one.

reproduced: yes (3.65 ft)

Next: F104 ports SLUS-21104's five-box rider body and proves the golf driver's bones.
