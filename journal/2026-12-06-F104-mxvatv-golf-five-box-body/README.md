# F104 — SLUS-21104's five-box rider body for the golf cart's driver

Partly done. SLUS-21104's golf driver is MX Unleashed's riding body with five boxes, and the RAM image holds it settled. That is now proved. The port and the seat are split into F104a, F104b and F104c.

Next: F104a gives game-sim's riding body a list of boxes, each on its own part.

## What was done

- Compared SLUS-21104's rider actor update (atv 0x004f1790) with MXU's (boot 0x0024e640). They match instruction for instruction. Only the field offsets differ (0x110 lower in SLUS-21104).
  - First the look clocks.
  - Then the mode machine (atv 0x004ef320, MXU 0x0024c7e0), only while request word +8 is set.
  - Then the physics update (atv 0x00505d50, MXU 0x0030f6e0).
- So B77's "mode word" car+0x738 is MXU's live word (the request starts at car+0x730). The other cars' drivers have no riding body. The golf cart's driver has one.
- MXU's actor builds one box constraint, on the main bone. SLUS-21104's actor builds five of the same class (atv 0x004ecc70..0x004ece94; init 0x00499e00: frame +0x60, centre +0x90, half +0x94, carried +0x98, body +0x9c).
  - They hold parts 0, 3, 2, 4 and 8: Pelvis, Head, UprTorso, ShoulderR, ShoulderL. These are the request's box order.
- Ran SLUS-21104's own actor update for 60 ticks in the interpreter on MD39a golf.ee.bin (actor 0x01316370). No part node moved more than 0.0037 ft. The image's body is settled.
- SLUS-21104's mrider.phy (shared context, mxvatv-ps2/md37a) is MXU's except for:
  - the joints' JointTorqueSpring and JointTorqueDamping;
  - the ToTurn/ToAir/ToStunt blend rates;
  - the HitBottom numbers.
- New test `mxvatv_golf_driver_is_the_riding_body_with_five_boxes_settled_in_the_image` (crates/openmx/tests/mxvatv_car_driver_seat.rs) proves the live word, the five boxes' parts and values, and the settled body.

## Tried that failed

- At first the probe read part records +0xa4 as the node. That is the rigid body (mass 0.35 for the pelvis), and its position did not move. The node pointer is +0xa0.

## Not verified

- The golf cart's 22 bones to 0.01 ft. This needs the multi-box body (F104a) and the settle in the cart (F104b).
- Where SLUS-21104 puts the five boxes in the step's constraint order. F104a finds it.
- Where SLUS-21104 hangs the animated skeleton the spring pulls to, and its foot offsets. F104b finds them.
- The shell still draws the golf driver the old way. F104c changes that.

filed: F104a, F104b, F104c
