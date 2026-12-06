# B87: the supercross race crowd looked wrong

A player's report (12-05) said the race crowd looks buggy. Video: https://streamable.com/u21nke

The port's crowd was wrong in two ways. Both are fixed on this branch. The crowd now matches the original.

## Same-spot shots

- `research/b87/pose.py` reads the original's render camera over PINE.
- The original was PCSX2 copy 3, Atlanta (sx24), race. It was booted with `research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py sx24 0 2 40`.
- The camera pose it printed: `213.786,96.459,162.018,69.879,-18.339,85.000`.
- Port shot:
  `openmx --track sx24 --headless --frames 40 --shot X.png --shot-frame 30 --shot-pose <that pose> --size 1284x963 --overlay none`

## Problem 1: the stands were the wrong texture

- On main, the port's stands were solid dark maroon with a few people.
- The original's stands are grey, with a full crowd over see-through seats.
- Cause: the material `seats_red` names the texture `seats_red`. There is no `seats_red.pst`, only `seats_red.atm`.
- The world reader falls back to a bare name ending. So `seats_red.pst` matched `tex\amateur_seats_red.pst` first. That is an opaque red chair texture with a few people. `seats_red.atm` was never tried.
- The same mix-up hit `seats_blue` (matched `amateur_seats_blue.pst`) and `seats_gray` (matched `empty_seats_gray.pst`) on the other stadiums.
- Found by giving the texture a replacement in `mods/texture-replacements`. The replacement did not apply. A debug print then showed the resolved file and key.
- Fix: `Assets::resolve_whole_first` tries every candidate texture file by its whole name (`read_member_whole`) before any ending match.

## Problem 2: the crowd never moved

- `seats_red.atm` has 6 frames.
- Its psm animator says TextureFrame, 15 fps, reverse loop on end, loop to frame 0.
- The port decoded only frame 0, so the crowd stayed still.
- Fix:
  - New module `crates/game-render/src/texture_anim.rs`: the animator from the psm, `frame_at`, and the frames of an `.atm`.
  - `Assets` keeps the other frames behind the first (`take_frames`, `animation()`).
  - New GPU submodule `crates/game-render/src/gpu/texture_frames.rs` makes a material per frame.
  - `Renderer::set_texture_clock` swaps the material's bind group. `ride.rs` calls it with `engine.sim_ms`.
  - Flags that use the same animator now move too.

## Pictures

- `stands-original-before-after.jpg`: top is the original. Middle is the port on main. Bottom is the port after the fix.
- `same-spot-original-vs-port-after.jpg`: the original and the port after the fix, same spot.
- `crowd-tick30-vs-tick32.jpg`: the same crowd at ticks 30 and 32 after the fix.
  - The dirt is pixel-identical (PSNR inf).
  - The crowd differs (PSNR 33 dB).
- For the original: two shots a moment apart. The stands differ more (49 dB) than the dirt (61 dB).

## Tests

- `crates/game-render/tests/crowd_texture.rs`: 3 pass. One is a disc test over sx24, sx02 and sx01.
- `crates/game-render/tests/texture_anim.rs`: 6 pass. One is a disc test. Atlanta's crowd has 6 frames.

## Trouble on the way

- The first PCSX2 shots came out truncated. They used the copy's snaps folder.
- The software renderer flag gave the same picture in headless mode.

## Not checked

- The exact frame order and start frame in the original. I took them from the psm and assumed the `animatedMapInitialFrame` and `Looping` defaults.
- A before capture of the frozen animation from a main build. Main has no texture animation code at all.
- The software renderer. It stays on frame 0.
- Pausing. The crowd pauses with the ride clock. I did not check what the original does when paused.
- A mid-ride texture replacement of a crowd frame. The code handles it, but I did not try it.
- Other tracks. I did not look at each animated texture one by one.
- The player's video, frame by frame. I compared against the original from the state, not against the video. Placement, flicker and popping were not checked one by one.
- Brightness. In `same-spot-original-vs-port-after.jpg` the port's stands are brighter than the original's. A see-through green box left of the finish tower shows only in the port. Either could be what the player meant. Neither is fixed here.
- Letting go of a texture pack drops only the first frame of an animated texture. Frames 2 to 6 stay in memory until the ride ends.

## After the review

- A material with two animators mixed their settings. Now only the first `[...]` section with `Algorithm = TextureFrame` is read. Test: `a_second_animator_does_not_mix_into_the_texture_frame_one`.
