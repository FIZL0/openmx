# B87a: supercross stands after B87 (three reports)

After B87, the port's supercross stands still looked wrong next to the original. Three things were reported. None is a bug. No code fix was made. A test was added for the memory report.

Context: `journal/2026-12-05-B87-supercross-crowd/`.

## Summary

- Green box: a free ride mode mismatch, not a crowd bug.
- Brighter crowd: not brighter on average. The port shows more contrast.
- Memory: frames 2 to N are already freed when a pack is let go. A test checks it.

## 1. Green box left of the finish tower

- Seen only in a port free ride on sx24, at the same pose.
- Hiding every disc prop leaves the box. So it is not a model or a material.
- It is the start-zone light column of free ride. It comes from the track's `hit.dat` and is drawn by `glow.rs` and `portal.rs` (V51).
- The port hides this column in a race (P338).
- The B87 comparison was mismatched:
  - The original shot was a race (LAP 1/5).
  - The port shot was a free ride.
- The original will not load free ride on sx24. `boot.py` for sx24 free ride hung on the loading screen for minutes.
- In a race at the same pose the box is gone.

Pictures:

- `box-free-ride-vs-race.jpg`: left is free ride with the box. Right is race, no box.
- `box-stays-with-every-prop-hidden.jpg`: the box stays with every prop hidden.
- `same-spot-original-vs-port-race.jpg`: original race (left) and port race (right). No box in the port.

## 2. Crowd looked brighter

- Measured on a matched lower-tier stands patch. Mean colour and spread (sd):
  - Original race: (50,44,45), sd 3.
  - Port at 640x448: (50,45,47), sd 6.
  - Port at 941x706: (48,44,45), sd 9.
- The means match. The port has more contrast. You can see single people. The original crowd looks nearly flat.
- Checked and right:
  - Vertex colour 51/128 is applied correctly. Texture mean 118 x 0.4 is about 47.
  - `seats_red.psm` blend and alpha test (GEQUAL 160, FB_ONLY) read as written.
- Tried and ruled out for the contrast:
  - The seat models have one LOD group.
  - The `.atm` mips are plain averages.
  - A trial shader forcing the PS2 mip level (k=-100, lodCalculationMethod 0) made no visible change. It was reverted.
- Hiding only seat groups A and B made no visible change. Not explained.

Picture: `stands-original-port640x448-port941.jpg` (left original, middle port 640x448, right port 941x706).

## 3. Memory after letting go of a texture pack

- Letting go already frees frames 2 to N.
- `world.rs` `let_go` and `gpu.rs` `drop_owner` do this. `take_in` puts the frames inside the Taken texture range.
- `drop_owner`'s gone loop also drops the material's animated entry.
- New test: `crates/game-render/tests/animated_let_go.rs`.
  - Checks that the asset frames are emptied and the animation is gone.
  - Checks that the GPU frames' textures and the animated material are gone.
  - Passes on main.
  - With the `self.animated.retain` line in `drop_owner` removed, it fails. So it would catch that leak.
- Added `Renderer::animated_materials()` in `crates/game-render/src/gpu/texture_frames.rs` for the test. No other code change.

## How the shots were made

- Original: PCSX2 kit copy 3, race on sx24. Booted with `research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py sx24 0 2 40`. Camera pose from `research/b87/pose.py`. Shot with `./kit shot`.
- Port: `target/release/openmx --track sx24 [--race --racers 1] --headless --frames 40 --shot X.png --shot-frame 30 --shot-pose <pose> --size WxH --overlay none`.

## Not checked

- Free ride on sx24 in the original. It will not load there, so there is no free ride to free ride compare.
- Why the original's crowd is flatter. Not found. Maybe PCSX2 or PS2 filtering. Filed as B93. So the brightness check passes only on the mean of one lower-tier patch. The upper tier was not measured, and the spread does not match.
- Memory on a real device after a world tile goes. The test runs on a headless GPU. Real use was not measured.
- Brightness across the whole screen. Only one stands patch was measured.
- Separate from this task: the port's dirt is darker overall (65,48,38 against 87,64,45 in the original). Not looked at here. Filed as B94.
- Free ride box against the original: the box is gone only in a race. Free ride could not be compared, because the original's sx24 free ride will not load.
- The 640x448 port panel is framed a little differently (the banner sits higher), so the "matched" patch may not be exactly the same seats.
- The GPU half of `animated_let_go.rs` prints SKIPPED and passes when there is no GPU. Here it ran.
