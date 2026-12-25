# T103: which camera feeds the big screen (MX vs. ATV stadiums)

Result: found. The screen shows the player's own camera: the same view as the main picture, shrunk to 256x128. It is not a fixed camera or a movie.

## What changed from R95
- R95 said only one original shot exists. That was wrong.
- `openmx-mods` `out/accuracy/sx04` has 11 poses from 2026-10-22. `sx04-2026-12-11` has the same 11.
- The screen is readable in six of them: `centre-s`, `centre-n`, `ridge`, `lm-crowd01_sx04`, `start`, `live`.
- No new shot was needed. The emulator was not started.

## Check 1: match.py
- Straightens the screen in each of the six shots.
- Cuts it into a left half and a right half.
- Correlates each half's brightness with the full frame of all six shots.
- All 12 halves match their own shot's frame best.
- Own frame / best other frame:
  - centre-s: 0.863 / 0.775 and 0.904 / 0.814
  - centre-n: 0.930 / 0.707 and 0.927 / 0.703
  - ridge: 0.723 / 0.443 and 0.688 / 0.453
  - lm-crowd01_sx04: 0.867 / 0.765 and 0.765 / 0.705
  - start: 0.832 / 0.786 and 0.887 / 0.851
  - live: 0.821 / 0.734 and 0.831 / 0.727
- Screen corners were read by eye.
- Run: `uv run --no-project --with pillow --with numpy python match.py SHOTS_DIR OUT.png`
- Picture: `sx04-screen-halves-and-frame.jpg` (rows in the pose order above: left half, right half, full frame).

## Check 2: screen_uv.rs
- Prints the texture coordinates of the `screen` triangles.
- SX04 `alt-01_stadium01.psg`: the screen runs u 0 to 2, v 0 to 1. The picture is drawn twice, side by side.
- The other end's screen is split over `stadium07` and `stadium08`. Seen from the front, u runs 0 to 1 and on to 1.633 in stadium07, and 0.633 to 1 in stadium08. So it is also drawn twice.
- That is why it looked like a wide, distant view in R95.
- The left and right halves correlate 0.81 to 0.99 with each other.
- Build needs the ps2-float crate. From the repo root, with OUT as an empty folder of your choice:
  - `rustc -O --edition 2021 --crate-type rlib --crate-name ps2_float -o OUT/libps2_float.rlib crates/ps2-float/src/lib.rs`
  - `rustc -O --edition 2021 -A warnings --extern ps2_float=OUT/libps2_float.rlib -o OUT/screen_uv journal/2026-12-25-T103-big-screen-camera/screen_uv.rs`

## Check 3: other stadiums, by eye
- `fs01` `centre-n` and `start`, and `sx01` `centre-s`: each shows its own shot's view.
- All three use the same `tex\JumboTronSetup`.
- The `fs01` screen shows the picture once. In `start`, the player's own rider is on it.
- Picture: `fs01-and-sx01-screens.jpg` (top to bottom: fs01 centre-n, fs01 start, sx01 centre-s).

## When the copy is taken
- The speed gauge is not on the screen.
- The screen inside the picture is an empty frame (dark on fs01, grey on sx01).
- Stands, dirt, props and rider are all there.
- So the frame is copied in the same frame, after the world and rider, and before the screen's picture and the gauges. A copy of the finished previous frame would show a screen within the screen.
- This is inferred from the still shots and from the recipe: `JumboTronSetup` is the screen material's `dependentMaterial_1`, with `filterSourceLocation = FrameBuffer`. It is not read from the game's code.

## For F126
- No second camera or second world draw is needed.
- Copy the frame before drawing the `screen` materials.
- Shrink it to 256x128.
- Repeat it in u.
- Draw it at the material's `128,128,128`.

## Not verified
- The draw order in the game's code or a GS dump. The order above is inferred.
- Two-player split screen: which half feeds the screen. There is no such shot.
- Other stadium maps with this material, beyond sx04, fs01 and sx01. The same recipe should apply, but they were not checked one by one.
