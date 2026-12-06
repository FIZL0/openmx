# F104a — the riding body's box constraints, each on a part

Done. game-sim's riding body now takes a list of box constraints, each on its own part.

Next: F104b builds the golf driver's five boxes and checks the golf body against SLUS-21104.

## What was done

- The ragdoll step takes a list: `Among::bike_box: Option<&[PartBox]>`.
  - Before, it took one `BikeBox` held on the main bone.
  - `ragdoll::PartBox { part, hold: BikeBox }` pairs a box with its part.
  - `PartBox::main` is MX Unleashed's one box on the main bone.
  - `ragdoll::GOLF_BOX_PARTS = [0, 3, 2, 4, 8]` names the golf driver's five parts.
- Found SLUS-21104's constraint order with a throwaway probe on MD39a golf.ee.bin (shared context, mxvatv-ps2/md39a).
  - The golf actor 0x01316370 holds its world pointer at actor +0x27c (0x01c96a10).
  - The world has 3 iterations, rate 27, and 35 constraints.
  - Constraints 0-3 are the four hold pins (parts 11, 7, 17, 14).
  - Constraints 4-5 are two bone collisions.
  - Constraints 6-22 are the 17 joint pins.
  - Constraints 23-29 are seven bone collisions.
  - Constraints 30-34 are the five boxes, in request order (parts 0, 3, 2, 4, 8). All five are on.
  - So the five sit last, after the collisions. That is where MX Unleashed's one box sits.
  - Constraint vtables: pin 0x003cd0e0, bone 0x003cd080, box 0x003cd0c0.
- The world's constraint count is 4 + collisions + joints + number of boxes.
- With no list, the step keeps MX Unleashed's one box in its one place. So MX Unleashed's step is unchanged bit for bit.
- One `bike_box` switch turns every box on or off.
  - A ride turns them on.
  - A wreck turns them off.
- ragdoll_body.rs's actor passes its one bike box as a one-entry list, on the main bone. Nothing else changed for MX Unleashed.
- Two new unit tests in crates/game-sim/src/ragdoll.rs:
  - A box on the head (part 3) holds the head inside it. The main bone, in no box, keeps moving. An off box holds nothing.
  - The boxes sit last in the constraint list. With no list, that is one place. With the golf list, that is five places.

## Decisions

- The actor (ragdoll_body.rs `Actor`) still keeps one box, `bike_box: (Vf, Vf)`. It does not keep a list.
  - A list would change that field's type.
  - That changes the snapshot wire (snapshot.rs, its MAGIC).
  - Those files are outside this task.
- F104b can call the ragdoll step with the five-box list directly. Or it can add that field.

## Tried that failed

- None.

## Not verified

- Whether SLUS-21104 switches each of the five boxes on and off one by one. Each box has its own on word at +4.
  - The port uses one switch for all five.
  - All five were on in the image.
- The golf body stepped with the five boxes, checked against SLUS-21104. That is F104b's check.
- The riding replays in tests/ragdoll_riding.rs and tests/riding_spring.rs that need the S109, S74, C20 and S201 captures skipped: those captures are not on this machine (not in the shared context either). Their other tests ran and passed.

## Tests

- `cargo test -p game-sim --lib ragdoll::tests`: the two new tests pass.
- `cargo test -p game-sim --test ragdoll_riding --test riding_spring --test ragdoll --test ragdoll_contact`: all pass (tests/ragdoll.rs's oracle proofs ran in full, 24 passed).
- The whole gate runs in `agent-runner done`.
