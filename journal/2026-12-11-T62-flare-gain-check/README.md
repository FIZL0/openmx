# T62: the sun flare gain of 1.64 checked on more poses and a second track

The gain of 1.64 (F118) holds. Glamis (nat03) sun-edge and sun-low, and MX vs. ATV's San Diego (`mxvatv_sx04`, another flare picture, SunFlare20, and size, 200) on three poses, all come within 7 % of the original in total added light. No code change; one new test.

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
| sun-up, diff | -5.9 % | -3.6 % | -0.5 % | +4.7 % | +12.6 % | | +0.3 % |
| sun-mid, original / port | 73.3 / 69.4 | 52.4 / 50.2 | 37.0 / 36.4 | 25.8 / 26.8 | 12.5 / 12.5 | 3.0 / 4.9 | 1524 / 1506 |
| sun-mid, diff | -5.3 % | -4.2 % | -1.6 % | +3.9 % | 0 % | | -1.2 % |
| sun-edge, original / port | 70.6 / 69.3 | 50.6 / 50.2 | 35.7 / 36.3 | 24.7 / 26.8 | 11.7 / 13.3 | 2.1 / 4.9 | 1384 / 1456 |
| sun-edge, diff | -1.8 % | -0.8 % | +1.7 % | +8.5 % | +13.7 % | | +5.2 % |

Flare centre of mass, original vs. port (px):

- sun-up: 320,118 vs. 326,127.
- sun-edge: 444,103 vs. 445,109.
- sun-mid: 320,181 vs. 327,196. Peak spot 320,178 vs. 322,182 (4 px).

All three within 6 px, except sun-mid's centre (about 15 px down, peak within 4 px).

## Reading

- Strength matches on both tracks. r32 to r80 is within 6 % everywhere except Glamis sun-low r80 (-10.6 %) and San Diego sun-edge r80 (+8.5 %). Totals are within 7 %.
- The tail is a little strong in the port on both tracks: r100 to r160, up to +14 % on San Diego and +26 % at r160 on Glamis. R92 found the same. That is the size (about 6 % too big, R92), left as F118 said.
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

## Not verified

- Only two tracks, Glamis and San Diego. The other flare pictures (SunFlare48 on the motocross and freestyle tracks; flareAlpha 25 on mc01) were not compared with the original. A track with a different alpha is still unchecked.
- The sun was never behind anything in these poses. The port's occlusion was not compared with the original's.
- The original's shots are the harness's 593x445 window shot, stretched to 640x480.
- The hardware shot stands in for "the original without a flare". Far from the sun it adds 0.1 to 0.4, so that holds.
- Why the original is brighter than its toy's alpha says is still not found (R92).
