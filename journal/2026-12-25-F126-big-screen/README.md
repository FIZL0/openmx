# F126: the big screen shows the player's own view

Result: done. The big screens in MX vs. ATV's stadiums, and in Untamed's, now show a live picture of the player's own view. It works on the GPU and in the software renderer. Before, the screens were blank white.

## What the original shows
- The player's own view, the whole frame squeezed into 256x128, with no gauges.
- The mesh repeats the picture along its width. SX04's screen shows the view twice, side by side. fs01's shows it once.
- Found from the original's centre-s shot (see R95). T103 checked it on six shots and got the same answer (`journal/2026-12-25-T103-big-screen-camera`).
- No second camera is needed.
- T103 infers from the shots that the original copies the frame after the world and the rider, and before the screens and gauges.

## Which screens get the picture
- Rule, in `crates/game-render/src/big_screen.rs`: a material whose `TextureMap_1` is `RenderTarget` and whose `dependentMaterial_1` file is `JumboTronSetup`.
- Sun flares and shadows also name `RenderTarget`, but with other set-ups. They are not touched.
- On the disc materials this matches 35 MX vs. ATV tracks and 17 Untamed tracks.

## Software renderer
- `world.rs` (`draw_scene`) and `raster.rs` (`Batch::take`).
- Draws everything solid except the screens.
- Shrinks the frame to 256x128. Each texel is the mean of 4x4 reads.
- Draws the screens with that picture.
- Then draws the see-through surfaces. This is the order T103 infers for the original.

## GPU
- `gpu/big_screen.rs` and `gpu/views.rs`.
- After the views are drawn, each one is shrunk into its own 256x128 texture.
- That texture is shown in its view on the next frame.
- Why one frame late: copying in the middle of the frame means splitting the views' render pass. That is costly on phones. A one-frame lag cannot be seen.
- Effects of the lag:
  - The screen is black in the very first frame.
  - The picture shows the small screen again, inside itself. The original's picture is empty there. The spec review named this too. Kept on purpose, and filed as F127 (low): drawing the screen after a mid-frame copy would also put it over dust and glows in front of it.

## Split screen
- Each view gets its own picture on both renderers.

## Still different
- Software renderer: the see-through surfaces, fading plants, dust particles, glows and the display blend are drawn after the screen's picture is taken, so they are not in it.

## Checks
- `tests/big_screen.rs`, 5 tests:
  - the rule;
  - no file is read for the picture;
  - the shrink;
  - software shows the view twice;
  - GPU is black on frame 1, shows the view from frame 2, and each split view shows its own.
- All game-render tests pass with `--features gpu`.
- Shots at 1280x960, set beside the original and checked by eye, GPU and software:
  - SX04 centre-s and centre-n, and fs01 centre-n: the picture is there, the right way up, shown twice on SX04 and once on fs01, and as bright as the original.
  - Untamed's sx_a, fs_a and sx_c, centre-n and centre-s: the picture is on every big screen in view, like the original's.
  - An SX04 ride with the rider in view, both renderers.
- The shots are not committed, because they are game data.

## Problems met on the way
- The first GPU shots had a black patch where the screen is. The cause: `--shot` without `--shot-frame` writes the first frame, whatever `--frames` says. In that frame the big screen is still off. `--shot-frame 10` fixes it.
- The first split-screen test case failed. Its second camera had the screen outside its narrow view, so the test was wrong. The second camera is now turned upside down.

## Reproduce
```
target/release/openmx --mods MODS --track mxvatv_sx04 --headless --no-sound --frames 12 --shot-frame 10 --size 1280x960 --overlay none --graphics original --renderer gpu --shot OUT.png --shot-pose "448,114.99921,448,0,-8,85"
```
Use `--renderer software` for the software renderer.

## Not verified
- Split screen against the original. No original shot of it exists.
- The other stadiums by shot. The same material rule covers them.
- A real phone or a browser (WebGL), for look or frame time.
- Before and after shots of a map with no big screen. The new code runs only when a material is a big screen, so such maps should not change.
- The original's draw order. It is inferred from shots, by T103. It is not read from the original's code.

## Earlier solutions
- The sibling opentennis project has nothing on this.
