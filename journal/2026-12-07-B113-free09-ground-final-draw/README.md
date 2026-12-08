# B113: free09's ground near the rider, and what the original's final draw does

Result: partly fixed. The task's idea was wrong near the rider. The original's terrain draw does not darken the ground there by DetailReplacementColor or fog. One paint cause is proven, and it is now in the port. The screen check is not met.

## Answer

- Near the rider, the original draws the ground from its paint target times one.
  - TerrainColor is 128, and there is no fog.
  - Proven two ways (below).
- The one proven paint cause: the PS2 GS rounds down after each pass. The port now does this.
- The original's frame is 16-bit. That costs about 4 levels on average. The port does not copy it.
- Near_l and near_r are still too bright in the port. The gap is about 1.17 after rounding.
- R86's 0.83-0.86 screen-to-paint ratio near the rider cannot be the final draw. It is either the paint near the rider, or R86's alignment there.

## Proof of the near-rider draw

- VU1 microcode Vu1TerrainRendererUseScreenSpace: the per-vertex colour is a constant.
  - TerrainColor (128), unless node flag 0x200 is set.
  - If the flag is set: DetailReplacementColor (116 on free09, 112 on free06).
- The flag is set in FUN_001d3ef0 and FUN_001d4340 (decomp). It is set when the node's level-of-detail number is under terrain+0x78c.
  - Threshold is 360 on free09. The terrain object is at RAM 0xbe1460.
  - The number is 9 × 280 × (16<<level) / distance × 4.
  - So only far nodes get it: roughly 450 ft and more for leaves.
- Poke test in PCSX2 (hardware renderer, research/b113/poke.py):
  - Threshold 0 (no node flagged): no patch changes. Ratios 0.99-1.01 to the 360 control.
  - Every node flagged: every patch darkens only to 0.93-0.96.
- Fog: F ≈ clamp(0.4076 × (1000 − d), 1, 255) per vertex. So there is no fog under about 370 ft.
- The ELF's parameter table at 0x41ff7c names:
  - TerrainColor → VU qword 0x41.
  - DetailReplacementColor → 0x40.
  - GroundFogParameters → 0x42.

## The 16-bit frame

- The original's frame is PSMCT16S, FBP 0, FBW 10, 640x448.
- Decoded from GS memory (research/b113/frame16.py), it equals PCSX2's screenshot exactly. So the display adds nothing.
- Dither, then 5 bits a channel, drops about 4 levels on average. That is about 0.95 at these levels.
- The port does not copy this. Not changed here:
  - It is a whole-frame effect.
  - B94 found sx24's dirt equal to its texel "to the level".

## Renderer

- Same frame: PCSX2 hardware is 1.04-1.07 of software.
  - near_l: 75,73,58 hardware vs 71,69,55 software.
- Software is the reference.

## Change

- crates/game-render/src/splat.rs: new `gs_round`. Each splat pass floors after its modulate and after its blend, as the GS's >>7 does.
  - The CPU paint uses it.
  - Both shader copies use it: ground_wgsl and splat_passes_wgsl in crates/game-render/src/gpu.rs.
  - Module docs say what the final draw does.
- Test: splat::tests::each_pass_drops_its_fraction_as_the_gs_does. It checks 149. It was 150 with floats.
- Test: gpu test the_paint_program_is_written_out_as_the_shader checks the floors.

## Numbers

- Pose: copy 2, slot 43. R86's state reloaded, software renderer.
  - Eye 4309.890,215.024,3305.229.
  - Yaw 0.010, pitch -18.47, fov 85.
  - From the state's view matrix (research/b107/camera.py).
- Port shot:
  `target/release/openmx --track free09 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 4309.890,215.024,3305.229,0.010,-18.47,85 --size 640x448 --overlay none --no-sound`
- Means come from research/b113/patches.py, using B107's boxes.

| patch | original sw | original hw | port before | port after | before/orig | after/orig |
|---|---|---|---|---|---|---|
| near_l | 71,69,55 | 75,73,58 | 85,83,67 | 83,81,66 | 1.20,1.20,1.23 | 1.17,1.18,1.20 |
| near_r | 87,84,66 | 91,89,71 | 114,111,94 | 112,110,92 | 1.31,1.32,1.42 | 1.29,1.30,1.39 |
| mid_r | 75,72,55 | 78,76,59 | 93,90,74 | 92,88,72 | 1.25,1.24,1.34 | 1.22,1.22,1.30 |
| mid_l | 68,67,51 | 71,70,53 | 78,76,61 | 76,74,59 | 1.14,1.13,1.20 | 1.11,1.10,1.17 |
| bank_l | 136,132,109 | 142,138,115 | 153,151,128 | 151,149,125 | 1.13,1.14,1.18 | 1.11,1.12,1.15 |

- Screen check (near_l and mid_l within 1.08): not met.
  - Before: 1.20-1.23. This reproduces R86's 1.23. R86's software near_l (66,65,50) was its slot 05, 5 ft back and 0.4 degrees turned; slot 43 is R86's slot 40 reloaded and paused, a few frames later, so its 71,69,55 is a different frame, and both ports are shot at their own pose.
  - After: 1.17-1.20 for near_l, and 1.10-1.17 for mid_l.
- Paint check: research/b107/fit.py "all … ratio" on R86's slot 05 target.
  - Before: 1.062,1.065,1.073.
  - After: 1.050,1.052,1.058.
  - Want 1.02 or less. Not met.
  - This matches R86's prediction for rounding alone.

## How it was done

- research/b113/shoot.py: copy 2 loads R86's state.
  - Saves slot 42 (hardware) and slot 43 (software), toggled over AT-SPI.
- research/b113/shots.py: pulls the screenshots.
- Run under `KIT_PCSX2=2 ./kit pcsx2 with --`, with QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1, QT_ACCESSIBILITY=1 and PCSX2_PID.
- research/b113/poke.py: writes terrain+0x78c (360, 0, or 1e6). Runs 20 frames. Saves slots 44-46.
- research/b113/frame16.py: decodes a PSMCT16 or PSMCT16S frame out of GS.bin.
- research/b113/patches.py: patch means of any pictures, and their ratio to the first.

## Side effects

- PCSX2 copy 2: slots 41-46 written.
- The copy is stopped.

## What failed

- VU1 memory in a save state holds the last program's data. It does not hold the terrain's near vertices.
  - Only far terrain vertices are left (116, F=1).
  - Qwords 64 and 65 read 1.0 floats.
  - So it cannot give absolute colours.
- Mapping the screen to the paint target from VU STQ: not done.

## Not verified

- What is left of the near gap. It is about 1.17 after rounding, and about 1.11 if the 16-bit loss were copied.
  - Likely the paint near the rider, or R86's alignment there.
- The other 5% of the paint gap after rounding (fit.py 1.050, 1.052, 1.058).
- Why flagging every node darkens only 0.93-0.96, not 116/128 = 0.906.
- The game's DIMX dither matrix. The "4 levels" figure assumes the default.
- The software renderer path of the port. `--renderer software` gave the same picture as gpu to the level. So headless shots may be GPU only.

Next: R87 (the near gap), B114 (the rest of the paint gap), K89 (the 16-bit frame)
