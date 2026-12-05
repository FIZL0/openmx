# 1 — the MX vs. ATV car driver sits in the seat (FINAL)

Task B72. 2026-12-05.

## The ask

- Follow-up of B52. B52 fixed the MX Unleashed cars and left the MX vs. ATV pack cars on the old path.
- B72 proves them against SLUS-21104.

## What was wrong

- The MX vs. ATV pack cars (buggy, monstertruck, baja, golfcart, sandrail) seated the driver the MD175 way.
  - Plane pilot clips held to the four seat nodes.
  - Root at the nodes' middle, plus SEAT_FROM_LIMBS.
- That path is a port guess.
- Before numbers: old path vs SLUS-21104 RAM, pelvis, model space, ft.
  - Truck: old (-1.409, 9.762, 0.886) vs RAM (-1.493, 9.188, 0.395). About 0.76 ft off.
  - Buggy: old (0.084, 2.736, -0.420) vs RAM (-0.003, 2.513, -1.021). About 0.66 ft off.
  - Golf cart: old (-0.832, 3.547, -0.233) vs RAM (-0.851, 3.850, -1.005). About 0.83 ft off.

## What SLUS-21104 does

- Read on MD39a's RAM images `context/mxvatv-ps2/md39a/{buggy,baja,truck,golf,sandrail}.ee.bin`.
- Car objects: buggy, baja and truck at 0x01598e10; golf at 0x01b0dac0; sandrail at 0x01b158a0.
- The pelvis box.
  - Car +0x830 points at it.
  - It is the .phy's `[Animation] PelvisBoxPosition`.
  - The truck's box is at car+0x14c0. The buggy's and baja's are at car+0x1400.
- Phase: car +0x8d0 is 0.5, wheel centred.
- Base: car +0x8e0.
- Turn: car +0x8f0 holds the car's turn as a quaternion (x, y, z, w).
- The base equals car +0x7c0, the model root node's world position.
  - That is the model's origin, not the centre of mass.
  - B52's MX Unleashed buggy and baja use the centre of gravity as their base.
- So root = model origin + PelvisBoxPosition, with the steer clip played unheld.
- Driver bones: 22 bones, 0x40 apart.
  - Truck run at 0x7783c0. Baja run at 0x77adc0.
  - In the car's model space they match MX Unleashed's `baja_steer` at the box to 0.0513 ft (truck) and 0.0512 ft (baja).
  - Pelvis error 0.00. It rises to 0.05 ft at the feet.
- Clip names in SLUS-21104 (from its ELF strings): `buggy_steer`, `baja_steer`, `Golf_steer`, `SandRail_steer`.
  - MX Unleashed's rider archive has only `buggy_steer` and `baja_steer`.
- SLUS-21104's `buggy_steer` differs from MX Unleashed's.
  - At the box, bone errors are 0.15 to 0.48 ft. Pelvis error is 0.42 ft.
  - That is still nearer than the old path (0.66 ft).

## What changed

- `crates/game-render/src/car.rs`
  - New `origin_seat(phy)`: the pelvis box alone.
  - New `mxvatv_steer_clip(machine)`: truck and baja get `baja_steer`, buggy gets `buggy_steer`, golf cart and sandrail get none.
- `crates/openmx/src/main.rs`, `mxvatv_car_drivers`
  - Truck, baja and buggy use `driver_palette` with that clip at `origin_seat`.
  - Golf cart and sandrail keep the MD175 held path, because their clips are missing.
- `crates/openmx/src/mxvatv_car_draw.rs`: module doc updated.
- New test `crates/openmx/tests/mxvatv_car_driver_seat.rs`. On all five images it checks:
  - The request's box equals the pack .phy's PelvisBoxPosition (`context/mxvatv-ps2/md39/phy`).
  - Phase is 0.5.
  - Base equals car +0x7c0.
  - For truck and baja, the 22 bones match `baja_steer` at `origin_seat` within 0.06 ft.
  - It passes. Worst bone: baja 0.0512 ft, truck 0.0513 ft.
  - It skips without the images. They are only in the shared context.

## Shots

- `research/b72/shots.py OPENMX OUT MODS [CAR...]` takes free09 start, an idle tape, and side, front, high and cab views at tick 45.
- The pack was built fresh with openmx-mods' `import-atv` from the MX vs. ATV iso, into the scratchpad. It is not installed in `mods/`.
- The built pack has no textures. The cars draw untextured grey, and their windows are not see-through.
- The "cab" view puts the camera inside, at the passenger side. It shows the driver.
- Before/after montage: `context/shots/b72/cab-before-after.jpg`. Top row is before, bottom row is after. Truck, baja, buggy.
  - Before: the driver sits higher, with hands held to the seat nodes.
  - After: lower, hands on the wheel, in the steer clip's pose.

## Not verified

- Golf cart and sandrail: not changed. Their own clips are not in MX Unleashed's archive.
  - No driver bone run was found in the sandrail image within 3 ft of its box.
- Buggy plays MX Unleashed's `buggy_steer`, not SLUS-21104's own. The bones can be up to 0.5 ft apart.
- The driver's lean with steer is not done. The shell does not step the MX vs. ATV car's lean (phase stays 0.5, wheel centred). SLUS-21104's phase rule was not traced.
- That the port's scene node 0 (where the pack car is drawn) is the RAM's root node was assumed from MD157. It was not compared on an image.
- No PCSX2 picture of an MX vs. ATV car driver. The bone proof stands in.
- The shots are untextured. The fresh pack import had no textures.

## Scripts

- `research/b72/` holds the research scripts: `scan.py`, `dump.py`, `bones.py`, `local.py`, `refs.py`, `near.py`, `shots.py`.

## Follow-ups

- F101: the driver leans with the steer (SLUS-21104's phase rule).

- F102: the buggy, golf cart and sandrail play SLUS-21104's own steer clips.

Next: golf cart and sandrail need their own steer clips (`Golf_steer`, `SandRail_steer`) off the MX vs. ATV disc before they can sit this way.
