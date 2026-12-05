# 1 — the car driver sits in the seat (FINAL)

Task B52. 2026-12-01.

## The ask

- User, 11-23: "the mx unleashed machines our guy sits in them wrong".

## The symptom

- The port seated car drivers at the middle of the four limb nodes, plus SEAT_FROM_LIMBS.
- It held the limbs to the nodes.
- The buggy's and baja's drivers sat about 2.9 ft high. Their helmets came out of the roof.

## What the original does

- Proved on `c34-buggy-switched.ee.bin` and `s342-baja-free07.ee.bin`, car object 0x00605270.
- The driver request sits at car+0x740. It points to the pelvis box at car+0xf20.
- The phase is at car+0x7c0. It is 0.5 in both.
- The base at car+0x7d0 is the centre of gravity (CofG) in world space.
- Root = CofG + PelvisBoxPosition, in model space.
  - Buggy: (0, -0.25, -0.5).
  - Baja: (0.25, -0.95, 0.25).
- The steer clip plays unheld: buggy_steer for the buggy, baja_steer for the baja and the truck.
- All 22 bones match within 0.01 ft.
- The car's root node pointer is at car+0x18c. A node's world matrix is at node+0x80.

## The fix

- `game_render::car::seat(phy)` = CofG + pelvis box, played unheld.
- The shell's `car_drivers` uses it for the buggy and baja.
- The monster truck keeps the port-only `truck_seat`: feet middle plus SEAT_FROM_FEET (1.8185, -3.888, -2.496).
  - The rule would put the truck's driver on its roof, so the truck is not moved to `seat`.
  - Follow-up B71 proves the truck from a driven state.

## Not done here

- The MX vs. ATV pack cars keep the old path (plane clips held to the limb nodes, SEAT_FROM_LIMBS).
  - Follow-up B72 proves them against SLUS-21104.
- The pack fliers (biplane and Kiowa skins) were already proved by P316 (`mxvatv_pilot_seat.rs`).
  Their pilot is not held to the seat nodes, so the kiowa3/4 "...01" node names do not move him.
  The disc's own biplane and helicopter are proved by `kiowa_pilot_seat.rs` and the biplane seat
  tests. B52's shots of all of them show nothing wrong.
- The truck's foot check passes by construction (its seat is built from its foot nodes). Only its
  pelvis and head checks test it, until B71.
  Their shots show nothing wrong. No follow-up for them.

## The test

- `crates/openmx/tests/car_driver_seat.rs`.
  - The seat nodes resolve for all six skins, and the driver's feet land on them.
  - The RAM proof: the driver's bones match the original's on the two RAM images.

## Shots

- Not committed. They are under `context/shots/b52/`:
  - `cars-before-after.jpg`
  - `monster-after.jpg`
  - `after-monster-packs.jpg`
  - `kiowas.jpg`
  - `packs-side.jpg`
- No original-side pictures.
  - PCSX2 refused the old states (version mismatch).
  - Switch To Machine was greyed out.
  - `/dev/uinput` is root only, so no pad input.
  - The bone proof stands in for the original's picture.

## Scripts

- `research/b52/` holds the research scripts (`shots.py`, `state_shots.py`, `switch_shot.py`, `tape.py`, `montage.py`).

## Not verified / not 1:1

- The monster truck's seat is a guess. Nothing in the original was read for it.
- The pack cars (MX vs. ATV) were not checked against the original yet.

## Merge retry (12-05)

- Both earlier merges failed on a merge checkout with no kit.toml, not on this work.
- Cherry-picked the two B52 commits onto main (after C48's main.rs split). Only RELEASE_NOTES.md conflicted.
- The plan lines for B55/B56 were hand edits; dropped them and filed the same follow-ups with `plan add` as B71 and B72.
