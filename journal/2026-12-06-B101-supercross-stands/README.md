# B101: sx24 stands: seat edge too bright, crowd too dark

Result: two causes found and fixed. The upper seat edge and the crowd are closer to the original. Not fully matched yet.

Context: `journal/2026-12-06-B93-supercross-crowd/`. B100 found the upper seat edge is the gap. B101 takes that and the darker crowd.

## Summary

- Fix 1: the port's "Whole map" graphics setting drew sx24 with no fog. The original fogs it.
- Fix 2: the port's mips made blended cut-outs brighter than the PS2 draws them.
- Both fixes are in code. Tests added.
- Still open: the seat edge peak is about 7% too bright.

## Cause 1: no fog on the whole map

- The original sets scene fog from 580.8 to 2000 ft, colour (134,118,115).
- The sx24 map is about 1,087 ft across. The original's far clip hides nothing, so the fog shows on the stands.
- The port's default "Whole map" drew no fog.
- Fix: `Graphics::fog` in `crates/game-render/src/world.rs`. With "Full", the original fog is kept whole when the map span is within the fog's end.
- Test: `the_whole_map_keeps_the_fog_on_a_map_inside_it`.

## Cause 2: mips brighten the cut-outs

- The port's `mips()` weights colour by alpha. It also repaints clear texels from the coarser levels.
- Blended cut-out materials then come out brighter than the GS draws them.
- The seats keep dark grey (about 75,60,65) under their clear texels.
- The `redstadiumrails` texture has black under its railing strip (rows 80-88). The GS filters those colours in.
- Fix: `mip_keep` in `crates/game-render/src/gpu.rs`. Blended, non-additive alpha-tested materials take `SOLID_MIPS`, the plain box filter.
  - Test: `mip_keep` asserts in `an_opaque_materials_levels_ignore_its_alpha`.
  - The seats are FB_ONLY, so their test is in `depth_cutoff`. The rule checks both `cutoff` and `depth_cutoff`.

## How the haze was proven

Done in PCSX2 copy 3 with live pokes.

- `research/b101/poke_seat_colours.py` set the seat models' vertex colours.
  - All instance copies in EE RAM were changed. `find_member.py` finds them.
  - The first try hit only the load buffer. That buffer sits on an odd base, off the 16-byte grid. Nothing changed on screen.
- The stadium psg's colour-36 vertices were set too. Its copy is at `0x9a564c`.
- With seats black:
  - `low_l`: original 30, port with original fog 31, port without fog 6.
  - `up_in`: original 49, port with fog 50, port without fog 31.
- Rails colour 36 black:
  - Band: original 23, port fogged 24, port unfogged 1.
- So the port's fog matches the original's amount and colour.
- The GS FOGCOL packets at `0x60c400`, `0x119d440` and `0x11e5ab0` are all (134,118,115). `find_fogcol.py` found them.

## Results

`research/b93/measure.sh`, mean RGB. Original, port before, port after:

- `crowd_low_l`: 60 / 49 / 63.
- `crowd_up_in`: 60 / 47 / 62.
- `crowd_up_c`: 62 (sd 10) / 59 (sd 17) / 66 (sd 12).
- `crowd_low_c`: 50 / 51 / 53.
- Dirt: 86 / 87 / 87. Unchanged.
- The check passes.

Seat edge, rows 62-75 grey, 640x448, cols 250-390:

- Original: 53 52 51 51 52 53 56 60 63 67 76 85 90 93.
- Before: 46 46 47 47 49 51 56 62 69 78 88 96 100 102.
- After: 56 55 54 54 54 56 60 64 68 76 86 93 97 100.

## What failed

- `poke_fog.py` poked the fog object's colour floats, found by `find_fog.py`. Nothing changed on screen.
  - At first this was read as "the stands have no fog". That reading was not right. The fog amount was checked later with the seat and rail pokes above.
- A mip floor from the PS2 LOD-from-depth rule changed nothing.
- Shadows, alpha over 0x80 and fog colour were ruled out.

## Not verified

- The seat edge peak is still 100 against 93. About 7% too bright.
- Earlier fitting said the lit colours were about 11% too bright. That is not fully explained.
- Other blended cut-outs on other tracks were not checked after the mips change.
- Other supercross tracks were not shot. Only sx24.
- "Whole map" on a small free-ride map with a long fog is now fogged too. Any map whose span is within the fog end gets it.
- Not checked on device or in the web build.

## Next

- Find the last ~7% on the seat edge. Check the lit colour of the `Vu1StripPrelit` seats and rails against the original.
- Shoot one other blended cut-out track. Confirm nothing got darker.

## Scripts

- `research/b101/poke_seat_colours.py`: sets seat and stadium vertex colours live.
- `research/b101/poke_fog.py`: fog colour poke. Did not change the screen.
- `research/b101/find_member.py`: finds the seat instance copies in EE RAM.
- `research/b101/find_fog.py`: finds the fog object's colour floats.
- `research/b101/find_fogcol.py`: finds the GS FOGCOL packets.
- `research/b93/measure.sh`: box-resize and patch mean/sd.
- Pose: `research/b87/pose.py`.
