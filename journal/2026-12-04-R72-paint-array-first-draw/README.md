# R72 — the first frame back's ~23 ms is the ground's first draw with the fresh paint page array

Answer: the part is the ground's **paint page array** (128x128, 1153 layers, 8 mips), made again at resume. The first draw that binds it costs ~23 ms of thread CPU inside `queue.submit`. The cost grows with the layers the first draw's view covers, so it can be spread.

## What I measured

Temporary timing builds on the iPhone 15 Pro (`probe.diff`, never committed; v0.22.0 at 2bb870672). Free ride on MX Unleashed's freeride maps, Home 6 s, back. Each build, one give-back. The numbers are the first frame back unless noted; the next frame is the second run in `r72-lines.txt`. Times are thread CPU time (`clock_gettime` 16), as R71.

Build 1: forced a submit per stage (sun maps, ground meshes, views, picture and overlay):

| Stage's submit | CPU |
|---|---|
| before the ground meshes (sun maps) | 0.1 ms |
| before the views | 0.02 ms |
| before the picture and overlay (the views pass) | 23.1 ms |
| the last (picture and overlay) | 0.1 ms |

Build 2: before the real frame, the views pass drawn again as one probe per part, each in its own submit:

| Part | CPU |
|---|---|
| sky | 0.29 ms |
| **ground** | **22.9 ms** |
| opaque models | 0.22 ms |
| blended models | 0.06 ms |
| ghosts | 0.14 ms |
| particles and glows | 0.19 ms |
| ground again | 0.18 ms |

Build 3: inside the ground: pipeline set 0.5 ms; plus the ground bind group 0.3 ms; plus the meshes bind group 0.15 ms; **plus draws 22.1 ms**. Then draws again 0.35 ms.

Build 4: the draws split. One draw alone: 25.9 ms. Then the stand-in's draws, the pieces' draws, all draws: 0.2, 0.5, 0.15 ms. So it is the first ground draw, not a part, a page, or a pipeline.

Build 5: the ground's bind group with the paint array swapped for a one-layer array (`1 layer`): first draw 0.37 ms. With the real array: 23.4 ms. The array is the cost.

Build 6: one draw each through a view of the first N layers of the real array, in this order:

| View | CPU |
|---|---|
| 1 layer | 0.45 ms |
| 64 layers | 1.9 ms |
| 576 layers | 11.9 ms |
| 1000 layers | 7.9 ms |
| whole array (1153) | 2.0 ms |
| total | ~24 ms |

It is about 0.02 ms a layer (8 mips each), paid once, the first time a draw uses that layer range. After that every frame is ~0.1 ms.

## What this rules out

- Pipelines, bind groups, the vertex pages, the stand-in, the models, the sky, the sun maps: all under 1 ms.
- A fixed first-draw cost: a view of one layer costs 0.45 ms.

## What it probably is

Per layer and mip work the first time the texture is used in a submit (wgpu's lazy zero-fill of unwritten parts, or its first-use tracking; I did not look inside wgpu or Metal). R71's clear of the whole array in its own submit took 0.24 ms and did not remove the cost, so it is not that clear. Not told apart.

## How to spread it

- At resume, after the paint arrays are made again and while the front end still draws the rest picture, first use the array 64 layers a frame (~2 ms each, ~18 frames) with a one-triangle ground draw through a bind group whose array view is layers 0 to N, N growing by 64 a frame (the shape tested in build 6; views of a middle range were not tried). Or with fewer, bigger steps if 4 ms a frame is fine.
- The resources the brief listed: ground bind group 0.3 ms, sun maps (the shadow targets) 0.1 ms, stand-in pages and pipelines 0.2-0.5 ms but only after the array had paid, picture target (the "picture and overlay" pass) 0.1 ms. The array's cost hid them in the first frame; with it swapped out (build 5) the first draw was 0.37 ms in all, so none of them holds a cost over ~0.4 ms.
- Builds 1-5's lines are copied into `r72-lines.txt` from the logs as pulled (the log is overwritten at each launch).
- The probe in `probe.diff` does the same through the real draws with the layers' view; it needs a lighter draw (one triangle).
- Filed as a follow-up (below).

## Not verified

- Whether the cost is wgpu's or Metal's: not told apart (no Xcode, no GPU capture here).
- That a first use over layers [0..N) leaves later ranges [N..2N) at their own cost, with views that do not start at layer 0: the test views all start at 0 and grow, so each step's cost is the layers not used before. Views of a middle range were not tried.
- That the spread works as a feature: not built (research task).
- Runs: one give-back per build; build 6's 576/1000 split (11.9 then 7.9 ms for 512 then 424 more layers) is noisy.

## Phone put back

- v0.22.0 release app installed again (from the release), iFizBox lock given back.

Next: spread the array's first use over frames at resume (filed as F99, after R72).
