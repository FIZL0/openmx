# F97: the maps' ground from their baked pages alone on the iPhone

Result: painting the disc maps' ground from their baked pages alone takes the iPhone 15 Pro's
GPU time a frame at `mxu_free07`, Phone preset, from about 9.5 ms to about 6.1 ms. The
per-pixel splat was most of the cost. Reduced Model Detail now paints the maps' ground this
way, so it is the Phone preset's ground (and Low's, since both use Reduced).

The Phone preset as shipped measured 6.0-6.2 ms a frame. The worst second of each step was
8.5-8.7 ms, so it is not under 8 ms in every second.

## What changed

- A new renderer field, `sharp_reach` (feet; the view uniform's `eye.w`). Within it the
  splat runs per pixel. It fades out over 40 ft (`SHARP_FADE_FT`) to the baked pages past it.
- Past the reach a map shows its baked page with its detail map, as a map without the splat does.
- Default everywhere. Reduced detail sets it to 0.
- Keeping the splat only within 60 ft of the eye saved only about 0.5 ms. Most of the ground's
  pixels are within 60 ft. So it is all or nothing: pages alone everywhere.
- The `views-off.txt` cycle gained steps `stand-in`, `splat` (pages alone everywhere) and
  `near` (splat within `reach=N` ft, default 60). The file picks steps by word, e.g.
  `30 maps stand-in splat near reach=60`.
- The line a second now counts the stand-in's draws and triangles.
- Look: the ground near the rider is softer, without the splat's fine detail. The colours
  stay the same, since they come from the same baked pages. The Model Detail row's help now
  says Reduced paints the freeride maps' ground without its fine detail up close.

## The far stand-in, timed apart

- The stand-in (V92) costs about 1.4 ms at most (8.1 vs 9.5).
- The stand-in's step also had fewer maps' triangles in some seconds, so that figure is loose.
- T18's "maps' ground" 7-11 ms included the stand-in.
- The maps' own ground alone is about 6.5 ms (9.5 with everything on, 3.0 with the maps' ground
  off and the stand-in kept).

## How it was timed

- iPhone 15 Pro, `world_mxu_free` from spawn at `mxu_free07`, standing, Phone preset rows
  (scale 75, limit 60).
- Run 1: build 0ab6f83b4. Video = custom with the Phone rows. `views-off.txt`:
  `30 maps stand-in splat near reach=60`, 30 s steps, two cycles.
- Run 2: build 272e38dc9 (build 6035). The Phone preset as picked (video: chosen, Phone,
  detail reduced). `views-off.txt`: `30 maps`.
- First 3 s of each step left out of the averages.
- Logs: `2026-12-04-phone-parts-run1.txt` and `2026-12-04-phone-preset-run2.txt` in this folder.

## Run 1 (build 0ab6f83b4)

| step | off                   | gpu ms a frame | worst second |
|-----:|-----------------------|---------------:|-------------:|
| 1    | none                  | 9.50           | 13.68        |
| 2    | maps' ground          | 3.10           | 5.66         |
| 3    | stand-in              | 8.16           | 12.68        |
| 4    | maps' splat (pages)   | 6.09           | 9.61         |
| 5    | maps' far splat (60 ft) | 9.03         | 12.48        |
| 6    | none                  | 9.63           | 13.76        |
| 7    | maps' ground          | 2.96           | 5.33         |
| 8    | stand-in              | 8.05           | 11.81        |
| 9    | maps' splat (pages)   | 5.55           | 8.69         |
| 10   | maps' far splat only  | left out (3 s) |              |

The maps' ground was 7-8 draws, about 165-193k triangles. The stand-in was 2 draws, 8k
triangles.

## Run 2 (build 272e38dc9, Phone preset as shipped, pages alone)

| step | off          | gpu ms a frame | worst second |
|-----:|--------------|---------------:|-------------:|
| 1    | none         | 6.21           | 8.48         |
| 2    | maps' ground | 3.03           | 5.36         |
| 3    | none         | 6.02           | 8.56         |
| 4    | maps' ground | 2.84           | 4.46         |
| 5    | none         | 6.22           | 8.68         |

With pages alone the maps' ground costs about 3.2 ms of the 6.1.

## Not timed

- A moving ride with pages alone was not timed. Standing only.

Next: a moving timing of the Phone preset.
