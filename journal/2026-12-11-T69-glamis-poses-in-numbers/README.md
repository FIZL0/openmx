# T69: T65's check in numbers

Result: passes. At all 10 Glamis (nat03) poses, the GPU renderer with `--plants original` draws the bushes the original draws. No pose has a bush the original draws and the port drops. No code changed.

## What was done

- Built release `openmx` at main 45e4b6ef0. This includes B155's plant light clamp at 2, which T65's shots did not have.
- Shot the 10 poses with T65's script, 640x480:
  `./kit display bash journal/2026-12-11-T65-glamis-other-poses/shoot.sh target/t69`
- Compared each shot with the original (T42's shot from 12-10):
  `python3 -I journal/2026-12-11-T69-glamis-poses-in-numbers/posestat.py ~/repos/openmx-mods/out/accuracy/nat03-2026-12-10 target/t69`
- The numbers are in `numbers.md` in this folder.
- `far-off.jpg` in this folder: one row per pose. Original, then GPU original plants, then white where pixels are far off.

## What the numbers measure

- Top band only: 640x300 from the top, above the original's HUD. The original was stretched to 640x480.
- Band mean colour and red share.
- Brightest 20% mean and red share.
- Mean difference per pixel (0-255), on a 160x75 shrink.
- Far off: share of shrunk pixels where a channel is off by more than 40.

## What was seen

GPU original plants vs the original, mean difference / far off:

| Pose | Mean diff | Far off |
|---|---|---|
| start | 16.9 | 18.9% |
| centre-n | 6.7 | 0.0% |
| centre-s | 6.6 | 11.3% |
| centre-w | 6.7 | 5.7% |
| overview | 1.5 | 0.0% |
| ridge | 2.6 | 0.4% |
| lm-bleacher_small | 2.2 | 0.5% |
| lm-bleacher_long | 4.4 | 1.1% |
| lm-billboard_fullbore_05 | 3.8 | 1.6% |
| live | 16.9 | 18.6% |

Where the far-off pixels are:

- start and live: the port's sun glare around the sun, and the rider. The shot's ride differs.
- centre-s and centre-w: sun-facing sand, brighter in the port. T65 saw this too.
- ridge, lm-bleacher_small, lm-bleacher_long, lm-billboard_fullbore_05: thin edges of banners and billboards. The camera is a pixel or so off.
- No far-off patch has a bush's shape or place.

GPU original plants vs GPU default:

- At most 0.89 per pixel (start, live, lm-billboard_fullbore_05).
- Every other pose is under 0.25.
- The two look the same in numbers, as they did to the eye in T65.

Software original plants:

- Same as GPU at most poses.
- Further off at lm-bleacher_long (9.2 mean, 9.8% far off), lm-billboard_fullbore_05 (6.0, 4.6%), and overview (3.2 mean).
- Known: the software renderer draws no ground far from where the ride starts.

Brightest 20%:

- Redder in the port at centre-s (.438 vs .412) and centre-w (.435 vs .410).
- That is the bright sand, not plants.

## Not verified

- The band mixes sky, sand and plants. No per-bush crop was measured. Bushes have no fixed crop across poses.
- The far-off threshold of 40 was picked by hand.
- The originals are T42's shots from 12-10. No new PCSX2 run.
- Mods are read from this machine's `~/repos/openmx-mods/out/mods`.
- No automated test. It needs the game files, which the gate does not have.

## Follow-ups

- None filed. Sun glare and bright sand are known differences, and T65 already noted them.
