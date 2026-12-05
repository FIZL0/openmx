# F102 — the MX vs. ATV car drivers play SLUS-21104's own steer clips

The MX vs. ATV pack's golf cart, sandrail and buggy drivers now play SLUS-21104's own steer clips. The golf cart is not done. It is filed as B77.

## What was done

- SLUS-21104's steer clips are loose on the PSR as Rider\Anim\{buggy_steer,baja_steer,Golf_steer,SandRail_steer}.mot.
- openmx-mods branch `openmx-F102`, pushed: commit "import-atv: the car pack carries the driver's steer clips". The pack now carries the four files.
- The shell reads the car's own clip off the pack (`steer` in crates/openmx/src/mxvatv_car_draw.rs).
- The clip binds under the name `mxvatv:<clip>`. That keeps it apart from MX Unleashed's buggy_steer and baja_steer (`bind_mxvatv_steer` in crates/game-render/src/car.rs).
- The clip plays unheld at the pelvis box on the model origin, as B72 did.
- A pack without the clip falls back to MX Unleashed's clip for the truck, baja and buggy. The sandrail falls back to the held path.
- Checked: the ignored disc test `the_car_pack_is_the_discs_and_openmx_reads_it` passes with DISCX_ISO set. It checks the four files.

## Proof

- crates/openmx/tests/mxvatv_car_driver_seat.rs now plays SLUS-21104's own clips on MD39a's images. The clips are copied from the disc to context/mxvatv-ps2/md39a/rider/.
- Worst bone distance, now:
  - buggy 0.0046 ft
  - baja 0.0040 ft
  - truck 0.0043 ft (with baja_steer)
  - sandrail 0.0035 ft
- Before, B72 had baja and truck at 0.05 ft with MX Unleashed's clip. The buggy was up to 0.5 ft.
- Bone runs found: buggy 0x7783c0, sandrail 0x76be40. B72's search missed them:
  - the bones are slightly scaled, with row lengths about 0.986
  - the sandrail's lie is more than 3 ft from the box

## Shell check

- Built the pack from the disc. Rode free09 with `--mxvatv-car sandrail`.
- The log says "the driver plays SandRail_steer off mxvatv_cars".
- A headless side shot shows the driver seated, hands on the wheel.

## Tried that failed

- Golf cart bone runs at 0x76be40 and 0x779460. Both sit 3.65 ft off. They are copies, and the rule differs.
- "Held limbs" probe variants.

## Golf cart (B77)

- Unheld at the box, the golf driver is 3.65 ft off.
- The driver's hands and feet sit on the cart's Dummy_Hand_* and Dummy_Foot_* nodes. The pelvis sits at the box's bottom, y 3.85 (box 4.15 minus size 0.3).
- A guess reached 0.33 ft. It clamps the pelvis into the box and holds the limbs to the nodes. It breaks the other four cars, so it is not used.
- The probe code is in research/f102/golf-probe.rs.txt. The golf cart keeps the old held path.
- Research scripts: research/f102/base.py reads the request words at car+0x8a0..0x920. research/f102/run.py prints a bone run's positions and row lengths.

## Not verified

- The golf cart seat (B77).
- No PCSX2 side-by-side picture of the driver. The bone proof stands in.
- The installed mods folder's mxvatv_cars pack is not rebuilt here. A player's existing pack keeps the fallback until import-atv is run again from the openmx-F102 branch.

Next: B77 traces the golf cart's driver rule.
