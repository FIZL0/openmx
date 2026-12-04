# T18: the views pass in parts on the iPhone

Result: the maps' own ground is the cost. Left out, the GPU's average time a frame falls
from 9-14 ms to 2.2-2.9 ms. At scale 75 the plants' and joins' steps are lost in the
phone's warming drift (one moving joins' step read 4.8 ms under the next "none" step,
one standing plants' step read higher than "none"). At scale 50, with no drift, each
cost under 0.7 ms. The ground's cost goes with the pixels, not the triangles.

The maps' ground switch also hides the far stand-in, so the 7-11 ms is the two together.

## How it was timed

- Build c52635c6b (this branch, build 6016), iPhone 15 Pro, `world_mxu_free` from its
  spawn at mxu_free07, the Phone preset's rows pinned (`video = custom`, not Auto, so
  nothing moved under the run).
- `views-off.txt` in the app's Documents turns the switches in turn: none, plants,
  maps' ground, joins' ground, each 60 s (30 s in the scale-50 run). The line a second
  says which part is off and each part's draws and triangles a frame.
- Standing: the first cycle (runs 0-3). Moving: gas held, stick weaving every 5 s,
  about 340 s (runs 5-10; a few wrecks; run 10 cut at 38 s). Run 4 is half standing,
  half a 30 s test ride. So moving has one clean step per part, and one "none" (run 8).
- First 3 s of each step left out of the averages.
- Logs: `2026-12-03-phone-parts-scale75.txt`, `2026-12-03-phone-parts-scale50.txt`.

## Scale 75 (the Phone preset)

| run | state  | off           | gpu ms a frame (worst) | plants tris | maps' tris | joins' tris |
|----:|--------|---------------|------------------------|------------:|-----------:|------------:|
| 0   | stand  | none          | 9.22 (13.85)           | 1k          | 190k       | 14k         |
| 1   | stand  | plants        | 12.88 (14.17)          | 0           | 177k       | 15k         |
| 2   | stand  | maps' ground  | **2.48** (2.77)        | 1k          | 0          | 14k         |
| 3   | stand  | joins' ground | 12.10 (15.00)          | 1k          | 189k       | 0           |
| 4   | both   | none          | 12.77 (13.55)          | 1k          | 188k       | 17k         |
| 5   | moving | plants        | 13.67 (16.19)          | 0           | 178k       | 16k         |
| 6   | moving | maps' ground  | **2.93** (13.00)       | 1k          | 0          | 17k         |
| 7   | moving | joins' ground | 8.93 (15.15)           | 0           | 210k       | 0           |
| 8   | moving | none          | 13.72 (15.72)          | 0           | 238k       | 9k          |
| 9   | moving | plants        | 13.73 (16.01)          | 0           | 220k       | 12k         |
| 10  | moving | maps' ground  | **2.23** (5.78)        | 1k          | 0          | 9k          |

Draws a frame: plants 10-20, maps' ground 9-10, joins' ground 4-9.

The phone warmed through the run: "none" went 9.2 → 12.8 → 13.7 ms. So the
plants' and joins' steps can't be told from the drift. The maps' ground step can: it
cut 7-11 ms every time, standing and moving.

## Scale 50 (the same spot, standing)

| off           | gpu ms a frame, two cycles |
|---------------|----------------------------|
| none          | 4.99, 4.76, 4.37           |
| plants        | 4.65, 4.75                 |
| maps' ground  | **1.79, 1.81**             |
| joins' ground | 4.62, 4.34                 |

Same triangles as at 75 (~190k for the maps). The maps' ground cost ~3 ms here
against 7-11 ms at 75. Scale 50 has 0.44 of scale 75's pixels. So the cost is per
pixel: the maps' ground shader, not its triangles.

## Why the plants are cheap here

At mxu_free07 the views draw about 1k plant triangles in 10-20 draws (Reduced model
detail, far plants as pictures). R70's guess that the 1212 plants cost most was wrong
for this spot.

## The cut to make

The maps' ground pixel shader. On `world_mxu_free` each disc map's pixel runs its
splat per pixel (MD35: every splat layer's read), times a modulate page read, on top
of the leaf and page reads. The joins' ground uses the same shader but covers few
pixels. F97 should time the far stand-in apart first, since this switch hid it too.

Plant counts take any model drawn as a plant that frame, so a prop sharing a plant's
model would count as a plant.

Next: add a switch that draws the maps' ground from their baked pages alone (no
per-pixel splat) and time it the same way. If that removes most of the 7-11 ms, make
it the Phone preset's ground beyond a short distance (or everywhere under Reduced
detail). Filed as F97.
