# F107 — session markers for the Kiowa helicopter

The Kiowa helicopter now keeps its own session markers, in its own file. Ghosts of it draw on both paths.

## What changed

- `crates/game-sim/src/markers.rs`
  - Added `Vehicle::Kiowa` at the end of `Vehicle::ALL`. Existing slot bytes are unchanged.
  - Added `KIOWA = "kiowa"` and `"away_kiowa"` in `AWAY_NAMES`.
  - `Home::has` for Kiowa answers the bike's start. The bay belongs to the shell.
  - New `markers::Heli` with `kiowa`, `ride`, `collision`, `rng`, `mxvatv`.
  - `down()` is true when the crash reason is not 0, or the helicopter is wrecked.
  - `Mark::Heli(Box<Heli>)` takes position, axes and node from `ride.measure.matrix`.
  - The State walk writes it as one codec blob named `heli`. `set_file` and `read_file` handle it.
  - `pub fn fly_kiowa` on `drive_kept`. Down is refused while `down()` is true.
- `crates/game-sim/src/snapshot.rs`
  - Wire support for `Mark::Heli`.
  - `wire!` for `markers::Heli`, `kiowa::Mxvatv` and `kiowa::Pedal`.
  - Added `encode_helis`, `decode_helis_of` and `heli_bytes`.
- `crates/openmx/src/vehicle.rs`
  - `markers_of(Kiowa)` returns `Vehicle::Kiowa`.
  - With markers on, the d-pad is taken away from the helicopter. It flies on the stick alone.
  - `Garage::heli_markers` replaces `Kind::Kiowa => None`.
  - `KiowaRide::kept` and `KiowaRide::put_marked` rebuild the ride at the mark's origin, with the heading flattened.
  - Put-back keeps the old wreckage place and spawn.
  - Spawn takes at the bay, or else at the bike's start.
  - Up onto a player takes at `spots[p]`.
  - `has_home` counts the bay.
  - `marked_heli` is used for drawing.
- `crates/openmx/src/saved_markers.rs`
  - Names and `car_name` include the kiowa file.
- `crates/openmx/src/main/ride.rs`
  - Ghost helicopters at `MARKER_ALPHA` on the GPU path (`kiowa_draw::actors`).
  - Ghost helicopters on the software path (`soft_machine_ghosts`, `kiowa_draw::skinned`).
  - `SoftLooks` gained `kiowas`.
- Tests in `crates/openmx/tests/markers.rs`, on the disc's `kiowa.phy` and `kiowam.col`:
  - `each_dpad_press_in_the_kiowa_does_what_it_does_on_the_bike`
  - `a_kiowa_marker_puts_the_helicopter_back_and_the_spawn_stands_it_in_its_bay`
    - Down keeps it.
    - Up puts it back, bit for bit.
    - Its own file round-trips.
    - Spawn equals a fresh take in its bay.
    - `has_home` counts the bay.
  - `the_dpad_flies_no_kiowa_while_the_markers_are_on`

## Results

- All 231 markers tests pass with the disc present. No skip was printed.
- Mutation check: removing the helicopter from the d-pad switch-off in `pass_among` makes `the_dpad_flies_no_kiowa_while_the_markers_are_on` fail. The change was restored.

## Not verified

- The ghost helicopters have not been seen on screen, on either draw path. They are built, not checked.
  - Needs a ride with the helicopter up and a marker placed, captured headless.
- Down refused while the helicopter is crashed or wrecked has no test of its own.
- Online: the online lane has no helicopter, so there are no online markers for it.

## Next

- Take a headless shot of a helicopter marker ghost on both draw paths.
