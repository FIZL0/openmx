# F99 — the paint arrays made again at resume are first drawn 64 layers a frame

The first frame back's ~23 ms submit is gone on the iPhone 15 Pro. No `gpu: slow submit` line shows after two give-backs.

## Cause

- R72 found the cost.
- The first draw through the ground's paint page array, made again at resume, costs about 0.02 ms of CPU a layer in `queue.submit`.
- The array is 128x128, 1153 layers, 8 mips. The cost is paid once per layer.

## Change

File: `crates/game-render/src/gpu.rs`

- `take_back_ground_paint` gives the ground's bind group a view of only the first 64 layers (`WARM_LAYERS`) of each array it made again.
- After each frame that drew the ground, the view grows by 64 layers and the bind group is made again.
- This repeats until the array is used whole. Then the view is the full array.
- The budget is 64 layers a frame across all arrays. The first array goes first.
- A map whose layers reach past the view keeps its leaves on its far pages. It is still shown to the paint stream.
- Its leaves are rewritten when the view reaches it.
- `set_anisotropy` keeps the short view while warming.
- `give_back_ground` stops a warm.

## Decisions

- The ground's own draws go through the short view. The brief proposed a separate one-triangle warm draw instead.
- A separate draw would not stop the real draw from paying the rest at once. It also needs an extra pipeline.
- The warm starts at the first frame back. It does not start while the front end draws before the ride. The ride is paused and draws the ground from the first frame back.
- Frames that draw no ground do not grow the view, because they use no layers.
- So the warm runs while the front end draws: the ride comes back paused, and the pause menu sits over a ride picture that draws the ground (the log's first second back has "maps' ground 5 draws"). It is done before the player can ride again.
- Each frame's view is layers 0 to N, not only the next 64. That is the shape R72's build 6 measured (each step paid only the layers not used before). Views of a middle range were never measured. The phone run agrees: no submit over 5 ms in the warm frames.

## Failed try

- First I grew the view before the frame's submit.
- The leaves rewrite (a queue write) then went ahead of that frame's draws. A map was read past the frame's view.
- The test caught it: map 1 was drawn on its own pages a frame early.
- Fixed by stepping the view after the submit.

## Test

File: `crates/game-render/tests/paint_warm.rs`

- Three maps of 48 layers each, in one 145-layer array.
- The view goes 64, then 128, then whole after two frames.
- Map 1 (layers 48–96) is on far pages the first frame back, and on its own the next frame.
- Map 2 behaves the same way.
- Output is byte-equal to before.
- `cargo test -p game-render` is all green.
- `openmx` `ground_give_back` and `world_texture` are green.

## Phone check

- Device: iPhone 15 Pro, driven over ssh to omarchy-desktop with iFizBox `ui-15.sh`.
- Build: 6aa1e47af, installed with `tools/ios-ipa.sh`.
- Ride: free ride on "MX Unleashed: the freeride maps". The array was 128x128 x 1441 layers this run.
- Went Home for 6 s and back, twice.
- No `gpu: slow submit` line (printed over 5 ms) after either give-back.
- The only one in the log is 5.29 ms at tick 1507. That is mid-ride, before any give-back.
- Before F99 (R71/R72/B62): 23–29 ms.
- Worst frame in the second after each give-back:
  - 27.39 ms (wait 17.52, upload 4.20).
  - 30.82 ms (wait 21.83, upload 4.51).
- "wait" is the wait for the drawable. "upload" is B62's model upload budget.
- Submit averaged about 1.1 ms in those seconds.
- 1441 layers at 64 a frame is about 23 frames, or about 0.4 s at 60 fps.
- Phone put back: v0.22.0 release ipa installed again. iFizBox lock given back.

## Not verified

- Per-frame submit time of each warm frame was not logged. The shell only prints submits over 5 ms. The check is that none went over 5 ms, so none went over the brief's 8 ms.
- The worst frames' "wait" of 17–22 ms right after resume was not looked into. It is the wait for the drawable, not the submit. Not compared with earlier logs.
- Whether the cost is wgpu's or Metal's is still not told apart.
- During the ~0.4 s warm, a map past the warmed layers draws its far pages a little longer than before. Not looked at on the phone, because the pause menu is up after resume.
- The phone run did not exercise a map waiting on the warm: "0 maps written again" at each take-back, and the three maps were shown at ticks 2389, 2419 and 2444, over 30 ticks after the take-back at tick 2355, when the ~23-frame warm had ended. The waiting path is proved only by the headless test.
- Web/GL: views of part of an array are not used there in practice. The give-back is iOS only. Not run.

Next: none needed; if a world's arrays grow, WARM_LAYERS can be tuned from a phone log.
