# F103b / F106 — which controls the Kiowa's session markers take

With the Markers switch on, the d-pad works the markers. The helicopter flies on the stick alone.

## Decision

- With the Markers switch on, the d-pad is the markers'.
  - Down keeps, Up puts back, Left and Right pick.
  - This matches the bike (P93), the biplane (P107), the cars (P402), the quad and the MX vs. ATV car (F103a).
- With the Markers switch on, the helicopter flies on the stick alone.
  - Left stick: lateral and longitudinal cyclic.
  - Cross: climb.
  - Square: descend.
  - L1 and R1: pedals.
  - All unchanged.
- With the Markers switch off, the d-pad flies it as the original does.
  - Left +1, Right -1 on the lateral.
  - Up +1, Down -1 on the longitudinal.
  - The d-pad overrides the stick.
- The four directions are let go through the ride's binding table, not by raw d-pad buttons.
  - The cars do this too (`vehicle.rs` `without_markers`).
  - The biplane lets go the raw d-pad (`without_dpad`). The helicopter does not.
  - The Kiowa reads its directions through that table (`game_sim::kiowa::Pad::from_sticks` with `table.value`, called from the heli's `step_among` in `vehicle.rs`).
  - So a profile that moved the directions off the d-pad has those controls let go instead.
  - The keyboard follows the same table.
- The let-go happens inside the step, on the synced pad.
  - Tapes and online seats agree.
  - The cars do the same (F103c).

## Why

- One rule on every machine.
  - The player never has to learn which machine keeps the d-pad.
- Nothing is lost.
  - The d-pad gives full deflection on two axes only. The stick gives those too.
  - Climb, descend and pedals sit on other buttons.
- Moving the markers to another button, on the helicopter only, was rejected.
  - It breaks the one-rule point.
  - Every button the Kiowa has is already bound: Cross, Square, L1, R1 and the stick.
- The code today says `Kind::Kiowa => None` in `Garage::pass_among`, with the comment "Not the helicopter (P216), whose d-pad is its stick's".
  - That is why the helicopter has no markers.
  - This decision lifts it.

## Where the build goes

- F107 builds this rule. The brief called it F103b1.
  - The Kiowa's marker set, in its own file.
  - The ghost helicopter.
  - Tests in `crates/openmx/tests/markers.rs`, including "the d-pad flies nothing with markers on".

## What I did

- Read `vehicle.rs` (`pass_among`, `without_markers`, and the plane's `dpad` flag set from the seat's markers, P129).
- Read `game-sim` `kiowa.rs` (`Pad::from_sticks` and the d-pad override) to settle the rule.
- No code changed. This task is the decision only.

## Not verified

- none beyond what F107's journal lists; F107's tests cover the build.

## Outcome

- F107 (commit 445f8ef01, on main) built this rule:
  - The Kiowa's own marker set and file.
  - The ghost helicopter.
  - Tests in `crates/openmx/tests/markers.rs`, e.g. `each_dpad_press_in_the_kiowa_does_what_it_does_on_the_bike` and `a_kiowa_marker_puts_the_helicopter_back_and_the_spawn_stands_it_in_its_bay`.
- So F103b closes with the decision recorded here and no further code.

## Next

- Next: none.
