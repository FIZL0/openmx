# B179: Glamis far bushes are lit too bright and warm in the port

## What it was
- The three far bushes on the dune at the lm-bleacher_long pose were 1.20 times as bright in the port as in the original.
- They also looked paler by eye.
- The bug came from T104's plant check (B149a).

## Reproduced (before the fix)
- Check failing on main before the fix: lm-bleacher_long "on the dune, right" reads 1.20.
- Built from main's code after the last code commit, 346f2b72f. T104's shoot.sh and bushes.py fail as T104 reported.
- Values for that bush:
  - Original 69,59,38. Port 85,70,42.
  - Brightness 1.20. Red share .417 (original) / .431 (port).
  - 844 px.
- The other 17 rows read 0.93 to 1.09.
- Tables are in numbers.md.

## Why
- The distance and fade were looked at first, and ruled out.
  - The bushes in the crop stand from 262 to 370 ft.
  - Five sit in the 200 to 300 ft band (262, 284, 296, 297, 299 ft). The last three have their model nearly faded out (alpha .02 to .05).
  - The rest are past 300 ft and are pictures (billboards) only.
  - T85 had already shown that the port's model fade equals the original's.
  - So nearly all that is seen there is the picture, and the picture's light was wrong.
- The original lights a plant's picture with its own routine, 0x00473620 in SLUS-21104's game overlay (Ghidra: context/decomp/atv.c).
  - R93 read it as the plants' light in general. It runs only when there are pictures to draw.
- The picture has three columns: left edge, trunk, right edge.
  - Each column has a normal that turns with the camera.
  - The trunk's normal faces the camera.
  - The edges' normals face the screen's left and right, tilted a tenth away from the camera.
- Each colour = ambient x EcoAmbientScale + ambient x EcoDiffuseScale x lambert against the sun's horizontal direction, clamped at 1 (128).
  - The sun's own colour takes no part.
- The port lit the picture as one quad with a normal pointing up. It used the sun's colour plus ambient, set "by eye".
  - That is the same light whichever way you look.
  - It is too bright and too warm where the side facing you is in shade.
- Other poses matched. There the original's average happened to come out near the port's fixed light.
  - This last bit is an inference.
- Proof: four GS dumps of the original at Glamis, 805 pictures in all.
  - stop2 and sw1 in research/plant-fade-dump.
  - stop1 and ride1 in context/mxvatv-ps2/t85.
  - Every picture has the three columns.
  - Their colours match the formula at each dump's yaw, to within 1 of 128 (sides.py, sides.out.txt).
  - ride1 looks almost along the sun. It settles the sign of the edges' tilt, which the Ghidra listing left unsure.

## Fix
- Scenes with the Eco scales (MX vs. ATV's) get their original billboards in three columns, lit with that light. This is on the GPU and in the software renderer.
  - Species::billboard_columns and Grove::light_pictures_as_plants in eco.rs.
  - Shading::Plant now carries its clamp: 2 for models as before, 1 for pictures.
- billboard_at's depth axis is now scaled like its width, so a normal keeps its slant.
- Test: crates/game-render/tests/atv_plant_picture_light.rs. It checks the four dumps' colours. Plain pictures are unchanged.

## After
- The bush row now reads 75,63,41 against 76,63,41: 1.01, red share .419 / .419.
- The other 17 rows read 0.93 to 1.09.
- Far bushes' mean went from 1.04 to 1.02. Red share gap went from +.007 to +.001.
- The plant mask grew from 844 to 1371 px, because the darker bushes stand out more from the hill.
  - On the old 844 px mask, the fixed port reads 1.00 to 1.01 (fixed_mask.py, fixed_mask.out.txt).
- Software renderer, same pose: 1.05 on the old mask, 1.02 to 1.03 on the new.
- All of game-render's tests pass.

## Tried / ruled out
- Distance and fade: ruled out (see Why).
- The picture's fade opacity: port f/97, original f/96 (0x00474350). Left alone. It is one percent, not this bug.

## Decisions
- Only the `--plants original` setting changes, which is the one T104 measured. The menu always gives players the smooth setting, so normal play looks as before; a follow-up is filed to measure it.
- The default smooth setting draws pictures painted to match their models, and keeps them.
- MX Unleashed's pictures keep their light. Its routine was not read here.

## Reproduce
Run from the worktree root. Steps 1 to 3 are T104's steps. `./kit display` is needed for shoot.sh.

1. Shoot the original plants as is, as in T104.
2. Make a scratch copy of the mods folder, and shoot it without plants, as in T104.
3. Measure the bushes with T104's bushes.py. Then run sides.py with the path of Nat03BB.pst (in the nat03 track's Tex folder).
4. Run fixed_mask.py DIR to check the mask.

## Not verified
- No check on a phone or other GPU. The same shader runs there.
- Only Glamis was compared with the original, not MX vs. ATV's other maps with plants.
