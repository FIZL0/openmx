# B165: software renderer, split screen: the display blend now runs across the seams, as the GPU's does

Result: PASS on this branch. The seam pixels now match the GPU. On main the side-by-side check fails at the seam.

## Answer

- B162 laid the original's display blend on each split view alone, with its edges clamped.
- The GPU blends the whole picture at once.
- So the pixels at each seam between views differed from the GPU's.
- Fix: the blend now reads the neighbour pixels from the whole frame, view by view.

## Task

- Check: a two-player shot with `--renderer software` against one with `--renderer gpu`. The seam pixels should match.
- Shots: Glamis (nat03), 640x480, `--plants original --foliage original`.
- Layouts:
  - Side by side (`--players 2`). Seam at column 320.
  - Stacked (`--players 2 --split h`). Seam at row 240.
- Scripts: `sw-orig.sh` and `gpu-orig.sh` here. Run under `./kit display` from the worktree.
- Measure: `seam.py` prints the mean |sw - gpu| per column, red, green and blue summed, for columns round the seam.
- Stacked shots were turned 90 degrees with `magick -rotate 90`. So row 240 becomes column 239.

## Findings

Side by side, before (main, c35d8d4c3). This is the check failing.

- Columns 316-319: 2.51, 2.46, 2.59, 2.35.
- Seam, column 320: 50.09.
- Columns 321-324: 8.75, 8.61, 8.40, 8.91.

Side by side, after (this branch).

- Seam, column 320: 5.48.
- Every other column is unchanged.
- 5.48 sits between its neighbours. That is expected. A seam pixel is half its own view and half its left neighbour's.

Stacked, after (this branch). There is no before shot for this layout.

- Rows 236-239: 2.13, 2.27, 2.52, 2.79.
- Seam, row 240: 2.11.
- Rows 241-244: 1.38-1.44.

Three players (quarters, spare black view bottom-right), after the spec review's point that the spare view got no blend:

- The GPU blends over the spare view too. Its inside is black on both (0.00 apart).
- Its left column (x 320, rows 240-479): 15.06, against 22-24 for the view to its left. Half of it, as expected.
- Its top row (row 240, x 320-639): 3.13, against about 6.8 for the view above.
- Before this second fix the spare view was left pure black, unblended (not shot).

The right view's baseline of about 8.7 is other differences between the two renderers (sun, shadows). It is not the seam.

## Fix

- `crates/game-render/src/display_blend.rs`: new `lay_over(view, offset, whole, at)`.
  - It blends one view.
  - It reads the neighbour pixels up and left from `whole`. That is the frame's picture before the blend, so far.
  - `lay` now calls it.
- `crates/openmx/src/main/ride.rs`: keeps a pre-blend copy of the split frame (`views_drawn`).
  - Each view is put in the copy before it is blended.
  - A spare view (more room than players) is blended too: black, reading the views across its seams.
  - Views are drawn left to right, then down. The blend reads only up and left. So the neighbours are already in the copy.
- Unit test: `display_blend::tests::views_laid_one_by_one_match_the_whole_frame_laid_at_once`.
  - Covers quarters.
  - Checks that the view-by-view result matches the whole frame laid at once, exactly.
  - Passes.

## Files

- `sw-orig.sh`: software renderer shot, original flags. Copy of B162's.
- `gpu-orig.sh`: GPU shot, original flags. Copy of B162's.
- `seam.py`: prints the per-column difference round the seam.
  - Usage: `python3 -I seam.py SW.png GPU.png [SEAM]`

## Not verified

- Quarters and eighths in-game shots. Covered by the unit test only.
- A before shot for the stacked layout.
- The web/wasm software path.
- The cost of the extra frame copy. It is one full-frame colour buffer per split frame. Not measured.
