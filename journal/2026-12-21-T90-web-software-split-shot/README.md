# T90: web software split screen: the seam blend matches WebGL2

Result: PASS. No code changed.

## Answer

- The check B165 skipped now runs: the web software split-screen shot against WebGL2.
- The seam pixels match the GPU's on the web.
- Side by side and stacked both pass.
- Three players pass too.

## Task

- Check: a web/wasm software split-screen shot. Its seam pixels should match WebGL2's.
- Shot: `web-shot.sh` (in this folder).
  - Runs `crates/openmx/tests/web/world.mjs` in headless chromium.
  - Uses the module from `tools/web.sh --check` (`target/web/pkg`).
  - Track: Glamis (`mxvatv_nat03` from openmx-mods `out/mods`).
  - Pose: B165's.
  - Run after `tools/web.sh --check`:
  - `./kit display bash journal/2026-12-21-T90-web-software-split-shot/web-shot.sh OUT.png software target/web/pkg [--split h | --players 3]`
  - Default is 2 players side by side. `--split h` stacks them.
  - Also `--graphics original --plants original --foliage original --overlay none`.
  - Renderer: `?software` or `?webgl2`.
  - Waits 20 s after the first frame.
- `MODS` and `ISO` env vars override the defaults:
  - `MODS`: `~/repos/openmx-mods/out/mods`.
  - `ISO`: the disc at the worktree root.
- Each run leaves a chromium profile in `/tmp/openmx-t90-*`.
- Measured with B165's `seam.py`. Stacked shots turned with `magick -rotate 90`.

## Findings

Size 640x448. Mean |software - WebGL2| per column, RGB summed.

Side by side.

- Columns 316-319: 2.63, 2.58, 2.73, 2.49.
- Seam, column 320: 15.57.
- Columns 321-324: 24.29, 22.83, 24.14, 24.70.
- The seam sits between its neighbours. No spike.
- Raw red values per column (mean over the column), columns 317-322:
  - Software: 63, 63, 63, 73, 83, 82.
  - WebGL2: 62, 62, 62, 71, 82, 83.
  - Column 320 is the half-blend on both (73 vs 71).
  - Same within two levels. This is the evidence.
  - The mean-difference numbers on the right view are dominated by other renderer differences.
- Same pattern as B165's native shots.
- The right view's high numbers are other renderer differences (sun, shadows). WebGL2 shows the rider's shadow. Software shows less.

Stacked. After the 90 degree turn, seam.py's column 223 is row 224.

- Rows 219-222: 4.85, 4.33, 5.67, 6.33.
- Row 223, last row of the top view: unblended.
- Seam, row 224: 4.47. This is the half-blend row.
- Rows below: 1.30-1.39.
- Raw red values list covers rows 221-226.
  - Row 223 (last row of the top view) is 37 on software and 38 on WebGL2. Unblended on both.
  - Row 224 is 83 on both.
  - Software: 38, 38, 37, 83, 129, 129.
  - WebGL2: 38, 38, 38, 83, 129, 129.
  - Same within one level.

Before the fix there would be a spike. B165 measured 50.09 at the seam on main, natively.

### Three players (quarters, spare black view bottom-right)

`--players 3`, 640x448.

- Spare view's left column (x 320, rows 224-447, column mean, red): software 36, WebGL2 35.
  - Its left neighbour column (x 319): 72 and 70. Half, on both.
- Spare view's top row (row 224, x 320-639, row mean, red): software 33, WebGL2 30.
  - Row above (223): 66 and 61. Half, on both.
- Spare view's inside: black (0) on both.

## What failed first

- At a 640x480 page, the stacked seam looked one row early. Rows 239 and 240 were about 48 apart.
  - Cause: the web software frame is held to 640x448 pixels (`PIXELS` in `crates/openmx/src/web_host.rs`, `frame_of`).
  - So a 640x480 page draws 618x463. The browser stretches that to the canvas (bilinear). The seam lands between screen rows.
  - Not a blend bug.
  - Native software and native GPU at 640x480 stacked match exactly at rows 237-242 (red 36, 36, 36, 64, 92, 92 on both).
  - Side by side at 640x480 lined up. Seam 15, between 4.4 and 22.
- A typo in `web-shot.sh` (no space before `OPENMX_SHOT_SECONDS`) gave chromium no size. It came up 780x437. Fixed.
- Note, not a bug, no task filed: on any page larger than 640x448 the web software picture is stretched. The seam is soft there, like every other edge. The GPU draws at full size.

## Files

- `web-shot.sh`: the web shot. Usage is in its header (`SIZE=w,h`, `SECONDS_WAIT`).

## Not verified

- Four players (quarters) on the web. Not shot, only three.
  - B165's unit test covers the layout logic.
  - That code is shared: `web.rs` includes `main.rs`, so `ride.rs` is the same path.
- A web run of the old code (before B165), to see this check go red there.
  - Not run: it needs a second web build of main before `c67463ff6`.
  - B165's native before-shot showed the spike (50.09).
- Real browsers other than headless chromium. Phones not tried.
  - The software path is only the fallback where neither WebGPU nor WebGL2 exists.
- Shots are not kept in the repo (about 300 KB each). The numbers above are the record.
