# 1 — riders' list order (FINAL)

Task S513. 2026-12-01. The original keeps the riders' bikes in one list in the level's collision node, and
searches that list in its own order. S504 found the 2p order was P2 then P1, and S93's order flips. The
port always searched in player order. Now the port follows the original's order.

## What the original does

- **The node.** Adding a bike's object appends it, and does nothing if it is already listed. Removing one
  moves the last object into the freed slot (swap-last).
- **Bike built.** The bike's object goes into the list at the end.
- **Wreck.** The wreck part starts and files the wreck bike's object at the end. Then the bike's object is
  removed, so the wreck bike's object lands in the bike's old slot. Order is otherwise unchanged.
- **Put-back.** The wreck part stops first, which removes the wreck bike's object. Then the bike's object
  is added at the end. A put-back while riding changes nothing.
- **Result.** Each player keeps one slot. A wreck leaves the order as it is. A put-back takes the rider
  out swap-last and appends it.

## Evidence

- **S93 long ride** (split screen, frames 3113 to 5556). P1 wrecks at 3404, 4081, 4662. P2 wrecks at 5075.
  Put-backs at 3461, 4127, 4749, 5164.
- **The order in the images.** Image 3402 has P1 first. Images 4661 and 5074 have P2 first. Image 5505
  has P1 first.
- **Wreck slots.** The S158 rear strike and the S504 head-on and landing images show the down rider's
  wreck bike object in its bike's slot. In head-on 128255, P2 is down, the wreck bike's object sits where
  P2 was, and P1 is still last.
- **Every image.** Each image's node list was checked against the port.

## What the port does

- **`crates/game-sim/src/node_order.rs`** (new). `NodeOrder` keeps the list. `Slot` is Away, Riding or Down.
  `follow()` adds new players in player order, then applies changes in step order, last player first.
  Put-back and leaving use swap-last.
- **`Sim`.** Gained a `bike_order` field. `Sim::follow_bike_order()` runs after each pass and before the
  bike gather. `bike_contacts`, `bike_contacts_in` and `bike_contacts_parked` search in that order.
- **On the wire.** The order is on the wire, behind its own tag (`S513ordr`), and in the state hash (blob
  `bike_order`) only once a put-back moves it from player order. So every older state and pinned hash keeps
  its bytes. A decoded state without it lists the riders in player order on the next pass. A Sim started
  from a state with P2 first (C10's 2p state) is seeded with `NodeOrder::saved`.

## How it was proved

- **`crates/game-sim/tests/rider_rider_capture.rs`**, test `the_ports_list_order_is_every_images`. It
  follows each capture's wreck reasons from each ride's first image, and matches all 31 later images. The
  captures are S93 long and short, S158 rear, S504 head-on, landing and swipe.
- **`crates/game-sim/tests/rider_contact.rs`**, test `the_list_order_rides_the_same_after_a_rollback`. P2
  first is in the hash, and a decoded state rides on the same.
- **Six unit tests** in `node_order.rs`: fresh order, a wreck keeps the slot, swap-last with four players,
  two put-backs in one tick in step order, away then back, and the bytes round trip (a fresh order is plain).

## Not verified

- **Machine change.** Riding a plane or car is modelled as leaving swap-last and rejoining at the end. The
  machine's own objects are not in the order. Nothing in game-sim takes a rider off the bike's collision
  files yet, so the Away case is only reached by the unit test.
- **Capture check.** The capture check feeds the capture's wreck reasons into the order. The sim itself was
  not ridden through the captures' wrecks.
- **Player 1 in a plane.** A Sim with player 1 flying a plane still searches in player order.
- **Split-screen seats.** The shell's split-screen seats (`contacts_met`, one Sim per seat) still search
  in player order.
- **Early leave.** A wreck bike object leaving early (at-rest disable) matches only with two riders.
- **No new capture.** Nothing new was recorded for S513.

## Next

- None required. Follow-up **S514** carries the order into the shell's split-screen seats and the
  player-1 plane path.
