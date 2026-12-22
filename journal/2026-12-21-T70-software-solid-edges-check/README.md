# T70: check software renderer solid plant edges (Glamis nat03)

Result: passes on the default plant settings. The software renderer now draws the Glamis hill bushes filled, like the GPU renderer. With `--plants original --foliage original` it still speckles (filed as a follow-up).

## First try (blocked)

- B157 was still open on main, and `crates/game-render/src/raster.rs` had no commit since T56's shots.
- Blocked with `--after B157`.

## Run after B157 (12-21)

- Main at 07c7cfaa7, which has B157 (software renderer reads far bushes from coverage-kept levels).
- Built the openmx release in this worktree.
- Ran `journal/2026-12-11-T56-glamis-solid-plant-edges/shoot.sh` under `./kit display`: all five variants shot.
- Picture: `centre-e-hill-bushes-after-b157-3x.jpg`. Crop x 260-460, y 180-310, 3x nearest-neighbour.
  - Left to right: the original (T42's shot, scaled to 640x480 first), GPU default, GPU with `--plants original --foliage original`, software default, software with the original plant flags.
  - The original is scaled before the crop here; T56's pictures cropped it unscaled, so its framing differs a little from theirs.

## What was seen

- Software default: both hill bushes are filled in the body, like the GPU default. Next to T56's after-B153 picture, the single-pixel dots are gone from the inside.
- Software default: the edges still have a thin fringe of loose single pixels and a few holes. The GPU edge is cleaner, but the GPU also has holes. Judged close enough to "filled like the GPU shot".
- Software with `--plants original --foliage original`: still speckles into dots, as before. The GPU with the same flags draws the bushes filled. B157's journal already noted this and left it out of its scope.
- Follow-up filed for that case: B162.

## Not verified

- Only one pose (centre-e) and one frame size (640x480).
- Judged by eye from the crops; no pixel count.
- Software with the original plant flags: not solid; left to the follow-up.
