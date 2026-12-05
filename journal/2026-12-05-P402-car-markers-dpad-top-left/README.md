# P402: car markers, and the touch d-pad moved top left

The user's buggy touch d-pad did not fully work, and it sat over the rider. Cars now get session markers like the bike. The d-pad moved to the top left, above the stick.

Screenshot: `.runner/uploads/20261205-100204-IMG_2758.png` (2026-12-05).

## What was done

- The user's report: in the buggy the touch d-pad markers did not fully work. The d-pad sat between the stick and the face buttons, over the rider.
- `crates/game-sim/src/markers.rs`:
  - `Vehicle` gains MonsterTruck, Buggy and Baja. Each has its own set of markers.
  - `Mark::Car(kind, machine)` keeps the whole car.
  - New `markers::drive`, modelled on `fly`, handles the d-pad:
    - Left and Right pick on press.
    - Down held 200 ms places a marker. Not while the car is wrecked.
    - Up held rides back. The car goes back exactly as it was (bit for bit).
    - Down held 500 ms on the spawn clears the markers.
- `crates/game-sim/src/snapshot.rs`: gains `encode_cars` and `decode_cars_of`.
- `crates/openmx/src/saved_markers.rs`: saves car markers as `<profile>.<carname>.markers`.
- `crates/openmx/src/vehicle.rs`:
  - `Garage::car_markers` runs `drive` for Monster Truck, Buggy and Baja.
  - The spawn stands the car in its bay (`CarRide::stand`). A rider's spot stands it there too.
  - While markers are on, the d-pad is stripped from the car's pad (`without_markers`). The car no longer steers from it.
- `crates/openmx/src/main/ride.rs`: draws faint ghost cars at car markers (GPU path).
- Touch d-pad moved to the top left:
  - `crates/openmx/src/touch_pad.rs`: `Place::Left`. Centred over the stick's rest. Left edge 0.72 u in, foot 3.3 u up, cells 0.72 u.
  - `web/touch.js`: mirrors the layout with a `left(x,y)` helper.
  - `crates/openmx/src/touch_room.rs`: no longer moves the speedometer for a right-side d-pad.
  - `crates/openmx/tests/menu.rs` and `crates/openmx/tests/ride_hud.rs`: their copies of the touch layout are updated.
- Tests:
  - `crates/openmx/tests/markers.rs`:
    - `each_dpad_press_in_a_car_does_what_it_does_on_the_bike`
    - `a_car_marker_puts_the_car_back_and_the_spawn_stands_it_in_its_bay`
    - `the_dpad_steers_no_car_while_the_markers_are_on`
  - `crates/openmx/src/touch_pad.rs`:
    - `the_d_pad_stands_above_the_stick_on_the_left`
    - `the_d_pad_overlaps_no_other_control_nor_the_hud`. Both check six windows: phone, phone with kept insets, small phone, iPad, browser 2560x1080 and browser 1280x800.
- Pictures of the new touch HUD, made with a throwaway probe that rastered the pad's and HUD's sprites. The probe is removed.
  - `research/p402/touch-hud-iphone.png`: 2556x1179, kept insets.
  - `research/p402/touch-hud-browser.png`: 1688x780.

## What failed

- The first picture probe drew the HUD in a view off the frame's corner. So the radar and speedometer did not move. It was redrawn in the room's own frame.
- The Buggy's origin sits about 1 ft off its bay, because of the centre-of-gravity lift. So the spawn test does not compare to the origin. It compares to a fresh take in the bay.

## Not verified

- Not tried on a real iPhone or in a phone browser. Only the tests and the rastered pictures.
- Software-renderer ghost cars are not drawn.
- Online (lane) cars, the Kiowa, the ATV and the MX vs. ATV car have no markers.

## Follow-ups noticed

- With the touch pad up, the marker panel (top right) sits over the △ button. The pictures show it. It was so before P402. Filed as B82.
- A car's spawn counts as present wherever the bike has a start, even if the car has a bay. Filed in F103, with the cars that have no markers and the software ghost cars.

Next: try car markers and the new d-pad place on the iPhone.
