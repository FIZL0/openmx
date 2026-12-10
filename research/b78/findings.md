# R75: phone ground check after B78 (iPhone 15 Pro, v0.29.0, 12-09)

Short answer: the ground is sharp enough at 100% render scale and soft at 50%. The phone was stuck at 50%
because its saved settings say `render_scale = 50`, and the GPU has room for more.

## What was run
- Installed release v0.29.0 (has B78) with the rig, rode free09 ("MX Unleashed, the freeride maps") twice, Graphics Auto.
- Run 1: the phone's settings as found. Run 2: the same settings with `render_scale = 100`. Settings put back after.
- Shots: `r75-f09-a/b/c.png` (scale 50, start spot and a barn), `r75-s100-a.png` (scale 100, same start spot as `-a`).
  Compare `r75-f09-a.png` and `r75-s100-a.png`: trees, the fence line and the rubble are visibly crisper at 100.
- Logs: `phone-log-scale50.txt`, `phone-log-scale100.txt`. Saved settings: `phone-settings.txt`.

## Numbers
| | scale 50 (as found) | scale 100 start |
|---|---|---|
| gpu ms a frame | 3.7 to 6.1 (worst 8.8) | 13.0 to 13.6 (worst 14.5) |
| frame | 60 fps, 16.7 ms | 16.7 ms |
| render scale | 0.5 held all ride | 1 → 0.9375 → 0.875 → 0.8125 → 0.75 within the first seconds |

## Why it was soft
- Log line `video: auto, Custom (... scale 50 ...)` appeared at the start of the ride with no `auto graphics ... down to` line before it.
  So the 50% was loaded from the saved settings (`render_scale = 50`, `video = auto`), not picked this run.
  An earlier session's step-down was saved and kept.
- A fixed scale of 50 turns the scale ladder off: no `render scale: ... (auto)` lines in run 1, and the GPU sat at about 5 ms of a 16.7 ms frame.
- With the scale at 100 the ladder (P399) is on, and it settles at 0.75 with the GPU near 13 ms: still holds 60 fps. So 75% is what this phone can do, not 50%.
- 512 px texture cap (P223) is in force (`textures: 512 px at most (a phone's)`); it cannot be told apart from the scale in these shots.

## Not done
- The semi truck's wooden ramp was not shot: it sits on the road near Cleveland and is hard to reach by touch.
  The ground near the machine was shot instead. The ramp texture's disc size (`--dump-textures`) was not read.
- MX World (world_mxu_free) is the "freeride maps" entry and was ridden; free09 is one of its five tiles, so one ride covers both.
- Who saved `render_scale = 50` was not traced; the likely cause is an earlier Auto step-down being saved.

## Ramp texture size (added 12-10, after B143 landed)
- Ran `openmx --dump-textures` on the disc (10786 textures). Every wooden or trailer texture in the free09 set is small:
  `free09_logtrailer` 256 x 256; `woodsiding2`, `woodsiding4`, `woodentowerwood` 128 x 128.
  The semi truck's own textures (`semi_trailer_*`, `semi_cab`) are 256 x 256 (sx12 set).
- I could not tie the ramp in the user's shot (`IMG_2759`) to one file by name. Its planks look like one of these 128 to 256 px pictures.
- All are under the phone's 512 px cap (P223), so the cap does not touch them. It cannot be why the ramp is soft.
- Why it is soft: a 128 to 256 px picture covers about a third of a 2600 px wide screen in the shot, so each texel is many screen pixels.
  The render scale (50 at the time) softens it further, but even at 100 it stays soft. This is the disc's own detail, not a bug.
- Not shot on the phone: the ramp itself (hard to reach by touch). The ramp-to-file match is a guess.
