# R92: Glamis (nat03) sun flare, port vs. the original on PCSX2's software renderer

Result: the port's flare is about 1.64 times too dim. Its size is about 6 % too big, and its place is within 3 px. The number to change is the tint alpha in `crates/game-render/src/sun_flare.rs` `glow()`: `self.alpha / 128.0` should be `self.alpha * 1.64 / 128.0` (queued as F118). Nothing in the product was changed here.

## Note for every later original shot: flares need the software renderer

- PCSX2's hardware renderer does not draw the original's sun flare (R91). Its z-buffer read-back is not reproduced.
- For a shot of the original that must show a flare, set `Renderer = 13` in the copy's `inis/PCSX2.ini` (`~/runs/ps2-decomp-kit/pcsx2/s9/PCSX2/` for copy 9), start the copy, load the state, shoot, stop, and set it back to `-1`. Done and put back here.
- Software shots also keep the ground and plants the same as hardware ones (R91), so they are safe for other comparisons, only slower.

## What I did

- Copy 9 (MX vs. ATV Unleashed, PCSX2 v2.9.192), state slot 8 (Glamis, live), viewport `0x1271ac0` as in T42.
- Shot the original with the accuracy harness `shoot` in two runs: software (`Renderer = 13`) and hardware (`-1`). The hardware shot has no flare, so software minus hardware is what the original's flare adds.
  - Files: `~/repos/openmx-mods/out/accuracy/nat03-r92-sw/` and `nat03-r92-hw/` (not in git).
- Shot the port at the same poses (`shoot.sh` here: GPU renderer, 640x480, `--graphics original`, the 10-29 import of nat03, as in T46), once with the flare and once with the nat03 toy edited to `NumberOfSunFlares=0` (scratch copy under `tmp/`). Port with minus without is what the port's flare adds.
- `flare_diff.py` gives, per pose, the added luminance round the sun: mean by ring, sky rows only (above row 250). `profile.py` is a plain radial profile of one picture.
- Poses (all 85 degree fov, from the 640x480 frame):
  - start: `2884.3198,490.81,2729.14,-126.40877,-12,85`
  - live: the game's own camera at load (`2883.5154,487.09488,2728.043,-125.325325,-9.534143,85`)
  - sun-edge (new): start's eye, yaw -150, so the sun sits near the right of the frame
  - sun-low (new): start's eye, pitch -2, so the sun sits lower in the frame
- Check of the numbers: set the scratch toy to `FlareAlpha=82` (and in a second run also `FlareScreenSize=235`) and shot again. Profile and total then match the original.

## Numbers

Added luminance (0 to 255), mean over the sky rings round the sun. Original = software minus hardware; port = with minus without flare.

| r (px) | orig start | port start | ratio | orig sun-edge | port sun-edge | ratio | orig sun-low | port sun-low | ratio |
|---|---|---|---|---|---|---|---|---|---|
| 32 | 102.0 | 65.9 | 1.55 | 108.8 | 65.8 | 1.65 | 102.3 | 65.8 | 1.55 |
| 48 | 81.6 | 48.9 | 1.67 | 81.0 | 48.7 | 1.66 | 81.8 | 48.8 | 1.68 |
| 64 | 62.6 | 37.3 | 1.68 | 61.9 | 37.3 | 1.66 | 66.5 | 37.4 | 1.78 |
| 80 | 47.5 | 28.8 | 1.65 | 47.3 | 28.8 | 1.64 | 54.5 | 30.1 | 1.81 |
| 100 | 32.4 | 20.3 | 1.60 | 32.1 | 20.3 | 1.58 | 38.8 | 22.2 | 1.75 |
| 130 | 17.6 | 11.9 | 1.48 | 17.7 | 11.9 | 1.49 | 20.5 | 12.5 | 1.64 |
| 160 | 9.4 | 7.4 | 1.27 | 8.9 | 7.1 | 1.25 | 8.9 | 6.1 | 1.46 |

- Strength: the original adds about 1.65 times what the port adds over r 32 to 100 (the part clear of clipping at 255). Port flareAlpha 50 acts like 82 in the original.
- Size: the original falls off a little faster in the tail. Matching the tail alone gives about 0.93 of the port's size (flareScreenSize 250 to about 232). Matching the totals gives 0.94. That is inside what the pose-to-pose scatter allows, so leave the size.
- Place: the flare's centre of mass differs by 3 px or less (start: original 327,119, port 324,116; sun-edge: 480,114 vs 477,112).
- Total added light (sum, thousands): start 2905 vs 1903, sun-edge 2826 vs 1818, sun-low 2652 vs 1755. Port is 0.63 to 0.66 of the original's.
- The core is clipped in both (255), so peak numbers say nothing about the strength.
- Far from the sun (r 250 and 300) both add nothing (0.1 to 0.2), so software and hardware originals differ only by the flare there.
- live (the game's own camera at load; the port was put at the pose it read): original 88.3, 64.5, 50.0, 37.6, 24.2, 13.9, 7.2 at r 32, 48, 64, 80, 100, 130, 160; port 65.8, 48.7, 37.4, 28.8, 20.3, 11.9, 7.4. Ratios 1.34, 1.32, 1.34, 1.31, 1.19, 1.17, 0.97. Total 2396k vs 1912k (1.25).
  - This is lower than the other poses (1.65). The flare centres differ by 30 px (original 286,134, port 317,130): the camera in the saved game was not exactly the pose read, so the pair is not like-for-like and the rings are cut at different places. It is the weakest of the three; the gain of 1.64 rests on start, sun-edge and sun-low (and the live ratio says the true gain may be nearer 1.3 to 1.65).
- Rebuilding the "without flare" half: copy the track folder, set `NumberOfSunFlares=0` in `Env/nat03/Nat03.toy`, and run `M=<that mods folder> bash shoot.sh OUT`. The with-flare half is `shoot.sh OUT` alone. Alpha checks: `FlareAlpha=82`, and 82 with `FlareScreenSize=235`, in the same toy.

Check of the fix, start pose, same rings (orig / port with `FlareAlpha=82` / port with 82 and size 235):

| r | orig | alpha 82 | alpha 82, size 235 |
|---|---|---|---|
| 48 | 81.6 | 78.6 | 74.6 |
| 100 | 32.4 | 33.4 | 29.5 |
| 130 | 17.6 | 19.8 | 16.5 |
| 160 | 9.4 | 11.8 | 9.2 |
| total (k) | 2905 | 3068 | 2737 |

- Alpha 82 alone is within 6 % on the total and 4 % at r 48 to 100, but overshoots the tail (r 130: +12 %, r 160: +26 %). With size 235 the tail is within 6 % but r 48 is 9 % low and the total 6 % low. So the strength is the clear gap (gain 1.64); the size gap is real but small (about 6 % too big, flareScreenSize about 235 to 240). A gain of 1.64 with the size left is the minimal change; the size trim is optional and F118 may try it.

Pictures (original on the software renderer, port now, port with `FlareAlpha=82`; 60 %): `start-…`, `live-…`, `sun-edge-…`, `sun-low-…` `.jpg`.

## Why the original's flare is stronger (not found)

- The toy says alpha 50, which the port draws as 50/128. The original's picture is 1.64 times that. Not traced. Candidates: the toy's `Saturation=T` zone (`SaturationMaxColor` alpha 180, read and not drawn here), or the filter drawing the sprite twice. A gain fits the pictures either way; where the real cause is, other tracks may need a different gain.

## Not verified

- Only nat03 (one flare picture, `SunFlare33`) was compared. Other tracks may need another gain.
- The sun was never occluded in these poses, so the port's occlusion share (rays vs. the original's depth sample) was not compared.
- The strength is measured at r 32 to 100 only; the core is clipped in both.
- The hardware shot stands in for "the original without a flare". Far from the sun it adds 0.1, so that holds, but the hardware renderer might still differ in the sun's own sky glow.
- The pixel numbers use the harness's 593x445 window shot stretched to 640x480.
- live is not a like-for-like pair (the rider differs).
- The fix (F118) was not made; the alpha 82 check was done by editing the scratch toy, not the code.
