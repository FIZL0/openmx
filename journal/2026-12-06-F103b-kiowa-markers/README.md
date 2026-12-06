# F103b — which controls the Kiowa helicopter's session markers take

## What I did

- Settled the controls. With the Markers switch on, the d-pad is the markers' and the helicopter flies on the stick alone.
- With the switch off, the d-pad flies it, as the original does.
- Why: the helicopter's input (`game_sim::kiowa::Pad::from_sticks`) reads the d-pad through the ride's binding table. A held direction only overrides the stick's lateral or longitudinal input.
- The biplane's d-pad does the same. P107 already gives it to the markers while they are on.
- So nothing is lost. The stick does everything the d-pad did.
- How the build should do it: step the helicopter on `vehicle::without_markers(pad, table)` in `Garage::pass_among`, as the cars do (P402, F103a).
- Split the build into F103b1. It gets its own set, file, ghost helicopter, and tests in `crates/openmx/tests/markers.rs`.
- The session ran out of room after F103c (online car markers), so the build went to a fresh session.
- F103b1's plan text holds the full design:
  - `Vehicle::Kiowa` at the end of `Vehicle::ALL`.
  - A `markers::Heli` mark (kiowa, ride, collision, rng, mxvatv).
  - Put-back through `KiowaRide::built`, then the mark's state.
  - Spawn at the bay or the bike start.

## Tried and failed

- none

## Not verified

- No code changed, so nothing to run.
- The decision is checked by F103b1's tests (the d-pad flies nothing while the markers are on).

Next: F103b1 builds the helicopter's markers on this decision.
