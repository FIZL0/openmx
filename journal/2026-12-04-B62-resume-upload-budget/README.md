# B62 — the first frame back from the background held to the upload budget

The first frame back from the background no longer spends ~24 ms uploading. Uploads now stop between textures, the actors are budgeted too, and the slow textures are made off the frame.

## Cause

P342's budget (`LAZY_UPLOADS_A_FRAME`, 4 ms) let one frame overrun it in three ways (`crates/game-render/src/gpu.rs`, the resolve step in `render`):

- It was only checked between models. One model with many textures uploaded all of them past the budget.
- The actors (rider, bike, other riders) had no budget at all.
- A texture that keeps its coverage (leaves, billboards) has its levels made on the drawing thread. MD28 timed one at 17 ms. At load these are made on another thread (`mips_wanted`/`put_mips`), but after a give-back they were made in the frame.

## Fix

- `Renderer::model_within` uploads a model's textures one at a time. It checks the budget before each texture and before the model itself. A model that does not fit waits for a later frame.
- The actors are resolved first, then props, then plants, all under the budget.
- The first upload of a frame always goes, so every frame brings something back.
- Under a budget, a slow texture's levels are made on a `mips` thread (`MipsOff`). Slow means it keeps its coverage, or is over 256×256 texels (`MIPS_IN_THE_FRAME`). The model waits until they are made. Small plain textures are still made in the frame, so a small give-back is all back on the next frame (P298a's test). Off-budget (a ride's first frame) nothing changes. In a browser (no threads) they are made in the frame as before.
- Give-back, a new ride and a texture reload drop the thread and what it made.
- The phone's line a second now says `N models uploaded in the draw (at most X ms a frame)`. This is the frame that spent longest uploading (`crates/openmx/src/main/ride.rs`).

## How it was proved

New tests in `crates/game-render/tests/upload_budget.rs`.

Before the fix (main's code), all three failed:

- `a_budgeted_upload_stops_between_one_models_textures`: `400 of 400 textures in 123.2 ms`.
- `a_budgeted_upload_stops_between_actors`: `400 of 400 actors' models in 123.8 ms`.
- `a_texture_keeping_its_coverage_is_made_off_the_frame`: `6 of 6 textures in 1.92 s`.

After the fix, all three passed:

- `7 of 400 textures in 4.58 ms`, all back in 45 frames.
- `6 of 400 actors' models in 4.24 ms`, all back in 37 frames.
- `0 of 6 textures in 2.40 ms`. Once the thread made them, the picture is the same as before the give-back.

`give_back.rs` still passes (400 models back over 31 frames).

On the phone (iPhone 15 Pro, `ssh omarchy-desktop`, iFizBox `tools/ui-15.sh`): free ride on MX Unleashed's freeride maps, Home for 6 s, then back.

- Before (P397's log, same ride): `worst 56.26 ms (upload 23.77, submit 19.11)`, `21 models uploaded in the draw`.
- First build (f614cdeae, only coverage-keeping textures off the frame): `worst 54.44 ms (submit 29.41, wait 12.09)`. That line names only two stages, so it only showed upload under 12 ms. So the line a second got the "at most" figure.
- Second build (288e7f635): `21 models uploaded in the draw (at most 6.01 ms a frame)`. Still over ~5 ms: the last plain texture begun under the budget was a big one, made in the frame.
- Third build (84cb44ff3, big plain textures off the frame too): `worst 42.27 ms (submit 28.89, upload 4.78)`, `21 models uploaded in the draw (at most 4.92 ms a frame)`. The second after it is a clean 60 fps. The paused picture back showed the rider, trees and buildings.
- The phone was put back on the v0.21.0 release app it had before, and the iFizBox lock given back.

## Tried and dropped

- Making every texture's levels on the thread. Then the first frame after a small give-back draws nothing, and `give_back.rs` failed (P298a wants the same picture on the next frame). Hence the 256×256 line.

## Finding

- The first frame back's submit is now the cost: ~29 ms, with 8 models and 111 draws (`gpu: slow submit`). It was 19 ms in P397's log. That is outside B62's upload budget. Filed as a follow-up.

## Review

- Fixed: asking the thread copies the texture, and that could happen after the budget was spent. Now a texture not yet asked for is not asked for once the budget is spent.
- Fixed: levels made for a model no longer drawn stayed held until the next give-back. They are now let go, with the thread, once the budget lifts.
- Kept: the "at most X ms a frame" text in `ride.rs`. It is outside the brief's file, but it is how the phone check reads the number.
- Kept: the actors are under the budget. They go first, and the first upload of a frame always goes, so the rider comes back at once.
- Answered: the browser has no thread, but it never gives models back (only iOS and Android do), so it never runs under a budget.

## Not verified

- The tests check the budget by counts (the first frame back leaves some for later). Their time limit is loose (10× the budget) so they hold under a loaded gate. The phone run is the timing check.
- The last tweaks after the third phone run (no thread request once the budget is spent; levels let go when the budget lifts) were not run on the phone again. They only take work out of the frame.

- The web build (wasm32) was not compiled. This machine has no wasm32 target. The new code compiles the thread path there but never runs it (`cfg!(target_arch = "wasm32")` returns first).
