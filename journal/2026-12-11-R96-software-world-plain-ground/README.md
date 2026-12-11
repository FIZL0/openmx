# R96: why software draws a world's disc map as plain ground

## Answer

Not on purpose: the software world path was never given MD35's sharp splat.

- A world's disc map has two paints: its baked pages (128 px a page, about 4.5 ft a pixel, MD15) and a `SharpSplat` (its splat passes plus `modulate` pages, MD35).
- The GPU runs the splat passes per pixel and multiplies by `modulate` (`crates/game-render/src/gpu/paint.rs`, `terrain.rs` `SharpSplat`).
- Software (`crates/openmx/src/world_dress.rs` `draw_ground`, near line 627) calls `ground::draw_world(.., &|x, z| p.paint(x, z))`. `WorldPaint::paint` reads only the baked pages and the neighbours' blend; `PaintTile::sharp` is never read on this path.
- Layers that repeat every 25 ft cannot live in 4.5 ft pixels (the MD15 / MD35 comment in `terrain.rs`), so the software frame shows near-plain ground.
- free09 alone in software uses `Ground::draw` with `splat.paint_at` per pixel (`crates/openmx/src/ground.rs` near line 378), so it keeps its blotches.

## Done

- Read the code paths above. Did not re-shoot: the T52 pictures and `compare-after.txt` already show the gap, and the code explains it.
- Filed B156: give the software world paint the sharp splat per pixel. Its check is the one in the brief (compare.sh, r well above 0.1).

## Not verified

- I did not run research/t52/shoot.sh and compare.sh. They need a Wayland display and a release build; the cause is read from code, not measured. B156's check does that after the fix.
