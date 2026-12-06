# B93: sx24 crowd is speckled in the port, flat in the original

The port's sx24 crowd has more pixel speckle than the PS2 original's. The cause is the original's display set-up, which softens the whole picture. Building that softening in the port is filed as B93b.

Context: `journal/2026-12-05-B87a-supercross-stands/`. B87a ruled out seat LOD groups, the `.atm` mips and a PS2 mip-level shader trial.

## Summary

- The crowd means match in the patches B93 measured. The spread does not: the port's is about twice the original's in both tiers. B100 found the upper tier's gap is mostly its seat edge, not speckle (below).
- Cause: the original's display circuits blend each pixel with its neighbour.
- Not built here. B93b builds the blend.

## Numbers

- Set-up as in `journal/2026-12-06-B94-supercross-dirt/`.
- Mean RGB and sd, original against port:
  - `crowd_low_l`: 60,53,54 sd 3 against 49,45,46 sd 6.
  - `crowd_low_c`: 50,43,45 sd 3-4 against 51,46,48 sd 6.
  - `crowd_up_c` (upper tier, first measured here): 62,54,55 sd 10 against 61,54,57 sd 20.

## Reproduced

- Original: PCSX2 kit copy 3, race on sx24.
  - Booted with `boot.py sx24 0 2 40`.
  - Camera pose from `research/b87/pose.py`.
  - Shot over AT-SPI with `research/b93/shoot.sh`.
- Port: shot at 960x720 (4:3).
- Measured with `research/b93/measure.sh`. It box-resizes both shots to 640x448, then takes the mean and sd of named patches.
- Full shots: `/home/rycs/repos/openmx/context/shots/b93/`.

## Cause

- `FUN_00192150` (`boot.c` around line 84730) sets the display circuits.
  - Its struct pointer is the global at `0x0048aba8`, which holds `0x5bbac0`.
  - PMODE: both read circuits on, fixed alpha `0x80` (50%).
  - DISPLAY1: offset DX +1 pixel, DY +1 line, height one less.
- Result: the screen shows about `0.5*fb(x,y) + 0.5*fb(x-1,y-1)`.
- The whole picture softens. Pixel-scale speckle flattens.
- Read from the struct fields in EE RAM over PINE. PINE reads of the GS registers at `0x12000000` return 0, so the fields were read instead.

## B100: the cause checked on the shots

- B100 re-ran the measure on the port shot and tried the blend. The blend was not built in the renderer.
- Blend script: `research/b93/blend.sh`. It resizes a shot to 640x448, then blends it 50/50 with itself moved one pixel right and down. It writes `SHOT.blend.png`.
- Shots in `/home/rycs/repos/openmx/context/shots/b93/`:
  - `original.png`
  - `port-b94.png` (current main)
  - `port-b94.blend.png` (new)
- The blend explains the lower tier's speckle. Green channel sd:
  - `crowd_low_l`: original 3, port 6, blended 5.
  - `crowd_low_c`: original 3-4, port 6, blended 4.
  - Lower tier rows 92-102: original 2-4, port 4-7, blended 3-5.
- The blend does not explain the upper tier.
  - `crowd_up_c`: original 10, port 20, blended 17.
  - `crowd_up_in`: original 6, port 6, blended 5.
  - Upper crowd rows 52-65 have the same spread in both (4-7 against 4-9).
  - The gap is in rows 66-74, the bright seat edge under the crowd. The patch reaches into it.
  - In the port the edge is brighter (101 against 92 at its top) and climbs faster (rows 66-72: 49 to 92, against 50 to 75).
  - That is not speckle. The blend does not fix it.
  - Blurring both 640 shots to radius 4 gives the same result: `crowd_up_c` sd 6 original, 12 port. So the gap is more than one pixel.
- Dirt patches are unchanged by the blend (sd 7 against 7, and so on).
- Picture: `b100-crowd-compare.png` in this folder. It shows the upper stands at 4x: original on top, port in the middle, port blended below.
- Conclusion: the display blend causes the lower tier's speckle in `crowd_low_c` and the centre rows.
  - `crowd_low_l` keeps a gap (5 against 3), beside its mean gap (49 against 60). Left to B101 with the other mean gaps.
  - B93b should check lower tier sd about 4 and `crowd_up_in` about 5-6.
  - It should not check `crowd_up_c` at 10. The blend cannot reach that.
  - The upper seat edge and the darker crowd go to a follow-up, `B101`.

## Not verified

- The blend was tried on a 640x448 resize of the 960x720 port shot. It was not drawn by the renderer at full size. So B93b's own shots can still differ a little.
- `crowd_low_l` means differ (60 against 49). The upper tier's means differ too (54 against 44, rows 53-64). Both are still not explained.
- Only sx24 was shot.

## Next

- B93b: build the blend as a renderer switch.
- Re-shoot at the same pose.
- Check: lower tier sd about 4, `crowd_up_in` about 5-6. Not `crowd_up_c`.

Next: B93b builds the blend; B101 finds the upper seat edge and the darker crowd.

## Scripts

- `research/b93/measure.sh`: box-resize and patch mean/sd.
- `research/b93/blend.sh`: box-resize to 640x448, then blend 50/50 with a one-pixel shift.
- `research/b93/shoot.sh`: AT-SPI shot of the PCSX2 copy.
- `research/b93/poke_light.py`: the light-poke script from B94 (sets ambient live). Its use for B93 is not recorded here.
