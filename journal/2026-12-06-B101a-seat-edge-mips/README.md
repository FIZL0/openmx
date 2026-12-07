# B101a: sx24 seat edge still 7% bright: the GS reads the disc's own mips, by depth

Result: fixed. The upper seat edge now matches the original within 3 grey levels at its peak.

Context: `journal/2026-12-06-B101-supercross-stands/`. B101 left the seat edge about 7% too bright. This entry finds why and fixes it.

![Seat edge, three 3x crops: original, port before, port after](seat-edge-compare.png)

Top: original PS2. Middle: port before this fix. Bottom: port after.

## Summary

- The seat edge is now within 3 of the original at its peak.
- Two things the PS2 does with texture levels were missing from the port's GPU path.
  - The PS2 picks the texture level from depth, not from screen size.
  - The disc's own `.pst` files carry their own mip levels. The port made its own.
- Both are fixed in code. Tests added.

## Result: edge row profile

Mean grey of 640x448 rows 62-75, cols 250-390, at the `research/b87/pose.py` start-line pose. Measured with `research/b101a/edge.sh`.

- Original: 53 52 50 51 51 53 55 59 63 68 77 85 90 92
- Port before (main after B101): 56 55 55 54 55 56 60 65 69 77 86 92 98 100
- Port after: 55 55 54 54 54 56 60 64 67 72 80 88 93 95

Peak is 95 against 92. Before, the bright part was 7 to 9 points too high.

Rows 68-71 are still 4 to 5 points high. That is the seat rows above the band. B93 noted the port's seats and crowd sit a few points over there.

## What makes the edge

- The light top of the barrier band is drawn with the `redstadiumrails` texture.
  - Its material is `Vu1StripPrelit`. It uses `MipMap_1=2`, `minFilter=4` (nearest level), `k=-113`, blended, and alpha test GEQUAL 80.
- Blacking that texture's colour leaves 22 at the peak. So the texture's colour is what makes the edge.
- `seats_red` and `stadiumsunscreen` change nothing there.
- The rails add about 78 in the port. In the original they add about 69. That is 13% bright.

## Cause 1: the level comes from depth

- The PS2 picks the texture level from how far away the surface is. It does not use screen size.
- Rule: level = log2(depth) times 2^L, plus K/16. It rounds to the nearest level when `minFilter` is 2 or 4, and never goes past `MipMap_1`.
- For the rails: level 0 out to about 190 ft, level 1 to about 380 ft, level 2 past that.
- sx24's far stands are past 380 ft. So they read level 2.
- The port's screen-size level there was about 0 or 1. Checked with a debug colour.
- The ground already used this rule (V97, `splat.rs` Mip). Models did not.
- B101's journal said a depth floor changed nothing. Alone, this rule moves the peak from 100 to 99.

## Cause 2: the disc's own mips

- The disc's `.pst` files hold their own mip chain. The PS2 reads those.
- The port made box-filtered levels instead.
- For the rails, the disc's level 2 puts the light strip one row lower than a box filter does.
  - Rows 22-24 of level 2: disc 31,175,80. Box 138,151,53.
- `research/b101a/pst_mips.py` prints the disc levels against the box levels.
- Alone, this also gives a peak of 99.

Both causes together give a peak of 95.

## Code

- `crates/game-render/src/scene.rs`
  - `TextureLod`: levels, fixed, L, K, nearest. Read from a material's `MipMap_1`, `minFilter`, `lodCalculationMethod`, `L` and `K`.
  - `TextureLod::level(depth)` gives the level for a depth.
- `crates/game-render/src/world.rs`
  - `Surface.lod` holds the rule for each surface.
  - `Assets::levels` keeps each `.pst` texture's own smaller levels. Not kept for a replaced texture (Upscaled Textures), a made texture or an animated (`.atm`) texture. Kept in step by `take_in`, `let_go` and `replace_keyed`.
- `crates/game-render/src/pst.rs`
  - `Texture::parse_levels` reads the levels of 256-colour files. Empty for 16-colour files, for one mip, or for a chain that does not halve.
- `crates/game-render/src/gpu.rs`
  - `Mips::of_levels` and `Mips::of_assets` use the disc levels for `SOLID_MIPS` materials. Box filters fill in below the disc's smallest level.
  - The mesh shader reads no sharper than the PS2 level at the pixel's depth. One `textureSampleGrad`, with the footprint grown. Used for materials that read levels and do not keep coverage.
  - The material uniform grew a `lod` vec4.
- Tests:
  - `a_materials_texture_level_is_the_gs_rule_on_its_depth` (`scene.rs`)
  - `a_textures_levels_are_its_smaller_mips_largest_first` (`pst.rs`)
  - `a_solid_materials_levels_are_the_discs_own` and `a_materials_level_rule_reaches_the_shader` (`gpu.rs`)
- game-render's 53 test suites pass. The openmx tests build.

## Ruled out

- Vertex colour scale. Disassembled `Vu1StripPrelit.vuo` with the new tool `research/b101a/vudis.py`.
  - The vertex colours go straight to the GS. Fog sits in the XYZF w.
  - So the colour divided by 128 is right.
- Screen-linear Gouraud and fog, the way the GS does it. No change.
- Fog. It matches, as B101 found.

## Other measures

Mean RGB with `research/b93/measure.sh`. Original, port before, port after.

- `crowd_up_c`: 62, 54, 55 (sd 10) / 66, 58, 60 (sd 12) / 65, 57, 59 (sd 10).
- `crowd_low_l`: 60 / 64 / 63.
- `crowd_up_in`: 60 / 62 / 62.
- Dirt: unchanged. Middle 87, 64, 46.

## Other tracks

B101 changed the mips. This checks it darkened nothing else.

- Shots of sx01, sx24, nat01, free06 and free09 at the race start. 960x720.
- Three ways, using temporary switches (since removed):
  - this fix,
  - B101 as merged,
  - before B101's blended cut-out rule.
- Whole-frame mean grey moves at most 0.2 of 255 between any two.
- sx01's stands (top 170 rows): 54.0, then 53.4 with B101, then 53.2 with this fix. Same stadium art as sx24. The move is toward the original.
- nat01: 0.1.
- Pixels that differ by over 2% are fewer than the run-to-run noise.
  - The rider's pose differs between runs. Two identical nat01 runs differed by 575 px.
  - free06's differences are outlines from that motion.
- Nothing darkened visibly.

## Not verified

- No original (PCSX2) shot of any track except sx24. The other tracks were compared port against port only.
- Phone and WebGL: the shader passed naga validation and the GLSL back end test. It was not run on a phone or in a browser.
- With Upscaled Textures on, replaced textures keep box levels. The disc has no levels for them. Not shot.
- Animated (`.atm`) textures, such as `seats_red`, keep box levels. Their disc levels are 1 to 3% darker. Not changed, to keep frames alike.
- Rows 68-71 (+4 and +5) not chased. B93's crowd and seat offset.
- Shader cost: one sample and a few more ALU ops per model pixel. Not timed.

## Scripts

- `research/b101a/edge.sh`: edge row profile.
- `research/b101a/vudis.py`: VU1 micro disassembler for `.vuo` files.
- `research/b101a/pst_mips.py`: disc levels against box levels.
- `research/b93/measure.sh`: mean and sd of the named patches.
- Pose: `research/b87/pose.py`.

Next: chase the seat rows 68-71 (+4 and +5). Then consider the disc levels for animated `.atm` textures.
