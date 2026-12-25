# F127: the big screen's picture on the GPU leaves the screen itself out

Result: the picture inside the big screen's own tiny screen is blanked to dark grey (48 of 255) on the GPU, at no extra pass. The one-frame lag stays on purpose.

## What was wrong
- F126's GPU picture showed the small screen again, inside itself.
- The original's picture is empty there.

## How it works now
- The views' alpha channel was unused. Now it carries the blank-out.
- Unblended materials write alpha 1 there. Before, they wrote the texture's own alpha, often a gloss mask.
- Only an unblended big screen's material writes alpha 0. A blended one never gets alpha 0, so it can never vanish from the view.
- The pass that shrinks a view into the picture mixes each read towards grey 48 by its alpha. It is not a plain multiply. So the screen comes out dark grey in the picture.
- Why grey, not black: black was fine on fs01 but made black holes on sx01. The original's empty screens measure about 29 of 255 on fs01 and 90 on sx01. 48 is between them.
- Things in front of the screen stay in the picture.
- No new pass, texture or draw. One small branch in the models' shader.
- Files:
  - `crates/game-render/src/gpu/materials.rs`
  - `crates/game-render/src/gpu/wgsl.rs`
  - `crates/game-render/src/gpu/big_screen.rs`
  - `crates/game-render/src/big_screen.rs` (comment only)
  - `crates/game-render/tests/big_screen.rs`

## Why the lag stays
- Removing it needs a copy in the middle of the frame.
- That splits the views' render pass. Colour and depth are stored and loaded again. That is dear on phones.
- The task said to do it only if cheap. The split is dear on phones, so it was left out.
- A one-frame lag cannot be seen.
- The very first frame's screen is still black.
- Not measured. The cost of the split was reasoned, not timed.

## Still different
- Original and software: the inner screen shows what is behind the screen. It is dark on fs01 and grey on sx01 (see T103).
- GPU now: the inner screen is plain dark grey, 48 of 255.
- The grey is a little light on fs01 and a little dark on sx01.
- Something blended (dust, a glow) in front of the inner screen shows only faintly in the picture. Up to a quarter of the old inner picture shows through there.

## Checks
- New test `the_gpus_picture_leaves_out_the_screen_itself`:
  - the inner screen is dark grey (48) in both halves after 4 frames;
  - a post in front, unblended with texture alpha 0, is still in the picture.
  - It fails with the blanking removed.
  - It fails with the alpha 1 of unblended materials removed.
  - Both removed-code checks were run on the first (black) version.
- All game-render tests were run again after the change, with `--features gpu`. They pass.
- Shots at 1280x960, `--shot-frame 10`, centre-n, set beside the original:
  - mxvatv_fs01 GPU before and after, software, and the original: the inner screen is empty and dark, like the original and the software renderer.
  - Between before and after, only a 37x9 pixel box changed. That is the inner screen. The box still holds after the grey change.
  - mxvatv_sx04 GPU after: looks right by eye.
  - mxvatv_sx01 centre-s, GPU, software and original: looked at by eye, right.
  - untamed_fs_a centre-n, GPU and original: looked at by eye, right.
- The shots are not committed, because they are game data.
- Reproduce as F126, with `--track mxvatv_fs01` and `--shot-pose "448,115.0,448,0,-8,85"`.

## Problems met on the way
- A write outside the worktree was refused by the git fence.
- Scratch files in the session's temp folder are throwaway: two edit scripts, two file backups, and a copy of the old build.

## Not verified
- Frame time on a phone or the T490. Nothing was timed.
- A browser (WebGL) look.
- Other Untamed tracks were not shot.

## Earlier solutions
- None looked for in opentennis, beyond F126's note that it has nothing on this.
