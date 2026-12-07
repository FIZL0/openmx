# B104: sx24 seat rows 3-5 grey over the original: the GS rounds down

Result: fixed. Every row of the sx24 seat edge profile is within 3 of the original's.

Context: `journal/2026-12-06-B101a-seat-edge-mips/`.

![Seat rows, 3x crops of the 640x448 frame, cols 230-410, rows 50-90: original, port before, port after](seat-rows-compare.png)

Top: original PS2. Middle: port before. Bottom: port after.

## Summary

- Rows 64, 68 and 69 were the worst. They were 4 to 5 grey too bright before. They are 3 now.
- Two fixes. Both in code. Tests added.
  - Step 1: animated `.atm` textures keep the disc's own smaller levels.
  - Step 2: the model shader rounds down the way the GS does.
- A replaced texture now counts its depth level from the disc's size (Upscaled Textures).
- Sky, ground and other shaders are unchanged.

## Result: seat edge row profile

Mean grey of 640x448 rows 62-75, cols 250-390, at the `research/b87/pose.py` start-line pose. Measured with `research/b101a/edge.sh`.

- Original: 53 52 50 51 51 53 55 59 63 68 77 85 90 92
- Port before (B101a merged): 55 55 54 54 54 56 60 64 67 72 80 88 93 95
  - Rows 64 +4, rows 68-69 +5, rows 70-71 +4.
- Port with step 1 only: 55 54 54 53 54 56 59 63 66 71 79 87 93 95
  - Rows 64, 68 and 69 still +4.
- Port after both steps: 54 53 53 53 53 55 58 62 65 70 78 86 92 94
  - Worst is +3, at rows 64, 68 and 69.
- The brief's numbers (54,67,72,80,88 against 51,63,68,77,85) are the 4th and 9th-12th of these, rows 65 and 70-73 here. Those now read 53,65,70,78,86: +2,+2,+2,+1,+1.
- The offset B93 noted on the seats and crowd is this same even +2-3 on all models. The round-down moves the crowd patches toward the original too (below).

Per-row RGB showed an even +2 to +3 on all three channels. It was not one colour.

Port shot used:

`target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose 214.013,96.459,162.244,69.879,-18.339,85.000 --size 960x720 --overlay none`

Original: `/home/rycs/repos/openmx/context/shots/b93/original.png`.

## Step 1: animated textures keep the disc's levels

- Animated `.atm` textures, such as `seats_red`, now keep the disc's own smaller levels per frame.
- `.pst` textures already did this since B101a. Each `.atm` frame is a whole `.pst`.
- This moved most rows down by 1.
- Code: `crates/game-render/src/world.rs`, `resolve` and `take_frames`.

## Step 2: the model shader rounds down

- The GS multiplies in whole numbers: `(texel * colour) >> 7`.
- It fogs in whole numbers too, dropping the fraction each time.
- The port mixed in floats and rounded to nearest at the end.
- Now the model shader does: `floor(floor(texel*lit)*(1-fog) + fog_colour*fog)`.
- Code: `MESH_WGSL` in `crates/game-render/src/gpu.rs`.
- This moves models about half a grey to one grey darker. It does this on every track.

## Upscaled Textures: the level counts from the disc's size

- `Assets` keeps the disc picture's larger side for each texture decoded with replacements on: `disc_sides`.
- `Assets::upscaled(i)` gives how many times the texture halves to reach the disc's size.
- `lod_uniform` takes that count as an `up` value in bits 6-9 of the flags. The shader adds it to the level.
- Also counted for a replacement put in mid-ride (`replace_keyed`).

## Other measures

Mean grey with `research/b93/measure.sh`. Original, port before, port after.

- `crowd_low_l`: 60, 53, 54 / 63, 55, 56 / 62, 54, 55
- `crowd_low_c`: 50, 43, 45 / 52, 46, 48 / 51, 45, 47
- `crowd_up_c`: 62, 54, 55 / 64, 57, 58 (step 1 only) / 63, 56, 57
- `crowd_up_in`: 60, 54, 53 / 61, 56, 54 / 60, 55, 53
- `dirt_mid_l`: 86, 63, 44 original. 87, 64, 46 port. Unchanged.
- Whole sx24 frame mean grey: 66.84 before, 66.59 after.

## Tests

- `crates/game-render/tests/disc_levels.rs`
  - `an_animated_textures_frames_keep_the_discs_own_levels`
  - `a_replaced_textures_level_counts_from_the_discs_size`
- `crates/game-render/tests/gs_round_down.rs`
  - `a_models_colour_rounds_down_as_the_gs_does`: texel 250 under vertex colour 69 is 134. It read 135 without the fix. It failed, then passed.
- `crates/game-render/src/gpu.rs`
  - An added case in `a_materials_level_rule_reaches_the_shader`.
- `cargo test -p game-render` passes.

## Tried

- The original frame is 16-bit, with the PS2's 4x4 dither. Truncating to 5 bits loses about 4 grey on average.
- Dither plus truncation on the port's 640x448 shot gave 51 50 50 50 50 52 55 59 62 67 75 83 89 91. All within 2, slightly under.
- Not copied. The port's dirt is already within 1 of the original. A frame-wide -4 would make the ground about 3 too dark.
- V101 chose not to copy the dither.

## Not verified

- Other tracks not compared. Only sx24 has an original shot. The round-down darkens every track's models by up to 1 grey.
- GS fog's `>>8` with F=255 (a further fraction lost) is not copied. The blend is fixed-function hardware. Its own rounding is not copied either.
- Upscaled Textures not shot with a real pack. Unit test only.
- Phone and WebGL: the shader change was checked only by the game-render suite (naga and GLSL tests). Not run on a device or in a browser.

## Scripts

- `research/b101a/edge.sh`: seat edge row profile.
- `research/b93/measure.sh`: mean and sd of the named patches.
- Pose: `research/b87/pose.py`.

Next: none for the seat edge. If brightness is chased again, the 16-bit frame's truncation (above) is the frame-wide part.
