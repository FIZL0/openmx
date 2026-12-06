# F103a — session markers for the quad and the MX vs. ATV car

Each vehicle gets its own marker set and file. Markers now cover the quad and the MX vs. ATV car, with ghosts drawn for both.

## What I did

- `game-sim` `markers.rs`:
  - `Vehicle` gains `Quad` and `MxvatvCar`, with file names `atv` and `mxvatv_car`.
  - `Mark` gains `Quad` (the whole quad ride) and `MxvatvCar` (which of the five cars, plus the whole car ride).
  - `ride_quad` and `drive_mxvatv` run the d-pad on the machine's own state. Both use a shared `drive_kept` that mirrors the bike's drive.
  - The hash walk and the away-set names cover both.
- `snapshot.rs`:
  - A full codec for the car ride (it had none).
  - Wire format for the new marks.
  - File encode and decode for both sets.
- `vehicle.rs`:
  - `markers_of` maps the quad and the MX vs. ATV car to their own sets.
  - `pass_among` runs `quad_markers` and `mxvatv_car_markers`.
  - The MX vs. ATV car drives on the pad. Its marker directions are let go while markers are on. The quad already steps on the seat's controls with the d-pad taken out.
  - `marked_quad` and `marked_mxvatv_car` build the ghosts.
- `saved_markers.rs`: names and paths. Files are `<profile>.atv.markers` and `<profile>.mxvatv_car.markers`.
- `main/ride.rs`: faint ghost quads and MX vs. ATV cars at the markers. This runs on the GPU path and on the software path (`soft_machine_ghosts`).
- `tests/markers.rs`: three tests. All pass with the packs present.
  - The same d-pad script fires the same way as on the bike, for the quad and the buggy.
  - Down keeps the whole machine. Up puts it back bit for bit. The check compares codec bytes, because neither ride has equality. The file reads back. Up on the spawn stands a fresh machine at the start.
  - The d-pad drives neither machine while markers are on.

## Decisions

- One set for all five MX vs. ATV cars. Each marker names its car. Up on another car's marker is refused.
- One set for the quad, whichever pack is used.
- Spawn is the bike's start. Neither has a bay.
- The codec leaves out the step's per-tick `rest` call list (it is cleared every step). It also leaves out the acos table (it is rebuilt).
- A ghost of an MX vs. ATV car other than the one up is not drawn. Its model is not loaded.

## Tried and failed

- The put-back closure was first `FnOnce`. A match guard cannot call that. I made it `Fn`.

## Setup

- The machine packs were missing in this slot. I built `mods/machines/mxvatv_atv` and `mods/machines/mxvatv_cars` with `import-atv` from openmx-mods, using the MX vs. ATV Unleashed iso. Both are local and gitignored.
- The cars pack I built has no textures. With it in place, `mxvatv_cars_drawn`'s "a switched-in car draws its chassis" failed (0 of 8 materials textured). That test skips without the pack, as it does in the main checkout. So I moved both packs out to `tmp/f103a-packs/` before the gate. The F103a marker tests passed with the packs present, and they skip in the gate.

## Not verified

- The ghosts on screen. No screenshot of a ghost quad or car on either renderer. Only that the code builds.
- Online and tape round trips carrying the new sets. No test runs them.
- Markers and ghosts for the other four MX vs. ATV cars. Only the buggy is tested.

## Next

- Picture check of ghost quads and cars on both renderers.
