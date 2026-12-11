# B149a: the rest of B149 (Glamis plant light): its journal and a check on main

Result: the fix holds on main. The plants' brightness now matches the original's. Their warmth is closer but not equal.

## Answer

- B149 landed its code (commit de49e45ff) but its session ended before `done`, so it had no journal text. This entry writes that up.
- On main, with B150 merged too, the port's plants match B149's "after" numbers exactly.
- No code changed in B149a.

## What B149 changed

- New `Shading::Plant` in `scene.rs`. `Scene::eco_scale` reads `[Environment]` EcoAmbientScale and EcoDiffuseScale.
- Scenes that name those scales (MX vs. ATV, Untamed) get `Grove::light_as_plants` in `eco.rs`. Their species' Diffuse surfaces, and cut-out copies, become Plant.
- `world.rs` `plant_lambert`: sun direction with height dropped, normalised. 0 behind, 0 under an overhead sun.
- `world.rs` `plant_light`: ambient colour × EcoAmbientScale, plus ambient colour × EcoDiffuseScale × lambert. The sum is clamped to 0..1 per colour (R93: `min(128, ambient×128 + diffuse×128 × k)`), then multiplied by the vertex colour.
- GPU shader `wgsl.rs` shading 3 does the same. `materials.rs` carries the diffuse scale in a new uniform field.
- Billboards keep their light. Matched ones are painted after, to look like the models.
- Follows R93 (`journal/2026-12-10-R93-glamis-plant-light`).

## Proof

- Unit test `world::tests::a_glamis_plant_takes_the_ambient_colour_twice_and_no_more_than_one`. It uses Nat03 ambient 137,141,170 and sun colour 212,179,122. It passes on this branch, whose code is main's (`cargo test -p game-render --lib a_glamis_plant`).
- Lit colour with the fix:
  - lambert 0: 0.537, 0.553, 0.667
  - lambert 0.5: 0.806, 0.829, 1.0
  - lambert 1: 1, 1, 1
- The old Diffuse light gave 0.95, 0.90, 0.91 at 0.5 and 1.37, 1.25, 1.15 at 1. It was too bright and too warm.
- Pictures in `journal/2026-12-11-B149-glamis-plant-light/`:
  - `centre-e-crisp-original-before-after.jpg`
  - `centre-e-bushes-original-before-after.png`
- Pose for centre-e: 2880,459.7345,2880,-90,-8,85 at 640x480. Columns: original (software renderer, `~/repos/openmx-mods/out/accuracy/nat03-r92-sw/centre-e.original.png`), port before, port after.
- The bushes picture is a 3x zoom of the 200x140 crop at +420+300. It has a page offset, so run +repage before cropping.

Measured with `leafstat.py` in this folder. Each cell is the mean colour of the brightest 20% of the crop, then the red share (red divided by the sum of the three channels). Coordinates are in the 3x zoom panel.

| Crop | Original | Before | After |
|---|---|---|---|
| Top bush (160x140+260+30) | 84,73,54, red .398 | 93,73,49, red .433 | 86,70,49, red .421 |
| Lower bush (160x170+430+180) | not compared (HUD digits) | 122,98,60, red .434 | 101,88,59, red .407 |
| Left bush (120x150+0+150) | 68,62,46, red .385 | 71,61,40, red .411 | 62,57,40, red .390 |
| Bare sand (140x60+450+0, all pixels) | 97,79,56, red .418 | 96,75,53, red .428 | 96,75,53, red .428 |

- After the fix, the plants' brightness matches the original's.
- The warmth gap shrank from about .035 red share to .005–.02.
- The port's bare sand is itself about .01 redder than the original's. So about half of what is left is not the plant light.

## Check on main

- Built release `openmx` on main (with B150). Then ran:
  `./kit display target/release/openmx --mods ~/repos/openmx-mods/out/mods --track mxvatv_nat03 --headless --no-sound --frames 2 --size 640x480 --overlay none --graphics original --renderer gpu --foliage original --shot <file> --shot-pose 2880,459.7345,2880,-90,-8,85`
- Files in this folder:
  - `centre-e-now-original-foliage.png`: the shot.
  - `centre-e-bushes-original-now.png`: original | port now, same 3x crop.
- The numbers equal B149's after column exactly: 86,70,49; 62,57,40; 96,75,53.
- Not reproduced here. The bug was already fixed on main when B149a began. The "before" is B149's saved column.

## Not verified

- The software renderer (`--renderer software`) was not shot. It uses the same `world.rs` vertex_light, which the unit test covers.
- Untamed's plants change too, since its scenes name the Eco scales. The original Untamed's plant light was not read or compared.
- No MX vs. ATV track other than Glamis was shot.
- The remaining .01–.02 red-share gap on the top bush is not traced. Sand explains about .01. The rest may be texture, fog, or the leaf-edge speckle (R97).
- Plant shadows were not compared.
- Which of the original's three strip light directions (R93) it picks per vertex is not traced. The port uses one lambert per normal.
