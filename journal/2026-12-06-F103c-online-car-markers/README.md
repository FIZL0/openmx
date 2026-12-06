# F103c — session markers for an online seat's car

Markers now work for the cars in an online ride. Place, put back and spawn go through the lane, so every peer agrees.

## What I did

- `crates/openmx/src/vehicle.rs`:
  - The offline garage's car marker body moved into a free function, `car_ride_markers(car: &mut CarRide, ...)`. The garage and the lane both call it.
  - New `pub fn lane_car_markers(sim, cars, me, spots, riding, world)`. It takes the seat's lane car (`Sim::car`) as a `CarRide` built on the seat's car copy, as `drive_lane_met` does. It runs `car_ride_markers` and puts the car back in the lane.
  - Spawn uses the car copy's bay. With no bay, it uses the seat's bike start from the ride's markers Home. Every machine gets the same start.
- `crates/openmx/src/net/rides.rs` (`Rides::step`, the car branch):
  - Seat's Markers switch on (`Wanted::dpad_rides` false): the car drives with the four marker directions let go (`vehicle::without_markers`, as offline P402 does). `lane_car_markers` runs after.
  - Switch off: unchanged.
  - Fixed the stale comment "nor are any markers: offline a car has none yet".
  - This file was not on the task's list. It is where the lane's step runs.
- Peers agree because everything the markers read is in the seat's state (`Sim::markers`, hashed once touched) or the session's pads. The state hash covers the markers.
- `crates/openmx/tests/online_car.rs`: new test `an_online_car_places_and_puts_back_a_marker_and_every_peer_agrees`.
  - Two machines over an in-memory wire, 3 rounds of lag.
  - Host seat in the monster truck, markers on.
  - Down held places slot 1. Up held puts the truck back where the marker was, within 2 ft.
  - Left onto the spawn, then Up held: the truck stands at the ride's bike start, within 2 ft.
  - No desyncs. Both machines' state hashes and pads agree on every settled tick (more than 400).
- Passing: all of `online_car` (180 tests), `markers`, and `teleport_air`.

## Tried and failed

- The first test read `Sim::ticks` for the tick. It does not advance while a seat drives a car online; it stuck at 31. The test now uses the session's tick.
- The spawn was refused at first. The test ride's Sim had an empty Home (no bike start), and the car copies have no bay. The test now gives the ride a bike start.

## Not verified

- Two real online shells (UDP, the desktop's keys) placing a car marker. The shell runs the same `Rides` step, so I did not run them separately.
- The online shell's marker display for a lane car (slot strip, ghost car). The shell's drawing of markers online for a car is not part of this task.

## Next

- None.
