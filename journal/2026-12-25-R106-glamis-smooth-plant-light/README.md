# R106: Glamis plants under the default smooth setting

## Answer
Yes. The smooth setting's matched pictures should take the sided light B179 gave `--plants original`.
- Today, the three far dune bushes at lm-bleacher_long read 1.16 of the original's brightness.
- With the sided light they read 1.01.
- Filed as B180 (the fix task).

## What I did
- Shot 7 Glamis (nat03) poses on this branch's release build, with the default smooth plants (`--foliage original` as T104, and the default cut-out leaves).
- Made each pose twice: once as is, and once on a copy of the map with the EcosystemFile line taken out (no plants).
- Measured with T104's bushes.py, unchanged.
- Tried one change by hand: the sided three-column light on the matched pictures and their cut-out copies. Reverted after. No product code changed.

## Set 1: smooth plants, `--foliage original` (T104's method)

| Pose | Bush | | Plant px | Moved | Original | Port | Brightness, port/original | Red share, original | Red share, port | Brightness of the rest |
|---|---|---|---|---|---|---|---|---|---|---|
| centre-s | near, bottom | near | 10066 | 1,0 | 81,70,49 | 84,72,51 | 1.03 | 0.406 | 0.404 | 0.92 |
| centre-s | on the ridge | far | 684 | 2,0 | 93,79,51 | 91,75,51 | 0.96 | 0.417 | 0.419 | 1.01 |
| centre-s | right of the board | far | 72 | 1,0 | 92,79,51 | 95,79,56 | 1.02 | 0.416 | 0.414 | 1.03 |
| centre-w | near, bottom | near | 5461 | 0,0 | 67,58,41 | 73,63,45 | 1.08 | 0.405 | 0.402 | 0.68 |
| centre-w | on the skyline | far | 1237 | 0,0 | 99,85,61 | 102,88,62 | 1.03 | 0.404 | 0.405 | 1.04 |
| ridge | right, near | near | 3061 | 0,-1 | 85,75,57 | 81,70,51 | 0.93 | 0.391 | 0.402 | 1.13 |
| ridge | row in the dip | far | 1474 | 1,0 | 90,76,54 | 93,78,56 | 1.03 | 0.408 | 0.411 | 1.01 |
| ridge | left of the dip | far | 598 | 0,0 | 79,67,49 | 84,72,52 | 1.06 | 0.404 | 0.404 | 0.93 |
| lm-billboard_fullbore_05 | big one, right | near | 11307 | 1,0 | 81,70,52 | 87,76,57 | 1.09 | 0.399 | 0.397 | 0.98 |
| lm-billboard_fullbore_05 | in front of the fence | near | 2499 | 1,0 | 67,63,49 | 68,65,50 | 1.02 | 0.373 | 0.371 | 1.09 |
| lm-bleacher_small | left of the stand | far | 712 | 0,0 | 94,80,51 | 90,75,52 | 0.95 | 0.418 | 0.416 | 0.94 |
| lm-bleacher_small | dune, upper | far | 151 | 2,1 | 115,92,61 | 112,89,61 | 0.97 | 0.429 | 0.428 | 1.01 |
| lm-bleacher_small | dune, right | far | 802 | 1,0 | 108,88,58 | 105,85,59 | 0.98 | 0.426 | 0.424 | 0.98 |
| lm-bleacher_long | on the dune, right | far | 895 | 1,1 | 73,61,39 | 84,71,49 | 1.16 | 0.419 | 0.410 | 0.98 |
| lm-bleacher_long | behind the stand | far | 761 | 1,0 | 87,72,50 | 91,76,54 | 1.06 | 0.415 | 0.412 | 0.96 |
| start | big one | near | 10010 | 1,1 | 127,105,65 | 126,105,66 | 1.00 | 0.427 | 0.424 | 1.01 |
| start | left | near | 2232 | 0,0 | 97,77,51 | 95,77,52 | 1.00 | 0.433 | 0.424 | 1.08 |
| start | middle | near | 2354 | 1,0 | 106,82,51 | 106,83,53 | 1.01 | 0.445 | 0.436 | 1.02 |

- Near: 8 bushes. Brightness mean 1.02, 0.93 to 1.09.
- Far: 10 bushes. Brightness mean 1.02, 0.95 to 1.16.
- Far rows against 0.90 to 1.10: 9 in, 1 out. The out one is lm-bleacher_long, on the dune, right (1.16). That is the dune B179 was about.

## Sets 2, 3 and 4
- Full tables are in numbers.md beside this file.
- Set 2 (default cut-out leaves, what players see): far 0.95 to 1.15, 9 in, 1 out (the same dune row at 1.15). Near 0.88 to 1.20 (see numbers.md).
- Set 3 (the sided light, trial only): all 10 far rows in 0.95 to 1.09. The dune row is 1.01.
- Set 4 (the sided light, default cut-out leaves, trial only): all 10 far rows 0.94 to 1.08, mean 1.01. The dune row (lm-bleacher_long, on the dune, right) is 0.98, down from 1.15 today. Near rows equal set 2.

## Not every row improved
- With `--foliage original`, sided light moves three far rows up: centre-s right of the board 1.02 to 1.05, ridge row in the dip 1.03 to 1.05, ridge left of the dip 1.06 to 1.09 (close to the 1.10 limit).
- lm-bleacher_long, behind the stand goes 1.06 to 0.95 (cut-out leaves: 1.05 to 0.94).
- The far mean stays about 1.01 to 1.02. The gain is in the one out row.

## Mask check
- fixed_mask.py on the lm-bleacher_long shots: the dune mask grows from 895 to 1360 px.
- On either mask, today reads 1.16 to 1.17. Sided reads 1.00 to 1.01.

## By eye
- The dune crops at 3x: today the three bushes look pale and washed out.
- With the sided light they look like the original's.

## Decisions
- No product code changed. The sided-light edit was a trial and was reverted.
- The trial dropped the matched pictures' paint. That paint makes a picture look like its model (V55). Whether to keep a paint over the sided light is left to B180, which must check the hand-over from model to picture.
- The game pictures are not committed (they are the original's).

## Reproduce
Run from the worktree root. `./kit display` is needed for shoot.sh. The mods folder for the no-plants run is target/r106/bare (its tracks folder holds the nat03 track with the EcosystemFile line removed).

1. Set 1, smooth plants:
   - `./kit display bash journal/2026-12-25-R106-glamis-smooth-plant-light/shoot.sh /home/rycs/repos/openmx-mods/out/mods target/r106/with --foliage original`
   - `./kit display bash journal/2026-12-25-R106-glamis-smooth-plant-light/shoot.sh target/r106/bare target/r106/without --foliage original`
   - `python3 -B journal/2026-12-25-T104-triage-by-hand-list/bushes.py /home/rycs/repos/openmx-mods/out/accuracy/nat03-2026-12-10 /home/rycs/repos/openmx-mods/out/accuracy/nat03-r92-sw target/r106/with target/r106/without SHEET_DIR`
2. Set 2, default cut-out leaves: the same shoot.sh without `--foliage original`, into target/r106/cut-with and target/r106/cut-without, then the same bushes.py call with those two folders.
3. Set 3, trial: the sided-light edit of Grove::light_pictures_as_plants in crates/game-render/src/eco.rs (not committed: its loop over `billboards` also takes `matched` and their `cut_name` copies; rebuild), then shoot.sh with `--foliage original` into target/r106/sided, then bushes.py with target/r106/sided and target/r106/without.
4. Set 4, trial with default cut-out leaves: the same build, shoot.sh with no extra args into target/r106/cut-sided, then bushes.py with target/r106/cut-sided and target/r106/cut-without.

SHEET_DIR is an empty folder for the side-by-side crops.

## Not verified
- The model-to-picture hand-over while riding with the sided light. Only still shots were checked, no motion check.
- The software renderer.
- Phone or other GPUs.
- MX vs. ATV maps with plants other than Glamis.
- A paint-plus-sided-light variant. Only the trial without paint was run.

## Task
- B180: the fix (sided light on the matched pictures, with a check of the hand-over).
