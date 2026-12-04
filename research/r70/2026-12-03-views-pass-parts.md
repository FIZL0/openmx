# R70: what the views' GPU pass spends on the iPhone (partial)

Result: partial. No phone log with each part's ms yet. Timing a part needs a switch or a
pass split in `gpu.rs`, which is product code; a research task may not commit it.
The follow-up is filed (see the end).

## What F96 left

- Phone preset, `world_mxu_free`, spot mxu_free07: gpu 6.7-10.4 ms a frame, worst 12-13.6 ms.
- Sun maps: 0.23-0.37 ms of that. So 9-10 ms is the views pass and the frame pass.
  (research/f96/2026-12-03-phone-world-log.txt)
- The frame also waits 10.7-11.5 ms a frame, which is the GPU holding the drawable.

## What the views pass draws, in order (per view, `draw_views`)

1. Sky: one full-screen triangle.
2. Ground: the chunks the view sees, one draw per piece and per paint page
   (`gv.parts` x `part.runs`). The world has 5 tiles and 48 joins; mxu_free07 alone is
   400 chunks, joins add 2-15 each (log lines 140-146). Joins are drawn in the same loop
   as the tiles, so "the joins' ground" and "the paint pages" are the same draws, split
   only by which piece and which page.
3. Models: opaque, then translucent writing depth, then translucent not writing depth.
   The 1212 plants of mxu_free07 are batches of this loop (log line 112), as are the
   235 props.
4. Ghost copies, particles, glows.

At scale 75 the views draw into a low texture, then one pass stretches it.

## Why nothing can be said yet

- Metal writes timestamps only at pass boundaries (P346), so one pass cannot be cut into
  parts by a timestamp between draws.
- Two ways to time a part: (a) skip it behind a debug switch and read the drop in the
  gpu ms a second; (b) end the pass and start another with a Load for that part
  (costs a tile flush, so it overstates). Pick (a): it does not move the other parts.
- Nothing in the F96 log says how many draws or triangles each part makes. The
  `drawn.draws` and `drawn.triangles` counters exist but are not split by part.

## Guess to test (not measured)

- Plants: most draws and overdraw (alpha-tested foliage, 1212 copies). Likeliest cost.
- Ground paint pages: many chunks, but few triangles per draw at low detail.
- Joins: coarse (2-3 chunks each), cheap unless many show at once.
- Standing in one spot raised gpu to 12.8 ms: points at overdraw (plants or translucent
  ground) rather than draw count, since the draw count there does not change.

## Queued

One follow-up (T) adds the switches and the per-part counters and a phone run; it names
`gpu.rs` and `gpu/timer.rs`. Run it on the iPhone with the route in the memory note
(ssh omarchy-desktop, `ui-15.sh`, `ios fsync pull`).

Next: switch off plants, then the ground's paint pages, then the joins, one at a time, in
a 60 s ride on world_mxu_free at Phone, and read gpu ms a frame for each.
