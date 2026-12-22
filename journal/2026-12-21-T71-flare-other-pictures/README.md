# T71: the sun flare gain of 1.64 checked on three more flare pictures and alphas

The gain of 1.64 (F118) holds for three more pictures and three more alphas, on MX vs. ATV Unleashed tracks:

- Killington (`mxvatv_mc01`, SunFlare48, flareAlpha 25, size 250): totals within 5.4 %.
- Maple Hill (`mxvatv_nat10`, SunFlare31, flareAlpha 40, size 250): totals within 2.7 %.
- Northern Lights (`mxvatv_nat16`, its moon: MoonFlare01, flareAlpha 70, size 85): the rings round the moon within 12 %.

No product change; one new test. With T62, the gain is now checked on six pictures (33, 20, 27, 48, 31, MoonFlare01) and five alphas (25, 30, 40, 50, 70).

## What I did

- Same method as T62: R92's `flare_diff.py`, T62's `shoot.sh` for the port, `--graphics original`, GPU renderer, 640x480, under `./kit display`.
- "Without" = scratch copies of the track folders with `NumberOfSunFlares=0`, under the worktree's ignored `tmp/t71/noflare`.
- Original: kit copy 9 (PCSX2 v2.9.192), hardware renderer to drive the menus.
  - Loaded slot 5 (Free Ride track list, cursor on St. Paul FMX).
  - Pressed Down and Up 1.3 s apart, Cross twice, waited 70 s.
  - `kit pine save 8`, `kit state ram 8`, `accuracy pose` for the viewport.
  - Shot the hardware poses (no flare).
  - Stopped the copy, set `Renderer = 13`, started it, loaded slot 8, shot the software poses (flare).
  - Copy stopped at the end; ini back at `Renderer = -1`.
- Track list places found on the way (for the next one): 1 St. Paul FMX ... 8 Little Rock FMX, 9 Desert Oasis, 10 Killington, 11 Red Country, 12 Glamis South, 13 Woodstock, 14 Monster Stadium, 15 Trophy Stadium, 16 19th Hole, 21 Glamis, 22 Maple Hill, 23 Tipperary, 24 Goblin Gulch, 25 Oceanside, 26 Santiago, 27 Deadman Wash, 28 Northern Lights.
- Viewports: Killington 0x124ae50, Maple Hill 0xf9abe0, Northern Lights 0x12c9b20.
- Poses (`*.poses`: name x,y,z,yaw,pitch,fov).
  - Eye at the game's start camera raised 40 ft. Killington also moved 60 ft sideways, so the port's blue "Open Class" banner column is not on the sun.
  - sun-up: sun 20 degrees above centre.
  - sun-mid: 10 degrees higher.
  - sun-edge: yaw 23.6 degrees off, sun to one side.
- Sun direction, from the toy's Position minus TargetPosition:
  - Killington: yaw -135, 23.4 degrees up.
  - Maple Hill: yaw -132.9, 25.6 up.
  - Northern Lights moon: yaw 133.85, 22.25 up.
- Original shots: `~/repos/openmx-mods/out/accuracy/{mc01,nat10,nat16}-t71-{hw,sw}/` (not in git).
- Numbers: rows above 300 (Northern Lights: 250).

## A snag: `accuracy shoot` calls every shot cut short

- Copy 9's window is now 2763x2072 (it was 593x445 in T42). Each PCSX2 screenshot takes about 15 s to write.
- `shoot` looks in the config folder's snaps (`~/runs/...`), not the ini's (`~/repos/ps2-decomp-kit-slots/...`). It reports "the screenshot is cut short" for every pose.
- The shots are whole in the ini's snaps folder.
- `take3.sh OUT` takes the newest three there, in order: sun-up, sun-mid, sun-edge. It resizes them to 640x480. Run it about 30 s after `shoot` ends.
- The pose was held while each shot was taken, so the pictures line up with the port's.
- `kit shot` alone has the same trouble. Read the newest file in the ini's snaps folder after about 20 s.

## Killington (mc01): added luminance

Original is software minus hardware. Port is with minus without.

| pose | r32 | r48 | r64 | r80 | r100 | r130 | r160 | total (k) |
|---|---|---|---|---|---|---|---|---|
| sun-up, original / port | 70.0 / 69.3 | 57.1 / 57.2 | 44.7 / 45.7 | 35.0 / 36.2 | 24.3 / 26.3 | 13.8 / 15.1 | 5.8 / 7.1 | 2228 / 2285 (+2.6 %) |
| sun-mid, original / port | 71.6 / 69.4 | 58.4 / 57.4 | 46.2 / 45.6 | 35.9 / 36.2 | 25.9 / 26.4 | 14.1 / 15.2 | 7.0 / 8.1 | 2159 / 2276 (+5.4 %) |
| sun-edge, original / port | 73.2 / 71.6 | 59.8 / 57.7 | 47.6 / 45.9 | 37.1 / 36.2 | 25.8 / 26.4 | 13.4 / 14.4 | 6.2 / 7.4 | 2197 / 2212 (+0.7 %) |

- Centre (r0 to r8): original 87 to 91, port 82 (-6 to -10 %). Not clipped here: the overcast sky is grey.
- It rains on Killington in the original. The streaks differ between shots but average out in the ring means.
- Flare centre of mass within 2 to 7 px (orig 328,132 / port 321,130; 321,178 / 316,174; 470,123 / 469,121).

## Maple Hill (nat10): added luminance

Original is software minus hardware. Port is with minus without.

| pose | r16 | r32 | r48 | r64 | r80 | r100 | r130 | r160 | total (k) |
|---|---|---|---|---|---|---|---|---|---|
| sun-up, original / port | 96.2 / 94.2 | 49.8 / 54.0 | 48.4 / 49.1 | 51.3 / 53.4 | 48.4 / 47.8 | 42.1 / 40.7 | 26.5 / 27.3 | 16.9 / 16.2 | 3058 / 3017 (-1.3 %) |
| sun-mid, original / port | 99.6 / 95.3 | 49.5 / 53.3 | 49.1 / 52.1 | 51.5 / 54.6 | 48.1 / 48.0 | 36.7 / 36.9 | 21.7 / 21.2 | 13.8 / 14.3 | 2994 / 3075 (+2.7 %) |
| sun-edge, original / port | 102.4 / 102.5 | 64.3 / 63.6 | 51.4 / 53.8 | 48.1 / 50.9 | 45.0 / 45.4 | 44.2 / 41.5 | 28.9 / 28.1 | 14.7 / 16.0 | 2932 / 2853 (-2.7 %) |

- Centre 111 in both. The sun is on white cloud and clips at 255, so the centre says nothing.
- Rings r32 to r160 are within 9 % everywhere. The worst is sun-edge r160 (+8.8 %).
- Centre of mass 10 to 13 px apart (orig 329,127 / port 322,116; 328,185 / 322,177; 457,115 / 460,104). The original's is lower in every pose, as T62 saw on San Diego.

## Northern Lights (nat16): the moon

- The moon disc itself is the flare (MoonFlare01). The hardware renderer draws no moon at all.
- Original is software minus hardware. Port is with minus without.

| pose | r0 | r16 | r32 | r48 | r64 | r80 | r100 | total (k) |
|---|---|---|---|---|---|---|---|---|
| sun-up, original / port | 174.4 / 174.2 | 151.5 / 139.1 | 91.2 / 87.9 | 65.1 / 57.0 | 46.7 / 42.4 | 25.8 / 28.2 | 4.4 / 6.3 | 1475 / 1399 (-5.2 %) |
| sun-mid, original / port | 184.1 / 167.3 | 153.3 / 144.4 | 92.3 / 89.4 | 83.4 / 78.7 | 67.8 / 62.0 | 44.9 / 43.3 | 10.9 / 9.2 | 2206 / 1392 |
| sun-edge, original / port | 163.0 / 173.3 | 140.0 / 136.4 | 85.7 / 86.9 | 62.7 / 57.5 | 45.8 / 42.1 | 26.2 / 28.8 | 5.5 / 6.0 | 1818 / 1400 |

- The aurora moves, and is brighter in some original shots. So software minus hardware picks up 4 to 8 levels far from the moon on sun-mid and sun-edge. Their totals say nothing.
- sun-up's total (-5.2 %) is clean: 0.2 to 0.3 far out.
- Round the moon (r0 to r80) the port is within 12 % of the original, on both sides: -12 % at sun-up r48 at worst, +10 % at sun-edge r80.
- The moon's size matches: both fall to about 5 by r100.
- The port's moon is a little dim on average (about 5 %). That is inside the aurora's noise, so left.

## Reading

- The gain of 1.64 is not a per-picture or per-alpha number. It holds from alpha 25 to 70, on three more pictures, and on the moon.
- The tail (r100 to r160) is again a little strong in the port on Killington (+2 to +22 %), as on Glamis and San Diego. That is the ~6 % size gap R92 found. Maple Hill's tail matches.

## New test

- `crates/game-render/tests/sun_flares.rs`: `other_pictures_and_alphas_draw_at_the_originals_strength`.
- It reads the three toys' flare lines, copied by hand from the mods' toys, and their alpha and size.
- It loads no picture: the gain does not depend on the picture in the code, so the test pins the alphas, and the pictures were checked only by the shots above.
- It draws at 41, 65.6 and 114.8 (alpha x 1.64). No disc needed.

## Pictures

- `sun-up-orig-sw_port.jpg`: sun-up of Killington, Maple Hill and Northern Lights (top to bottom). Original on the software renderer left, port now right. 50 %.

## Not verified

- Alphas that go past full strength with the gain. flareAlpha 90 (Austin `mxvatv_sx05` and Austin FMX `fs02`, MoonFlare01) draws at 1.15 times the picture. 75 (Temple of Apophis `nat12`) draws at 0.96. Whether the port's blend and the original's both go past 1 the same way was not checked. Filed as R102.
- Pictures still not compared: SunFlare32, 36, 42, 43, 47, 49, 50 and MoonFlare02 (the second flare on Oceanside and Smuggler's Notch). Alphas 35, 45, 60 not compared. With six pictures and five alphas matching, a gain that changes there is unlikely.
- The sun was never behind anything. Occlusion not compared (as T62).
- The original's shots are the window's 2763x2072 shot stretched to 640x480 (4:3 to 4:3).
- The hardware shot stands in for "the original without a flare". Far from the sun it adds 0.0 to 0.3 on Killington and Maple Hill, so that holds there. On Northern Lights the aurora breaks it far out (above).
