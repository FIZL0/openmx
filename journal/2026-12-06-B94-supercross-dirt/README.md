# B94: supercross dirt darker than the original's

After B87a, the port's supercross dirt was still darker than the original's at the same race pose. This entry fixes it in the port's ground shader.

Context: `journal/2026-12-05-B87a-supercross-stands/`.

## Summary

- The port drew the dirt pages with the scene's light. The original draws them unlit.
- Fix: the renderer's `pages_unlit` switch (`crates/game-render/src/gpu.rs`, off by default). The shell turns it on only for supercross stadiums.
- Only supercross stadiums (track names starting `sx`) draw their pages unlit. Nationals, mod tracks and the MX World draw as before.
- After the fix the dirt matches the original to within about 2 levels per channel on flat patches.

## Numbers before the fix

- Task: the port's sx24 dirt was darker than the original's (B87a saw 65,48,38 against 87,64,45).
- Mean RGB, original against port:
  - `dirt_mid_l`: 86,63,44 against 65,48,38.
  - `dirt_mid_r`: 84,62,44 against 63,47,38.
  - `dirt_far`: 86,63,45 against 65,48,38.
- Ratio: 1.32, 1.31 and 1.16 (red, green, blue, per patch).

## Reproduced

- Original: PCSX2 kit copy 3, race on sx24.
  - Booted with `research/journal/2026-10-28-s133-hierarchy-toy-parts/boot.py sx24 0 2 40`.
  - Camera pose from `research/b87/pose.py`: 214.013,96.459,162.244,69.879,-18.339,85.000.
  - Shot over AT-SPI with `research/b93/shoot.sh`.
- Port:
  - `target/release/openmx --track sx24 --race --racers 1 --headless --frames 12 --shot X.png --shot-frame 5 --shot-pose <pose> --size 960x720 --overlay none`
  - The port shot must be 4:3 (960x720). The original is shown at 4:3. A 640x448 port shot is framed taller. That is the B87a framing difference.
- Measured with `research/b93/measure.sh`. It box-resizes both shots to 640x448, then takes the mean and sd of named patches.

## Cause

- The port lit the dirt pages with the scene's ambient plus sun.
  - sx24 ambient: 107,108,127.
  - sx24 sun: 165,160,170.
  - On flat dirt that is 0.75, 0.74 and 0.83.
- The original draws the pages unlit. Check: the port texel divided by that light (87,65,46) equals the original's dirt.
- Proof the original is unlit:
  - The scene's ambient and sun colours sit as 0 to 1 floats in three places in EE RAM. A search of a RAM dump found them.
  - `research/b93/poke_light.py` set ambient to black live.
  - The rider went dark. The dirt patches stayed the same to the level.
  - Picture: `original-ambient-black.jpg` (left before, right ambient black).

## Fix

- First applied in `crates/game-render/src/gpu.rs` `ground_pages_wgsl` to every track's terrain pages. A texel from a page was drawn at light 1.
- That broke a mod map. `crates/openmx/tests/world_texture.rs`, test `a_mod_map_in_a_world_is_drawn_as_sharp_as_alone`, failed: the mod map alone went unlit, while the same map inside an MX World stayed lit (61.7% of pixels differed).
- Now the unlit drawing is only for supercross stadiums:
  - `crates/game-render/src/gpu.rs`: the `pages_unlit` switch, off by default.
  - `crates/openmx/src/ground.rs` `stadium`: marks a track whose name starts with `sx`.
  - `crates/openmx/src/main/ride.rs`: sets the switch before the ground is painted. Not in an MX World.
- The bare dirt colour, where no page reaches, still takes the light.

## After the fix

- `dirt_mid_l`: 87,64,46 (original 86,63,44).
- `dirt_mid_r`: 85,63,45 (original 84,62,44).
- `dirt_far`: 88,65,46 (original 86,63,45).
- `dirt_near_r`: 83,62,44 (original 81,60,43).
- `dirt_near_l`: 82,61,43 against 75,56,40. That patch has the rider's shadow in the original, and the riders stand in different places.

## Test

- `crates/game-render/tests/page_light.rs`, test `supercross_dirt_pages_take_no_sun_or_ambient`.
- It turns the `pages_unlit` switch on. It uses sx24's own pages (it used sx01's before).
- It checks that sx24's pages over a flat chunk give the same mean under sx24's light and under a dim light. It also checks that the bare dirt still changes.
- On main: fails (58,46,38 against 22,17,12).
- With the fix: passes (78,62,45 both).
- Re-shot sx24 after the change: same dirt numbers (`dirt_mid_l` 87,64,46 against the original's 86,63,44).
- The gate's `world_texture.rs` mod-map test passes with the stadium-only change.
- The gate ran past its 1-hour limit twice under machine load. The full suite passed nothing slow on its own. `crates/openmx/tests/web.rs` takes 77 s alone.

## Pictures

- `original-vs-port-before.jpg`: original next to the port before the fix.
- `original-vs-port-after.jpg`: original next to the port after the fix.
- `original-ambient-black.jpg`: the ambient-black check. Left is before, right is ambient black. The rider goes dark and the dirt does not change.

Full-size shots: `/home/rycs/repos/openmx/context/shots/b93/`.

- `original.png`: the original.
- `original-ambient0.png`: the original with ambient set to black.
- `port-before.png`: the port before the fix.
- `port-b94.png`: the port after the fix.

## Not verified

- Nationals now stay lit. Whether the original lights them is R80.
- The world shader is unchanged. B96 is now only about the software renderer for stadiums. It may be moot for worlds.
- Slopes facing away from the sun were not measured on their own. Only flat dirt patches were. By eye the jumps look alike.
- Only sx24 was shot in the original.
- Next: compare a national (nat01) with the original at one pose.
