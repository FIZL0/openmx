# R71 — what the first frame back's submit is made of

Answer: the ~29 ms is CPU work inside the one `queue.submit` of the frame's commands. It is not the uploads, the staged writes, the depth target, the paint arrays' zero-fill, or a first-submit cost. The part is not named yet. It is work a frame does when it first draws with what was made fresh at resume. It cannot be spread until it is named.

## What I measured

Temporary timing builds of the shell (diff kept in `probe.diff`, never committed) on the iPhone 15 Pro (`ssh omarchy-desktop`, iFizBox `tools/ui-15.sh`). Free ride on MX Unleashed's freeride maps, Home 6 s, back; 4 builds, 2 to 3 give-backs each. All lines are the first frame back (`gpu: slow submit` lines in the phone log).

| Part of the submit | Time on the phone |
|---|---|
| `encoder.finish()` | 0.5-4.2 ms |
| staged writes flushed (an empty `submit([])` first) | 0.04-0.24 ms |
| a tiny copy submitted first | 0.25-1.5 ms |
| the frame's commands (`queue.submit`) | 24-29 ms, once 45 ms, once 61 ms |
| of that, thread CPU time | 23-25 ms (an ordinary frame: 6 ms wall, 0.5 ms CPU) |

What each reading rules out:

- **Uploads / staged texture and vertex writes:** the flush is 0.04-0.24 ms. Frames with 0 models uploaded still took 28, 45 and 61 ms.
- **Draw count:** 51 draws took 28-61 ms; 111 draws took 28 ms; the draws the menu rests on are cheap.
- **A fixed first-submit cost (queue waking):** a tiny copy submitted just before is cheap.
- **The 18 ground pieces built again:** `0 ground parts written` in every slow frame. Their vertices go in at the "back in front" step, and flush in well under 2 ms.
- **The depth target made again:** a throwaway depth-only pass after the give-back took 0.2-2.0 ms.
- **The paint page arrays made again** (one array, 128x128 x 1153 layers x 8 mips): clearing the whole array in a submit of its own took 0.24 ms, and the frame's commands still took 24-28 ms.
- **Waiting on the GPU:** the time is CPU, not blocked.

## What is left

The CPU work is in `queue.submit` itself (wgpu's replay of the frame, or Metal, or the driver) the first time the frame draws with resources made again at resume. The candidates are the ground's bind group (rebuilt with the paint arrays), the sun's and the ground's shadow targets, the stand-in's pages, the pictures' target, and the pipelines' first use after the background. The log's own line cannot tell them apart; they need one probe at a time.

## How to spread it (once named)

- A submit cannot be cut up from outside. The one way to spread work is to first use each fresh resource in a small submit of its own, one per frame, while the front end still draws the 30 fps rest picture (the menu rate at rest), before the ride's first frame goes back. The total stays ~25 ms; no frame has more than a few.
- That needs the part named first. Otherwise the small submits touch the wrong things (as the paint array's clear did).

## Next

`Next:` filed as a follow-up: bisect by resource, with a probe frame per resource at resume, then spread the part that holds the cost.

## Not verified

- Which resource holds the cost: not found.
- Metal's side (a GPU capture on the phone): not available here (no Xcode on this machine).
- Timing of the other texture and buffer writes in the first frame back was not split by size.

## Phone put back

- The phone has the v0.21.0 release app again (downloaded from the release), and the iFizBox lock is given back.

## Review fixes

- `probe.diff` holds only the last build's probes (thread CPU time and the depth-only pass). The earlier ones (an empty `submit([])`, a tiny copy first, clearing the paint array) were one-off edits, described in the table but not saved.
- The brief's 8-model line is the first run here: `finish 4.19, staged writes flushed 0.04, commands submitted 28.10 ms, 111 draws, 8 models uploaded`. The 0-model frames cost the same, so uploads are not the cost.
- The depth probe times one pass on a target already made in that frame. It rules out the target's use (0.2-2 ms), not its creation. Creation is cheap in wgpu but was not timed alone.
- The 45 ms and 61 ms frames were after a 1 s and a longer give-back (51 draws, 0 models); not explained.
- Outcome: partial. The cost is located (CPU in the frame's `queue.submit`), not named. Filed R72 for that.
