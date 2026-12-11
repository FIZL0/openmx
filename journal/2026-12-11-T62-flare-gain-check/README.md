# T62: the sun flare gain of 1.64 checked on more poses and a second track

The gain of 1.64 (F118) holds. Glamis (nat03) sun-edge and sun-low, and MX vs. ATV's San Diego (`mxvatv_sx04`, another flare picture, SunFlare20, and size, 200) on three poses, all come within 7 % of the original in total added light. On MX vs. ATV's Las Vegas (`mxvatv_sx13`, flareAlpha 30, SunFlare27) the whole picture with the flare is within 2.2 % of the original on every ring, but the flare's own light could not be split out there (see its section). No code change; one new test.

## What I did

- Release build of this branch (main with F118).
- Port shots with `shoot.sh` (R92's script, made general: track and poses as input), run under `./kit display` on the GPU renderer, 640x480, `--graphics original`.
- "Without" = scratch copies of the track folders with `NumberOfSunFlares=0`, under the worktree's ignored `tmp/t62/noflare`.
- Glamis: compared with R92's original shots on PCSX2's software renderer (`~/repos/openmx-mods/out/accuracy/nat03-r92-sw` and `-hw`), same poses as R92 (`nat03.poses`).
- San Diego: shot the original fresh.
  - Kit copy 9, `Renderer = 13` in its PCSX2.ini, loaded state slot 5 (T42's Free Ride track list), pressed Down to San Diego, Cross twice, waited 70 s.
  - On the software renderer, presses 1.3 s apart were dropped (T60) and landed on Highlands (sm02, no flare). `downs.sh` takes the gap as an argument; 3 s apart worked (8 + 1 + 3 presses, then 1 Up).
  - `kit pine save 8`, `kit state ram 8`, `accuracy pose` gave viewport 0xffeb90.
  - Shot three poses with `accuracy shoot --viewport 0xffeb90 --settle 2000` into `~/repos/openmx-mods/out/accuracy/sx04-t62-sw/` (not in git).
  - Stopped the copy, set `Renderer = -1` back, started it, loaded slot 8, shot the same poses into `sx04-t62-hw/`. The hardware renderer does not draw the flare (R91), so it stands for "no flare".
  - Copy stopped afterwards; ini is back at -1.
- San Diego poses (`sx04.poses`). Eye is the scene start 444.12, 114.83, 729.65. Sun is 38.8 degrees up, yaw -123.8.
  - sun-up: pitch 19, sun 20 degrees above centre (as in Glamis' start).
  - sun-mid: pitch 29.
  - sun-edge: yaw -147.4, sun towards the right.
- Numbers: R92's `flare_diff.py` (`journal/2026-12-10-R92-flare-port-vs-software-original/flare_diff.py`).
  - Glamis: rows above 250, as in R92.
  - San Diego: all rows above 470. The software minus hardware original adds 0.1 to 0.4 at r 200 to 300, so the stands and crowd do not leak into the numbers.

## Glamis (nat03): added luminance

Original is R92's number; port is now. Diff is port against original.

| pose | r48 | r64 | r80 | r100 | r130 | r160 | total (k) |
|---|---|---|---|---|---|---|---|
| sun-edge, original / port | 81.0 / 78.6 | 61.9 / 60.6 | 47.3 / 47.2 | 32.1 / 33.4 | 17.7 / 20.1 | 8.9 / 11.2 | 2826 / 2925 |
| sun-edge, diff | -3.0 % | -2.1 % | -0.2 % | +4.0 % | +14 % | +26 % | +3.5 % |
| sun-low, original / port | 81.8 / 78.8 | 66.5 / 60.9 | 54.5 / 48.7 | 38.8 / 36.0 | 20.5 / 20.4 | 8.9 / 9.7 | 2652 / 2830 |
| sun-low, diff | -3.7 % | -8.4 % | -10.6 % | -7.2 % | 0 % | +9 % | +6.7 % |

Start pose, for reference (F118's check): within 4 % at r48 to r100, total +5.6 %.

## San Diego (sx04): added luminance

Original is software minus hardware. Port is with minus without.

| pose | r32 | r48 | r64 | r80 | r100 | r130 | total (k) |
|---|---|---|---|---|---|---|---|
| sun-up, original / port | 73.3 / 69.0 | 52.3 / 50.4 | 36.9 / 36.7 | 25.7 / 26.9 | 11.9 / 13.4 | 2.6 / 4.6 | 1484 / 1488 |
| sun-up, diff | -5.9 % | -3.6 % | -0.5 % | +4.7 % | +12.6 % | +2.0 levels | +0.3 % |
| sun-mid, original / port | 73.3 / 69.4 | 52.4 / 50.2 | 37.0 / 36.4 | 25.8 / 26.8 | 12.5 / 12.5 | 3.0 / 4.9 | 1524 / 1506 |
| sun-mid, diff | -5.3 % | -4.2 % | -1.6 % | +3.9 % | 0 % | +1.9 levels | -1.2 % |
| sun-edge, original / port | 70.6 / 69.3 | 50.6 / 50.2 | 35.7 / 36.3 | 24.7 / 26.8 | 11.7 / 13.3 | 2.1 / 4.9 | 1384 / 1456 |
| sun-edge, diff | -1.8 % | -0.8 % | +1.7 % | +8.5 % | +13.7 % | +2.8 levels | +5.2 % |

At r130 the numbers are 2 to 5 levels out of 255, so the diff is given in levels: as a share it is +63 % to +133 %, the port's tail again (see Reading).

Flare centre of mass, original vs. port (px):

- sun-up: 326,127 vs. 320,118 (about 11 px). Peak spot 322,116 vs. 318,118 (4 px).
- sun-mid: 327,196 vs. 320,181 (about 17 px). Peak spot 322,182 vs. 320,178 (4 px).
- sun-edge: 445,109 vs. 444,103 (6 px). Peak spot 446,100 vs. 444,96 (4 px).

The peak spots are within 4 px. The centres of mass are 6 to 17 px apart, the original's lower down in every pose (not looked into).

## Las Vegas (sx13): the whole picture

MX vs. ATV's Las Vegas: flareAlpha 30 (not 50), picture SunFlare27, size 250. Shot the same way as San Diego: 48 Downs 1.3 s apart on the hardware renderer (no presses dropped there), Cross twice, viewport 0x1104630; hardware shots first, then `Renderer = 13`, load slot 8, software shots. Eye at the scene start 726.65, 101.78, 286.41; the sun is 25.1 degrees up, yaw 136.15. Poses (`sx13.poses`): sun-mid (pitch 15.1, sun 10 degrees above centre), sun-high (pitch 20.1), sun-edge (yaw 112.55, pitch 15.1). Lower pitches put the sun on the stands' roof.

The added-light method does not work here:

- Software minus hardware gives only 0.38 of what the port adds (total 489k against 1300k on sun-mid).
- But the original's hardware shot is already bright round the sun, where the port without its flare is not: luminance at the sun 250 against 194, r32 230 against 198, r48 220 against 204; equal from r130 out. Either the hardware renderer draws part of the flare on this track, or the original's sky has a glow round the sun that the port lacks. Not found which.
- So the plain pictures were compared instead, with R92's `profile.py`, the same centre in all four.

Ring median luminance (upper half), original on the software renderer / port now:

| pose | r16 | r32 | r48 | r64 | r80 | r100 | r130 | r160 |
|---|---|---|---|---|---|---|---|---|
| sun-mid | 255 / 255 | 252.4 / 253.4 | 232.0 / 234.8 | 223.2 / 223.2 | 215.9 / 217.7 | 199.9 / 200.4 | 187.9 / 188.8 | 181.7 / 184.1 |
| sun-high | 241.4 / 243.2 | 230.4 / 230.8 | 220.6 / 221.6 | 207.4 / 208.7 | 202.5 / 202.4 | 188.9 / 191.4 | 177.3 / 178.5 | 171.3 / 174.1 |
| sun-edge | 255 / 255 | 249.5 / 252.3 | 228.2 / 231.2 | 223.1 / 224.1 | 217.8 / 219.3 | 203.4 / 205.3 | 185.2 / 187.3 | 179.1 / 183.1 |

- With the flare on, the port's picture is within 2.2 % of the original's on every ring of every pose (most within 1.3 %).
- Near the sun the sky is near white, so the flare clips there in both; the match says most from r48 out.
- If the original's own flare is software minus the port's no-flare sky (the hardware renderer drawing part of the flare), the gain fits. If the original's sky has a glow the port lacks, the port's flare is too strong here and the match is a coincidence across three poses; the near-equal pictures on every ring make that the less likely reading, but it is not proved.

## Reading

- Strength matches on Glamis and San Diego. r32 to r80 is within 6 % everywhere except Glamis sun-low r64 (-8.4 %) and r80 (-10.6 %), and San Diego sun-edge r80 (+8.5 %). Totals are within 7 % (San Diego alone within 6 %).
- Las Vegas (alpha 30, another picture) cannot be measured the same way, but its whole picture matches within 2.2 % with the gain.
- The tail is a little strong in the port on both tracks: r100 to r160, up to +14 % on San Diego (and 2 to 3 levels at r130) and +26 % at r160 on Glamis. R92 found the same. That is the size (about 6 % too big, R92), left as F118 said.
- The core is clipped (255) in both, so peak values say nothing.
- Glamis sun-low's r64 to r100 shortfall was in R92 too (ratio 1.78 to 1.81 there, against 1.65 elsewhere). So it is that pose, not the gain.
- San Diego uses another picture (SunFlare20, not SunFlare33) and another size (200, not 250). It still needs the same gain. The 1.64 is not a Glamis-only number.

## New test

- `crates/game-render/tests/sun_flares.rs`: `san_diego_flare_draws_at_the_originals_strength`.
- It reads San Diego's toy lines as the mod has them: keys padded with spaces and a tab, CR LF line ends. Expects flareAlpha 50, flareScreenSize 200, sample size 26, picture SunFlare20.
- It draws at alpha 82. No disc needed.

## A trap: two different sx04s

- The disc test `every_tracks_flares` lists sx04 among tracks with no flare. That is MX Unleashed's own sx04 (the test ran here with the disc; it did not skip).
- San Diego here is MX vs. ATV Unleashed's sx04 (`mxvatv_sx04`), a different track. Its toy has a flare, and the original draws one. No clash.

## Pictures

- `sx04-orig-sw_port.jpg`: original on the software renderer (left), port now (right). Rows are sun-up, sun-mid, sun-edge, top to bottom. 50 %.
- `nat03-orig-sw_port.jpg`: same layout, Glamis sun-edge and sun-low.
- `sx13-origsw_orighw_port_portnoflare.jpg`: Las Vegas sun-mid (top) and sun-high. Left to right: original on the software renderer, original on the hardware renderer, port now, port without its flare. 40 %.

## Not verified

- Three tracks: Glamis, San Diego, Las Vegas. Other flare pictures (SunFlare48 on several motocross and freestyle tracks, 31, 33 with alpha 25, and others) and alphas (25, 40, 75, 90) were not compared with the original.
- On Las Vegas the flare's own strength was not measured, only the whole picture (see its section). Why its hardware shot is bright round the sun is filed as R99.
- The sun was never behind anything in these poses. The port's occlusion was not compared with the original's.
- The original's shots are the harness's 593x445 window shot, stretched to 640x480.
- The hardware shot stands in for "the original without a flare". On Glamis and San Diego, far from the sun it adds 0.1 to 0.4, so that holds there. On Las Vegas it does not hold (above).
- Why the original is brighter than its toy's alpha says is still not found (R92).
