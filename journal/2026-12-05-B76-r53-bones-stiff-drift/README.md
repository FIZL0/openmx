# B76: R53, P2's bones drift on stiff ticks

reproduced: yes. The Sim's doll stiffened a tick after the original's.

## Before

`before-bones.txt` comes from `r53_bones_beside_the_original` on main's code (held to 370), with the throw's clocks and the fade added to the print:

- The Sim's throw force time is 0.222 s on row 349. The original's is 0.186 s.
- So the Sim's doll goes stiff and flung on row 356. The original's does on row 355.
- From then on the Sim's torque fade is a tick behind: 0.96667 against 0.93334 on 357, and so on.
- Rows 350..354 drift 0.01 ft and 0.6 rad/s per tick even with the torques off. The throw's force itself is a different draw.

## Cause

The test's input, not ragdoll.rs. `r53_ride` entered P2's doll with `Rng::default()`, so the throw (force, force time, hand hold) was the Sim's own draw. The image is from before the original's wreck entry: P2's body actor enters during tick 348. So the throw cannot be read off the image. It can be drawn from the image's generator word (0x423b30, as R24's ride does).

## Fix (tests only)

- `r53_doll::rand_state` and `r53_doll::drawn` were added.
- `r53_ride` seeds the entry from the image's generator, 4 draws on (`R53_DRAWS`). It asserts the drawn force equals the original's `+0x6d0` after tick 348.
- `R53_HELD` goes from 370 to 349. Holding to 348 is not enough: the bones are 2.3 ft off the original's entered pose (the original poses them from its live skeleton), and the truck moves on 386. Tried: 348 parts on 386. 349, 350, 354, 356, 360, 365, 369, 372..427 all part on 427.
- `R53_PARTS` goes from 428 to 427. With the bones held on the original's through tick 426, they match to an ulp after it. Even so, the original's truck moves on 427 and the Sim's stays asleep through 433. The 428 of B74 came from the lagging fade, which made the Sim's bones strike on 427 by chance. The missing strike is the truck's side and is filed as a follow-up.
- The bones-beside print now also shows the throw's clocks, the holds and the fade on both.

## After

- Held ticks match to an ulp: rows 350..372 have 0 to 0.00002 ft gaps.
- The exception is the stiffening tick (row 355): 0.0015 ft and 0.03 rad/s. The hold puts it back.
- Held to 349 (`after-bones.txt`), the bones stay within 0.31 ft through 433, and within 0.06 ft through 385. Held to 370 (a run not saved here), they stayed within 0.13 ft. The growth after 355 comes from that one tick's 0.0015 ft, not from a per-tick drift: each held tick ends on the original's to an ulp. Before, the brief had them 3 to 4 ft off by 385.
- Bones 15..17 jump 0.016 rad/s on row 373. The other bones are still at 1e-5 there.

## Not verified

- Why the Sim's truck is not moved by the bones on 427 while the original's is. It is filed, not chased here.
- The 0.0015 ft gap on the stiffening tick (row 355) and the leg jump on 373. Both are small and do not change where R53 parts. They are filed with the strike.
- The Sim's own posed skeleton in wrecks (render `Body::ride` + `ragdoll_posed`). As in B74, the test feeds the original's rests.

Next: find why the Sim's parked truck is not moved by P2's bones on row 427 (the strike's wake/drive in ragdoll_scene ParkedCar).
