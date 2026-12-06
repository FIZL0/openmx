# F103 — car markers follow-up

F103 asked for markers on online lane cars, the Kiowa, the ATV and the MX vs. ATV car. Ghost cars on the software renderer. A car's spawn counts as present wherever the bike has a start. Part of that is done here. The rest is split into three follow-ups.

## Done

- Software renderer draws a car's markers as faint cars.
  - Each car has its model and livery, in that player's own view.
  - They fade to 20 % with the same screen pattern trees use. The software rasteriser has no blending.
  - New game-render fn `world::draw_model_covered`.
  - New helper `soft_car_ghosts` at the end of `crates/openmx/src/main/ride.rs`. It runs after `draw_scene` in the software view loop.
  - Before this, the software path drew no marker ghosts at all. Bikes and planes still have none. Not asked for here.
- Car spawn uses its own bay.
  - New `Garage::has_home` in `crates/openmx/src/vehicle.rs`.
  - For a car up: its bay, or else the bike's start. This is the same place `car_markers` stands it.
  - Otherwise: the Sim's `Home::has`.
  - `ride.rs` spawn bar uses it.
  - `Home::has` in game-sim has no bays. Its car arm still answers the bike's start. Comment updated.

## Split into follow-ups

- F103a: ATV and MX vs. ATV car. Each needs its own marker variant, codec, file name and shell glue.
- F103b: Kiowa. Its d-pad is its stick today. Needs a choice of controls first.
- F103c: online lane cars. Place, put back and spawn must go through the lane so every peer agrees.

## Checks

- New test `a_cars_spawn_is_its_bay_even_where_the_bike_has_no_start` in `crates/openmx/tests/markers.rs`. It passes. It asserts `Home::has` says false for a bay with no bike start. That is what the spawn bar used before.
- Whole markers suite: 225 passed, 1 ignored.
- Picture: `research/f103/ghost-car-software.png`.
  - Made with `target/debug/openmx --track free09 --headless --steady-clock --renderer software --play research/f103/f103.tape --frames 160 --shot research/f103/ghost-car-software.png --shot-frame 150 --shot-pose 4290,218,3325,34,-15,60 --size 640x448 --no-sound`.
  - Tape made by `research/f103/tape.py`. It switches to free09's buggy at tick 30, gases, holds Down to place marker 1 while moving, then drives on.
  - The dithered ghost buggy sits inside marker 1's portal.

## Tried and failed

- `--vehicle buggy`: a ride starts only on bike or plane.
- free06 has no buggy bay.
- First shot with the chase camera put the ghost behind the camera.

## Not verified

- GPU path is unchanged and was not re-shot.
- The 20 % dither is the port's choice. The GPU blends at 0.2.
- No "before" picture from main. The software path had no ghost code, so it would show none.

Next: F103a (quad and MX vs. ATV car markers), F103b (Kiowa markers), F103c (online car markers).
