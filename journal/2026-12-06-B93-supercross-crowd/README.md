# B93: sx24 crowd is speckled in the port, flat in the original

The port's sx24 crowd has more pixel speckle than the PS2 original's. The cause is the original's display set-up, which softens the whole picture. Building that softening in the port is filed as B93a.

Context: `journal/2026-12-05-B87a-supercross-stands/`. B87a ruled out seat LOD groups, the `.atm` mips and a PS2 mip-level shader trial.

## Summary

- The crowd means match. The spread does not: the port's is about twice the original's in both tiers.
- Cause: the original's display circuits blend each pixel with its neighbour.
- Not built here. B93a builds the blend.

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

## Not verified

- The blend is not built. So it is not shown that it brings the port's spread down to the original's.
  - A 50/50 blend of pixel noise with a one-pixel shift only halves the variance.
  - That may lower sd by about 1.4x, not 2x. Other filtering may cover the rest.
  - B93a's shots will tell.
- `crowd_low_l` means differ (60 against 49). Not explained.
- Only sx24 was shot.

## Next

- B93a: build the blend as a renderer switch.
- Re-shoot at the same pose.
- Check: crowd sd matching. Lower tier about 3-4, upper tier about 10.

## Scripts

- `research/b93/measure.sh`: box-resize and patch mean/sd.
- `research/b93/shoot.sh`: AT-SPI shot of the PCSX2 copy.
- `research/b93/poke_light.py`: the light-poke script from B94 (sets ambient live). Its use for B93 is not recorded here.
